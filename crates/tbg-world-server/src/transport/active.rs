//! Schedule one reliable writer and one latest-view slot for an admitted lease.

use std::sync::{Arc, atomic::Ordering::Relaxed};

use axum::extract::ws::{Message, WebSocket};
use tbg_world_protocol::{
    ClientMsg, RegionBegin, ServerMsg, Snapshot, WireError, decode_client, encode_server,
};
use tokio::{
    sync::watch,
    time::{Instant, sleep_until},
};

use crate::runtime::{Reliable, Session, SubmitError};

use super::{
    connection::{End, write},
    limits::{
        Budget, HEARTBEAT_INTERVAL, HEARTBEAT_TIMEOUT, IDLE_TIMEOUT, RESYNC_INTERVAL,
        SNAPSHOT_INTERVAL, WRITE_TIMEOUT,
    },
    metrics::Counters,
};

pub(super) struct Driver {
    epoch: u64,
    last_view: u64,
    /// The view sequence a write currently holds and has not flushed.
    writing: Option<u64>,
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
            last_view: 0,
            writing: None,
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
        }
    }

    pub(super) async fn run(
        &mut self,
        socket: &mut WebSocket,
        session: &mut Session,
        metrics: &Counters,
    ) -> End {
        let reason = match self.drive(socket, session, metrics).await {
            Err(reason) => reason,
            Ok(()) => End::Peer,
        };
        self.count_unsent(session.snapshots.borrow().as_deref(), metrics);
        reason
    }

    /// C024-I02: views produced after the last flush never became sent views.
    /// All of them were overwritten except the newest and one a failed write held.
    fn count_unsent(&self, latest: Option<&Snapshot>, metrics: &Counters) {
        let Some(latest) = latest.filter(|view| self.snapshot_eligible(Some(view))) else {
            return;
        };
        let unsent = latest.view_seq - self.last_view;
        let held = u64::from(self.writing.is_some_and(|held| held != latest.view_seq));
        metrics
            .snapshots_replaced
            .fetch_add(unsent.saturating_sub(1 + held), Relaxed);
    }

    async fn drive(
        &mut self,
        socket: &mut WebSocket,
        session: &mut Session,
        metrics: &Counters,
    ) -> Result<(), End> {
        loop {
            let now = Instant::now();
            let schedule = self.write_schedule(session.snapshots.borrow().as_deref(), now);
            let (deadline, deadline_reason) = self.deadline(session.input.expires_at());
            if *session.revoked.borrow() {
                return Err(End::LeaseEnded);
            }

            // Poll nonreplaceable controls before pacing or reading another frame.
            tokio::select! {
                biased;
                _ = session.revoked.changed() => return Err(End::LeaseEnded),
                _ = sleep_until(deadline) => return Err(deadline_reason),
                control = session.reliable.recv(), if self.control.is_none() => {
                    self.queue_reliable(control.ok_or(End::LeaseEnded)?)?;
                }
                _ = sleep_until(schedule.control.unwrap_or(deadline)), if schedule.control.is_some() => {
                    self.send_reliable(socket, session, metrics, deadline).await?;
                }
                _ = sleep_until(self.next_ping), if self.heartbeat.is_none() && self.control.is_none() => {
                    self.queue_ping()?;
                }
                _ = sleep_until(schedule.snapshot.unwrap_or(deadline)), if schedule.snapshot.is_some() => {
                    self.send_snapshot(socket, session, metrics, deadline).await?;
                }
                changed = session.snapshots.changed() => {
                    changed.map_err(|_| End::LeaseEnded)?;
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
        let mut result = (expires_at, End::LeaseEnded);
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
        snapshot
            .is_some_and(|view| view.region_epoch == self.epoch && view.view_seq > self.last_view)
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
        socket: &mut WebSocket,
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
        self.control_flushed(effect, Instant::now());
        Ok(())
    }

    fn control_flushed(&mut self, effect: AfterSend, now: Instant) {
        match effect {
            AfterSend::None => {}
            AfterSend::Ping(nonce) => {
                self.heartbeat = Some(Heartbeat {
                    nonce,
                    sent_at: now,
                });
            }
            AfterSend::Begin(begin) => {
                self.epoch = begin.region_epoch;
                self.last_view = 0;
                self.view_deadline.get_or_insert(now + WRITE_TIMEOUT);
            }
        }
    }

    async fn send_snapshot(
        &mut self,
        socket: &mut WebSocket,
        session: &mut Session,
        metrics: &Counters,
        deadline: Instant,
    ) -> Result<(), End> {
        let Some(view) = self.take_latest_snapshot(&mut session.snapshots) else {
            return Ok(());
        };
        let view_seq = view.view_seq;
        let bytes =
            encode_server(&ServerMsg::Snapshot((*view).clone())).map_err(|_| End::Unavailable)?;
        let length = bytes.len();
        let deadline = deadline.min(Instant::now() + WRITE_TIMEOUT);
        drop(view);
        self.writing = Some(view_seq);
        owned_write(socket, session, metrics, bytes, deadline).await?;
        self.writing = None;
        metrics.snapshot_bytes(length);
        self.snapshot_flushed(view_seq, Instant::now(), metrics);
        Ok(())
    }

    fn snapshot_flushed(&mut self, view_seq: u64, now: Instant, metrics: &Counters) {
        // Each encoded view is capped at 9 KiB. With no send less than 100 ms
        // after the preceding flush, the one-view burst also enforces 90 KiB/s.
        self.snapshot_at = now + SNAPSHOT_INTERVAL;
        self.view_deadline = None;
        metrics.snapshots_sent.fetch_add(1, Relaxed);
        metrics
            .snapshots_replaced
            .fetch_add(view_seq - self.last_view - 1, Relaxed);
        self.last_view = view_seq;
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
            SubmitError::Closed => End::LeaseEnded,
            SubmitError::Sequence => End::wire(WireError::Sequence),
        })
    }
}

