//! Bounded session ingress, terminal receipts and recipient-specific snapshots.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tbg_world_core::{
    ClientSeq, ControlLease, Direction, EntityHandle, RegionEpoch, RegionState, Tick,
    content::Catalog,
};
use tbg_world_protocol::{
    ClientMsg, ClientSequence, EntityRow, IntentKind, IntentResult, RegionBegin, ResultCode,
    ServerMsg, Snapshot, Welcome,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, watch};
use tokio::time::Instant;

use super::{AdmissionGate, CredentialExpiry};

const MAX_PENDING: usize = 8;
const RELIABLE_CAPACITY: usize = 16;
const CONTROL_RESERVE: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubmitError {
    Busy,
    Closed,
    Sequence,
}

pub struct Reliable {
    pub message: ServerMsg,
    pub queued_at: Instant,
    _slot: OwnedSemaphorePermit,
}

pub struct Session {
    pub welcome: Welcome,
    pub begin: RegionBegin,
    pub reliable: mpsc::Receiver<Reliable>,
    pub snapshots: watch::Receiver<Option<Arc<Snapshot>>>,
    pub revoked: watch::Receiver<bool>,
    pub input: SessionInput,
}

#[derive(Clone)]
pub struct SessionInput {
    inner: Arc<InputBinding>,
}

struct InputBinding {
    lease: ControlLease,
    expires_at: CredentialExpiry,
    closed: Arc<AtomicBool>,
    gate: Arc<AdmissionGate>,
    sender: mpsc::Sender<QueuedInput>,
    sequence: Mutex<ClientSequence>,
    pending: Arc<Semaphore>,
    receipts: Arc<Semaphore>,
    controls: Arc<Semaphore>,
}

impl SessionInput {
    pub fn expires_at(&self) -> Instant {
        self.inner.expires_at.monotonic
    }

    /// Marks only this lease closed. The owner compares its current lease at the tick boundary.
    pub fn close(&self) {
        self.inner.closed.store(true, Ordering::Release);
    }

    pub fn submit(&self, message: ClientMsg) -> Result<(), SubmitError> {
        let inner = &self.inner;
        if inner.closed.load(Ordering::Acquire) || inner.expires_at.expired(Instant::now()) {
            return Err(SubmitError::Closed);
        }
        if !inner.gate.accepting() {
            return Err(SubmitError::Busy);
        }
        let mut sequence = inner.sequence.lock().map_err(|_| SubmitError::Closed)?;
        let mut observed = sequence.clone();
        observed
            .observe(&message)
            .map_err(|_| SubmitError::Sequence)?;
        let (seq, request, control) = match message {
            ClientMsg::Intent(intent) => (intent.client_seq, Request::Intent(intent), None),
            ClientMsg::Resync(resync) => (
                resync.client_seq,
                Request::Resync(resync),
                Some(reserve(&inner.controls)?),
            ),
            _ => return Err(SubmitError::Sequence),
        };
        let input = QueuedInput {
            lease: inner.lease,
            seq: ClientSeq::new(seq).ok_or(SubmitError::Sequence)?,
            request,
            receipt: reserve(&inner.receipts)?,
            control,
            _pending: reserve(&inner.pending)?,
        };
        inner.sender.try_send(input).map_err(|error| match error {
            mpsc::error::TrySendError::Full(_) => SubmitError::Busy,
            mpsc::error::TrySendError::Closed(_) => SubmitError::Closed,
        })?;
        *sequence = observed;
        Ok(())
    }
}

fn reserve(slots: &Arc<Semaphore>) -> Result<OwnedSemaphorePermit, SubmitError> {
    Arc::clone(slots)
        .try_acquire_owned()
        .map_err(|_| SubmitError::Busy)
}

enum Request {
    Intent(tbg_world_protocol::Intent),
    Resync(tbg_world_protocol::Resync),
}

