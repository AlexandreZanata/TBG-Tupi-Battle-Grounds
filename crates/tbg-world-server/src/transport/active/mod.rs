//! Schedule one reliable writer and one latest-view slot for an admitted lease.

#[cfg(test)]
mod tests;

use std::sync::{Arc, atomic::Ordering::Relaxed};

use super::socket::Socket;
use axum::extract::ws::Message;
use tbg_world_protocol::{
    ClientMsg, HEADER_LEN, MAX_CLIMATE_FRAME, RegionBegin, ServerMsg, Snapshot, SnapshotEncoder,
    WireError, decode_client, encode_server,
};
use tokio::{
    sync::watch,
    time::{Instant, sleep_until},
};

use crate::runtime::{CloseReason, Reliable, Session, SubmitError};

use super::{
    connection::{End, observed_close},
    limits::{
        Budget, HEARTBEAT_INTERVAL, HEARTBEAT_TIMEOUT, IDLE_TIMEOUT, RESYNC_INTERVAL,
        SNAPSHOT_INTERVAL, WRITE_TIMEOUT,
    },
    metrics::Counters,
};

pub(super) struct Driver {
    epoch: u64,
    selected_view: u64,
    selected_climate: u64,
    view_deadline: Option<Instant>,
    snapshot_at: Instant,
    idle_deadline: Instant,
    next_ping: Instant,
    heartbeat: Option<Heartbeat>,
    next_resync: Instant,
    inbound: Budget,
    native_controls: Budget,
    outbound: Budget,
    control: Option<PendingControl>,
    /// ADR-0048: the baseline of the snapshots this connection wrote.
    snapshots: SnapshotEncoder,
}

struct Heartbeat {
    nonce: u64,
    sent_at: Instant,
}

struct PendingControl {
    bytes: Vec<u8>,
    deadline: Instant,
    effect: AfterSend,
    _reservation: Option<Reliable>,
}

enum AfterSend {
    Receipt(u64),
    None,
    Begin(RegionBegin),
    Ping(u64),
}

struct WriteSchedule {
    control: Option<Instant>,
    snapshot: Option<Instant>,
}

impl Driver {
    pub(super) fn new(epoch: u64, now: Instant) -> Self {
        Self {
            epoch,
            selected_view: 0,
            selected_climate: 0,
            view_deadline: Some(now + WRITE_TIMEOUT),
            snapshot_at: now,
            idle_deadline: now + IDLE_TIMEOUT,
            next_ping: now + HEARTBEAT_INTERVAL,
            heartbeat: None,
            next_resync: now,
            inbound: Budget::inbound(now),
            native_controls: Budget::inbound(now),
            outbound: Budget::reliable(now),
            control: None,
            snapshots: SnapshotEncoder::default(),
        }
    }

    pub(super) async fn run(
        &mut self,
        socket: &mut Socket<'_>,
        session: &mut Session,
        metrics: &Counters,
    ) -> End {
        let reason = match self.drive(socket, session, metrics).await {
            Err(reason) => reason,
            Ok(()) => End::Peer,
        };
        self.count_pending_replacements(session.snapshots.borrow().as_deref(), metrics);
        reason
    }