async fn owned_write(
    socket: &mut WebSocket,
    session: &mut Session,
    metrics: &Counters,
    bytes: Vec<u8>,
    deadline: Instant,
) -> Result<(), End> {
    tokio::select! {
        biased;
        _ = session.revoked.changed() => Err(End::WriteInterrupted),
        result = write(socket, bytes, deadline, metrics) => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn example_view(region_epoch: u64, view_seq: u64) -> Snapshot {
        Snapshot {
            region_epoch,
            view_seq,
            server_tick: 0,
            last_applied_move_seq: 0,
            last_resolved_client_seq: 0,
            rows: Vec::new(),
        }
    }

    #[test]
    fn views_are_selected_after_the_flushed_epoch_barrier_and_are_paced() {
        // C008-I02/I04/I06: a future view waits for reliable control, and
        // coalescing ticks cannot replace the writer-held view or refill pacing.
        let now = Instant::now();
        let mut driver = Driver::new(1, now);
        let metrics = Counters::default();
        let old = example_view(1, 1);
        let latest = example_view(2, 3);
        assert!(driver.snapshot_eligible(Some(&old)));
        assert!(!driver.snapshot_eligible(Some(&latest)));

        let cutover = now + Duration::from_secs(1);
        driver.control_flushed(
            AfterSend::Begin(RegionBegin {
                region_epoch: 2,
                region_id: 2,
                self_entity_id: 1,
                self_entity_generation: 1,
                begin_tick: 20,
            }),
            cutover,
        );
        assert!(!driver.snapshot_eligible(Some(&old)));
        assert!(driver.snapshot_eligible(Some(&latest)));
        assert_eq!(driver.view_deadline, Some(now + WRITE_TIMEOUT));

        driver.snapshot_flushed(latest.view_seq, cutover, &metrics);
        assert_eq!(driver.snapshot_at, cutover + SNAPSHOT_INTERVAL);
        assert_eq!(driver.view_deadline, None);
        assert!(!driver.snapshot_eligible(Some(&latest)));
        assert_eq!(metrics.snapshots_sent.load(Relaxed), 1);
        assert_eq!(metrics.snapshots_replaced.load(Relaxed), 2);
    }

    #[test]
    fn unmatched_pong_cannot_move_the_flushed_heartbeat_deadline() {
        // C008 limits: heartbeat starts on flush and its expiry is independent
        // of the idle clock and protocol-level WebSocket control frames.
        let now = Instant::now();
        let mut driver = Driver::new(1, now);
        let metrics = Counters::default();
        driver.snapshot_flushed(1, now, &metrics);
        let lease_expires = now + Duration::from_secs(60);
        assert_eq!(
            driver.deadline(lease_expires),
            (now + IDLE_TIMEOUT, End::IdleTimeout)
        );

        let flushed = now + HEARTBEAT_INTERVAL + Duration::from_millis(250);
        driver.control_flushed(AfterSend::Ping(42), flushed);
        let expect_deadline = (flushed + HEARTBEAT_TIMEOUT, End::HeartbeatTimeout);
        assert_eq!(driver.deadline(lease_expires), expect_deadline);
        assert!(driver.pong(43, flushed, &metrics).is_err());
        assert_eq!(driver.deadline(lease_expires), expect_deadline);
        assert_eq!(
            driver.pong(42, expect_deadline.0, &metrics),
            Err(End::HeartbeatTimeout)
        );

        driver
            .pong(42, flushed + Duration::from_millis(2), &metrics)
            .unwrap();
        assert_eq!(metrics.rtt_samples.load(Relaxed), 1);
        assert_eq!(metrics.rtt_total_micros.load(Relaxed), 2_000);
        assert!(
            driver
                .pong(42, flushed + Duration::from_millis(3), &metrics)
                .is_err()
        );
    }

    #[test]
    fn rate_limited_fifo_head_blocks_views_and_retains_its_original_deadline() {
        // C008-I03/I04/I06: a queued terminal control owns the writer ahead of
        // ready views, including during its encoded-byte refill wait.
        let now = Instant::now();
        let mut driver = Driver::new(1, now);
        driver.snapshot_flushed(1, now, &Counters::default());
        let queued_at = now + SNAPSHOT_INTERVAL;
        assert!(driver.outbound.spend(16 * 1024, queued_at));
        let control_deadline = queued_at + WRITE_TIMEOUT;
        driver.control = Some(PendingControl {
            bytes: vec![0; 1024],
            deadline: control_deadline,
            effect: AfterSend::None,
            _reservation: None,
        });
        let first = example_view(1, 2);
        let first_attempt = queued_at + Duration::from_millis(1);
        let schedule = driver.write_schedule(Some(&first), first_attempt);
        assert_eq!(
            schedule.control,
            Some(queued_at + Duration::from_micros(31_250))
        );
        assert_eq!(schedule.snapshot, None);
        let view_deadline = first_attempt + WRITE_TIMEOUT;
        assert_eq!(driver.view_deadline, Some(view_deadline));

        let later = example_view(1, 6);
        let stalled = control_deadline - Duration::from_millis(1);
        let schedule = driver.write_schedule(Some(&later), stalled);
        assert_eq!(schedule.snapshot, None);
        assert_eq!(driver.view_deadline, Some(view_deadline));
        assert_eq!(
            driver.deadline(now + Duration::from_secs(60)),
            (control_deadline, End::ControlTimeout)
        );
    }

    #[test]
    fn a_stalled_writer_counts_each_overwritten_view_when_the_connection_ends() {
        // C008-I02 and C024-I02: views overwritten behind a blocked write were
        // replaced and never sent. The writer-held view and the newest unsent
        // view were not overwritten, and another epoch's view is not counted.
        let now = Instant::now();
        let mut driver = Driver::new(1, now);
        let metrics = Counters::default();
        driver.snapshot_flushed(5, now, &metrics);
        assert_eq!(metrics.snapshots_replaced.load(Relaxed), 4);

        driver.writing = Some(6);
        driver.count_unsent(Some(&example_view(1, 26)), &metrics);
        assert_eq!(metrics.snapshots_replaced.load(Relaxed), 4 + 19);
        driver.count_unsent(Some(&example_view(1, 6)), &metrics);
        driver.count_unsent(Some(&example_view(2, 40)), &metrics);
        driver.count_unsent(None, &metrics);
        assert_eq!(metrics.snapshots_replaced.load(Relaxed), 4 + 19);

        driver.writing = None;
        driver.count_unsent(Some(&example_view(1, 8)), &metrics);
        assert_eq!(metrics.snapshots_replaced.load(Relaxed), 4 + 19 + 2);
        assert_eq!(metrics.snapshots_sent.load(Relaxed), 1);
    }

    #[test]
    fn overwriting_unsent_watch_value_does_not_replace_writer_held_view() {
        // C008-I02: only the unread slot is replaced, even while the writer
        // retains an earlier selected view across later producer updates.
        let now = Instant::now();
        let mut driver = Driver::new(1, now);
        let metrics = Counters::default();
        let (publisher, mut snapshots) = watch::channel(None);
        publisher.send_replace(Some(Arc::new(example_view(1, 1))));
        let held = driver.take_latest_snapshot(&mut snapshots).unwrap();
        publisher.send_replace(Some(Arc::new(example_view(1, 2))));
        publisher.send_replace(Some(Arc::new(example_view(1, 3))));
        assert_eq!(held.view_seq, 1);
        assert_eq!(snapshots.borrow().as_ref().unwrap().view_seq, 3);

        driver.snapshot_flushed(held.view_seq, now, &metrics);
        let pace = now + SNAPSHOT_INTERVAL;
        assert_eq!(
            driver
                .write_schedule(snapshots.borrow().as_deref(), now)
                .snapshot,
            Some(pace)
        );
        let latest = driver.take_latest_snapshot(&mut snapshots).unwrap();
        assert_eq!(latest.view_seq, 3);
        driver.snapshot_flushed(latest.view_seq, pace, &metrics);
        assert_eq!(metrics.snapshots_sent.load(Relaxed), 2);
        assert_eq!(metrics.snapshots_replaced.load(Relaxed), 1);
    }
}