pub(super) struct QueuedInput {
    pub lease: ControlLease,
    pub seq: ClientSeq,
    request: Request,
    receipt: OwnedSemaphorePermit,
    control: Option<OwnedSemaphorePermit>,
    _pending: OwnedSemaphorePermit,
}

/// The outcome of one projection opportunity for a recipient.
pub(super) enum Projection {
    /// No view was due on this tick.
    Idle,
    /// A complete view with this many rows replaced the unsent slot.
    Published(usize),
    /// C006-I07: the complete view could not be represented.
    Failed,
}

pub(super) enum Operation {
    Move {
        direction: Direction,
        epoch: RegionEpoch,
    },
    Resolve(ResultCode),
    Resync(RegionBegin),
}

pub(super) struct SessionState {
    pub lease: ControlLease,
    expires_at: CredentialExpiry,
    closed: Arc<AtomicBool>,
    reliable: mpsc::Sender<Reliable>,
    snapshots: watch::Sender<Option<Arc<Snapshot>>>,
    revoked: watch::Sender<bool>,
    next_request: u64,
    epoch: RegionEpoch,
    view_seq: u64,
    last_applied: u64,
    last_resolved: u64,
    previous: Vec<EntityHandle>,
    force_view: bool,
}

impl SessionState {
    pub fn open(
        lease: ControlLease,
        expires_at: CredentialExpiry,
        tick: Tick,
        gate: Arc<AdmissionGate>,
        sender: mpsc::Sender<QueuedInput>,
    ) -> (Self, Session) {
        let closed = Arc::new(AtomicBool::new(false));
        let (reliable, reliable_rx) = mpsc::channel(RELIABLE_CAPACITY);
        let (snapshots, snapshots_rx) = watch::channel(None);
        let (revoked, revoked_rx) = watch::channel(false);
        let state = Self {
            lease,
            expires_at,
            closed: Arc::clone(&closed),
            reliable,
            snapshots,
            revoked,
            next_request: 1,
            epoch: RegionEpoch::FIRST,
            view_seq: 0,
            last_applied: 0,
            last_resolved: 0,
            previous: Vec::new(),
            force_view: true,
        };
        let session = Session {
            welcome: Welcome {
                session_generation: lease.generation().get(),
                world_id: lease.entity().world.get(),
                character_id: lease.character().get(),
            },
            begin: state.begin(tick),
            reliable: reliable_rx,
            snapshots: snapshots_rx,
            revoked: revoked_rx,
            input: SessionInput {
                inner: Arc::new(InputBinding {
                    lease,
                    expires_at,
                    closed,
                    gate,
                    sender,
                    sequence: Mutex::new(ClientSequence::new()),
                    pending: Arc::new(Semaphore::new(MAX_PENDING)),
                    receipts: Arc::new(Semaphore::new(RELIABLE_CAPACITY - CONTROL_RESERVE)),
                    controls: Arc::new(Semaphore::new(CONTROL_RESERVE)),
                }),
            },
        };
        (state, session)
    }

    pub fn is_closed(&self, now: Instant) -> bool {
        self.closed.load(Ordering::Acquire)
            || self.reliable.is_closed()
            || self.expires_at.expired(now)
    }

    pub fn revoke(self) {
        self.closed.store(true, Ordering::Release);
        self.revoked.send_replace(true);
    }

    pub fn prepare(&mut self, input: &QueuedInput, tick: Tick) -> Option<Operation> {
        if input.seq.get() != self.next_request {
            return None;
        }
        self.next_request = self.next_request.checked_add(1)?;
        match input.request {
            Request::Intent(intent) if intent.region_epoch != self.epoch.get() => {
                Some(Operation::Resolve(ResultCode::StaleView))
            }
            Request::Intent(intent) => Some(match intent.kind {
                IntentKind::Move { dir_x, dir_z } => match Direction::new(dir_x, dir_z) {
                    Some(direction) => Operation::Move {
                        direction,
                        epoch: self.epoch,
                    },
                    None => Operation::Resolve(ResultCode::InvalidIntent),
                },
                IntentKind::AttackTarget { .. } => {
                    Operation::Resolve(ResultCode::UnsupportedIntent)
                }
            }),
            Request::Resync(resync) => {
                if resync.known_region_epoch > self.epoch.get()
                    || (resync.known_region_epoch == self.epoch.get()
                        && resync.known_view_seq > self.view_seq)
                {
                    return Some(Operation::Resolve(ResultCode::StaleView));
                }
                self.epoch = self.epoch.checked_next()?;
                self.view_seq = 0;
                self.last_applied = 0;
                self.previous.clear();
                self.snapshots.send_replace(None);
                self.force_view = true;
                Some(Operation::Resync(self.begin(tick)))
            }
        }
    }