    async fn drive(
        &mut self,
        socket: &mut Socket<'_>,
        session: &mut Session,
        metrics: &Counters,
    ) -> Result<(), End> {
        loop {
            let now = Instant::now();
            let sealed = *session.hot_frozen.borrow();
            if let Some(seq) = sealed
                && self.control.is_none()
                && session.reliable.is_empty()
            {
                socket.frozen(seq, now + WRITE_TIMEOUT).await?;
                return Ok(());
            }
            let schedule = self.write_schedule(session.snapshots.borrow().as_deref(), now);
            let climate_at = (self.control.is_none()
                && session.climate.borrow().is_some_and(|notice| {
                    self.climate_eligible(notice.region_epoch, notice.revision)
                }))
            .then(|| self.outbound.ready_at(MAX_CLIMATE_FRAME, now));
            let (deadline, deadline_reason) = self.deadline(session.input.expires_at());
            if let Some(reason) = *session.revoked.borrow() {
                return Err(End::lease(reason));
            }

            // Poll nonreplaceable controls before pacing or reading another frame.
            tokio::select! {
                biased;
                _ = session.revoked.changed() => return Err(End::lease(observed_close(session))),
                Ok(()) = session.hot_frozen.changed(), if sealed.is_none() => {},
                _ = sleep_until(deadline) => return Err(deadline_reason),
                control = session.reliable.recv(), if self.control.is_none() => {
                    self.queue_reliable(control.ok_or_else(|| End::lease(observed_close(session)))?)?;
                }
                _ = sleep_until(schedule.control.unwrap_or(deadline)), if schedule.control.is_some() => {
                    self.send_reliable(socket, session, metrics, deadline).await?;
                }
                _ = sleep_until(self.next_ping), if self.heartbeat.is_none() && self.control.is_none() => {
                    self.queue_ping()?;
                }
                _ = wait_until(climate_at.unwrap_or(deadline)), if climate_at.is_some() => {
                    self.send_climate(socket, session, metrics, deadline).await?;
                }
                _ = wait_until(schedule.snapshot.unwrap_or(deadline)), if schedule.snapshot.is_some() => {
                    self.send_snapshot(socket, session, metrics, deadline).await?;
                }
                changed = session.climate.changed() => {
                    changed.map_err(|_| End::lease(observed_close(session)))?;
                }
                changed = session.snapshots.changed() => {
                    changed.map_err(|_| End::lease(observed_close(session)))?;
                }
                incoming = socket.recv() => {
                    self.accept(incoming, session, metrics)?;
                }
            }
        }
    }

    fn write_schedule(&mut self, snapshot: Option<&Snapshot>, now: Instant) -> WriteSchedule {
        let eligible = self.snapshot_eligible(snapshot);
        if eligible {
            self.view_deadline.get_or_insert(now + WRITE_TIMEOUT);
        }
        let control = self
            .control
            .as_ref()
            .map(|head| self.outbound.ready_at(head.bytes.len(), now));
        WriteSchedule {
            control,
            snapshot: (eligible && control.is_none()).then_some(self.snapshot_at),
        }
    }

    fn deadline(&self, expires_at: Instant) -> (Instant, End) {
        let mut result = (expires_at, End::lease(CloseReason::CredentialExpired));
        let heartbeat = self
            .heartbeat
            .as_ref()
            .map(|ping| ping.sent_at + HEARTBEAT_TIMEOUT);
        let control = self.control.as_ref().map(|pending| pending.deadline);
        for (instant, kind) in [
            (Some(self.idle_deadline), End::IdleTimeout),
            (heartbeat, End::HeartbeatTimeout),
            (self.view_deadline, End::ViewTimeout),
            (control, End::ControlTimeout),
        ] {
            if let Some(instant) = instant
                && instant < result.0
            {
                result = (instant, kind);
            }
        }
        result
    }

    fn snapshot_eligible(&self, snapshot: Option<&Snapshot>) -> bool {
        snapshot.is_some_and(|view| {
            view.region_epoch == self.epoch && view.view_seq > self.selected_view
        })
    }

    fn take_latest_snapshot(
        &self,
        snapshots: &mut watch::Receiver<Option<Arc<Snapshot>>>,
    ) -> Option<Arc<Snapshot>> {
        snapshots
            .borrow_and_update()
            .as_ref()
            .filter(|view| self.snapshot_eligible(Some(view)))
            .cloned()
    }

    fn queue_reliable(&mut self, reliable: Reliable) -> Result<(), End> {
        let bytes = encode_server(&reliable.message).map_err(|_| End::Unavailable)?;
        let effect = match &reliable.message {
            ServerMsg::RegionBegin(begin) => AfterSend::Begin(*begin),
            ServerMsg::IntentResult(result) => AfterSend::Receipt(result.client_seq),
            _ => AfterSend::None,
        };
        self.control = Some(PendingControl {
            bytes,
            deadline: reliable.queued_at + WRITE_TIMEOUT,
            effect,
            _reservation: Some(reliable),
        });
        Ok(())
    }