    fn begin(&self, tick: Tick) -> RegionBegin {
        let entity = self.lease.entity();
        RegionBegin {
            region_epoch: self.epoch.get(),
            region_id: entity.region.get(),
            self_entity_id: entity.id.get(),
            self_entity_generation: entity.generation.get(),
            begin_tick: tick.get(),
        }
    }

    pub fn resolve(
        &mut self,
        input: QueuedInput,
        operation: Operation,
        result: ResultCode,
        now: Instant,
    ) -> bool {
        if self.last_resolved.checked_add(1) != Some(input.seq.get()) {
            return false;
        }
        let reply = ServerMsg::IntentResult(IntentResult {
            client_seq: input.seq.get(),
            result_code: result,
        });
        if !self.send(reply, input.receipt, now) {
            return false;
        }
        match operation {
            Operation::Move { epoch, .. }
                if result == ResultCode::Accepted && epoch == self.epoch =>
            {
                self.last_applied = input.seq.get();
            }
            Operation::Resync(begin) => {
                let Some(slot) = input.control else {
                    return false;
                };
                if !self.send(ServerMsg::RegionBegin(begin), slot, now) {
                    return false;
                }
            }
            _ => {}
        }
        self.last_resolved = input.seq.get();
        true
    }

    fn send(&self, message: ServerMsg, slot: OwnedSemaphorePermit, queued_at: Instant) -> bool {
        self.reliable
            .try_send(Reliable {
                message,
                queued_at,
                _slot: slot,
            })
            .is_ok()
    }

    /// Reliable controls queued for this connection that its writer has not taken.
    pub fn reliable_backlog(&self) -> usize {
        RELIABLE_CAPACITY.saturating_sub(self.reliable.capacity())
    }

    pub fn publish(&mut self, region: &RegionState, catalog: &Catalog) -> Projection {
        let tick = region.tick().get();
        if !self.force_view && !tick.is_multiple_of(2) {
            return Projection::Idle;
        }
        // The previous committed membership drives hysteresis (C006-I02). No
        // preview rule forces relevance yet. C012 threats join through the
        // last argument once combat exists.
        let Ok(view) = region.project_view(self.lease.entity(), &self.previous, &[]) else {
            return Projection::Failed;
        };
        let Some(view_seq) = self.view_seq.checked_add(1) else {
            return Projection::Failed;
        };
        let rows = view
            .iter()
            .map(|entity| {
                Some(EntityRow {
                    entity_id: entity.handle.id.get(),
                    entity_generation: entity.handle.generation.get(),
                    content_ref: catalog.content_ref(entity.content)?,
                    x_cm: entity.pose.position.x_cm,
                    z_cm: entity.pose.position.z_cm,
                    facing: entity.pose.facing as u8,
                })
            })
            .collect::<Option<Vec<_>>>();
        let Some(rows) = rows else {
            return Projection::Failed;
        };
        self.snapshots.send_replace(Some(Arc::new(Snapshot {
            region_epoch: self.epoch.get(),
            view_seq,
            server_tick: tick,
            last_applied_move_seq: self.last_applied,
            last_resolved_client_seq: self.last_resolved,
            rows,
        })));
        self.previous = view.iter().map(|entity| entity.handle).collect();
        self.view_seq = view_seq;
        self.force_view = false;
        Projection::Published(self.previous.len())
    }
}