    fn queue_ping(&mut self) -> Result<(), End> {
        let nonce = getrandom::u64().map_err(|_| End::Unavailable)?;
        let bytes = encode_server(&ServerMsg::Ping { nonce }).map_err(|_| End::Unavailable)?;
        self.control = Some(PendingControl {
            bytes,
            deadline: Instant::now() + WRITE_TIMEOUT,
            effect: AfterSend::Ping(nonce),
            _reservation: None,
        });
        Ok(())
    }

    async fn send_reliable(
        &mut self,
        socket: &mut Socket<'_>,
        session: &mut Session,
        metrics: &Counters,
        deadline: Instant,
    ) -> Result<(), End> {
        let Some(PendingControl {
            bytes,
            effect,
            _reservation,
            ..
        }) = self.control.take()
        else {
            return Ok(());
        };
        if !self.outbound.spend(bytes.len(), Instant::now()) {
            return Err(End::ControlTimeout);
        }
        owned_write(socket, session, metrics, bytes, deadline).await?;
        if let AfterSend::Receipt(seq) = effect {
            socket.committed(seq, deadline).await?;
        }
        self.control_flushed(effect, Instant::now());
        Ok(())
    }

    fn control_flushed(&mut self, effect: AfterSend, now: Instant) {
        match effect {
            AfterSend::None | AfterSend::Receipt(_) => {}
            AfterSend::Ping(nonce) => {
                self.heartbeat = Some(Heartbeat {
                    nonce,
                    sent_at: now,
                });
            }
            AfterSend::Begin(begin) => {
                self.epoch = begin.region_epoch;
                self.selected_view = 0;
                // The peer forgets its baseline on reading the begin.
                self.snapshots.reset();
                self.view_deadline.get_or_insert(now + WRITE_TIMEOUT);
            }
        }
    }

    fn climate_eligible(&self, epoch: u64, revision: u64) -> bool {
        epoch == self.epoch && revision > self.selected_climate
    }

    async fn send_climate(
        &mut self,
        socket: &mut Socket<'_>,
        session: &mut Session,
        metrics: &Counters,
        deadline: Instant,
    ) -> Result<(), End> {
        let notice = *session.climate.borrow_and_update();
        let Some(notice) =
            notice.filter(|notice| self.climate_eligible(notice.region_epoch, notice.revision))
        else {
            return Ok(());
        };
        let now = Instant::now();
        let bytes = encode_server(&ServerMsg::ClimateSync(notice.packet(now)))
            .map_err(|_| End::Unavailable)?;
        let payload_len = bytes.len() - HEADER_LEN;
        if !self.outbound.spend(bytes.len(), now) {
            return Ok(());
        }
        owned_write(
            socket,
            session,
            metrics,
            bytes,
            deadline.min(now + WRITE_TIMEOUT),
        )
        .await?;
        self.selected_climate = notice.revision;
        metrics.sent_climate(payload_len);
        Ok(())
    }

    async fn send_snapshot(
        &mut self,
        socket: &mut Socket<'_>,
        session: &mut Session,
        metrics: &Counters,
        deadline: Instant,
    ) -> Result<(), End> {
        let Some(view) = self.take_latest_snapshot(&mut session.snapshots) else {
            return Ok(());
        };
        let view_seq = view.view_seq;
        let bytes = self.snapshots.encode(view).map_err(|_| End::Unavailable)?;
        let bytes_len = bytes.len();
        let started_at = Instant::now();
        let deadline = deadline.min(started_at + WRITE_TIMEOUT);
        self.snapshot_selected(view_seq, started_at, metrics);
        owned_write(socket, session, metrics, bytes, deadline).await?;
        self.snapshot_flushed(bytes_len, metrics);
        Ok(())
    }

    fn snapshot_selected(&mut self, view_seq: u64, started_at: Instant, metrics: &Counters) {
        // Anchor on handoff to the writer, before waiting for the flush.
        self.snapshot_at = started_at + SNAPSHOT_INTERVAL;
        self.count_replacements_before(view_seq, metrics);
        self.selected_view = view_seq;
    }

    fn snapshot_flushed(&mut self, bytes_len: usize, metrics: &Counters) {
        self.view_deadline = None;
        metrics.sent_snapshot(bytes_len);
    }

    fn count_pending_replacements(&self, latest: Option<&Snapshot>, metrics: &Counters) {
        if let Some(view) = latest.filter(|view| self.snapshot_eligible(Some(view))) {
            self.count_replacements_before(view.view_seq, metrics);
        }
    }

    fn count_replacements_before(&self, view_seq: u64, metrics: &Counters) {
        metrics
            .snapshots_replaced
            .fetch_add(view_seq - self.selected_view - 1, Relaxed);
    }

    fn accept(
        &mut self,
        incoming: Option<Result<Message, axum::Error>>,
        session: &Session,
        metrics: &Counters,
    ) -> Result<(), End> {
        let now = Instant::now();
        let bytes = match incoming {
            Some(Ok(Message::Binary(bytes))) => bytes,
            Some(Ok(Message::Ping(_) | Message::Pong(_))) if self.native_controls.spend(1, now) => {
                return Ok(());
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => return Err(End::RateLimited),
            message => return Err(End::unexpected(message)),
        };
        metrics.read(bytes.len());
        if !self.inbound.spend(1, now) {
            return Err(End::RateLimited);
        }
        let message = decode_client(&bytes).map_err(End::wire)?;
        match message {
            ClientMsg::Hello(_) => return Err(End::wire(WireError::UnexpectedMessage)),
            ClientMsg::Pong { nonce } => self.pong(nonce, now, metrics)?,
            ClientMsg::Resync(_) if now < self.next_resync => return Err(End::RateLimited),
            ClientMsg::Resync(_) => {
                Self::submit(session, message)?;
                self.next_resync = now + RESYNC_INTERVAL;
            }
            ClientMsg::Intent(_) => Self::submit(session, message)?,
        }
        self.idle_deadline = now + IDLE_TIMEOUT;
        Ok(())
    }

    fn pong(&mut self, nonce: u64, now: Instant, metrics: &Counters) -> Result<(), End> {
        let Some(ping) = self.heartbeat.as_ref() else {
            return Err(End::wire(WireError::UnexpectedMessage));
        };
        if ping.nonce != nonce {
            return Err(End::wire(WireError::UnexpectedMessage));
        }
        let elapsed = now.saturating_duration_since(ping.sent_at);
        if elapsed >= HEARTBEAT_TIMEOUT {
            return Err(End::HeartbeatTimeout);
        }
        metrics.heartbeat(elapsed);
        self.next_ping = ping.sent_at + HEARTBEAT_INTERVAL;
        self.heartbeat = None;
        Ok(())
    }

    fn submit(session: &Session, message: ClientMsg) -> Result<(), End> {
        session.input.submit(message).map_err(|error| match error {
            SubmitError::Busy => End::Pressure,
            SubmitError::Closed => End::lease(observed_close(session)),
            SubmitError::Closing(reason) => End::lease(reason),
            SubmitError::Sequence => End::wire(WireError::Sequence),
        })
    }
}

async fn wait_until(at: Instant) {
    if Instant::now() < at {
        sleep_until(at).await;
    }
}

async fn owned_write(
    socket: &mut Socket<'_>,
    session: &mut Session,
    metrics: &Counters,
    bytes: Vec<u8>,
    deadline: Instant,
) -> Result<(), End> {
    if let Some(reason) = *session.revoked.borrow() {
        return Err(End::lease(reason));
    }
    let expires_at = session.input.expires_at();
    if Instant::now() >= expires_at {
        return Err(End::lease(CloseReason::CredentialExpired));
    }
    tokio::select! {
        biased;
        _ = session.revoked.changed() => Err(End::interrupted(observed_close(session))),
        _ = sleep_until(expires_at) => Err(End::interrupted(CloseReason::CredentialExpired)),
        result = socket.write(bytes, deadline, metrics) => result,
    }
}
