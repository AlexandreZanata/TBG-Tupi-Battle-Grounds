//! Bounded session ingress, terminal receipts and recipient-specific snapshots.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tbg_world_core::{
    ClientSeq, ControlLease, Direction, EntityGeneration, EntityHandle, EntityId, LoadoutCommand,
    RegionEpoch, RegionState, RideCommand, SessionBinding, Tick, content::Catalog,
};
use tbg_world_protocol::{
    ClientMsg, ClientSequence, EntityRow, IntentKind, IntentResult, RegionBegin, ResultCode,
    RewardNotice, ServerMsg, Snapshot, TransferNotice, TransferPhase, Welcome,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, watch};
use tokio::time::Instant;

use super::{AdmissionGate, CredentialExpiry};
use crate::persistence::Wallet;

const MAX_PENDING: usize = 8;
const RELIABLE_CAPACITY: usize = 16;
const CONTROL_RESERVE: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubmitError {
    Busy,
    Closed,
    Closing(CloseReason),
    Sequence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CloseReason {
    Superseded,
    CredentialExpired,
    Detached,
    Draining,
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
    pub revoked: watch::Receiver<Option<CloseReason>>,
    pub input: SessionInput,
}

#[derive(Clone)]
pub struct SessionInput {
    inner: Arc<InputBinding>,
}

struct InputBinding {
    session: SessionBinding,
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

    /// Closes this connection generation, independent of its current entity.
    pub fn close(&self) {
        self.inner.closed.store(true, Ordering::Release);
    }

    pub fn submit(&self, message: ClientMsg) -> Result<(), SubmitError> {
        let inner = &self.inner;
        if inner.closed.load(Ordering::Acquire) {
            return Err(SubmitError::Closed);
        }
        if inner.expires_at.expired(Instant::now()) {
            return Err(SubmitError::Closing(CloseReason::CredentialExpired));
        }
        if inner.gate.draining.load(Ordering::Acquire) {
            return Err(SubmitError::Closing(CloseReason::Draining));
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
            session: inner.session,
            seq: ClientSeq::new(seq).ok_or(SubmitError::Sequence)?,
            overloaded: inner.gate.overloaded.load(Ordering::Acquire),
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
    pub session: SessionBinding,
    pub seq: ClientSeq,
    pub overloaded: bool,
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
    /// ADR-0027: a mount or dismount request in movement order.
    Ride {
        command: RideCommand,
        epoch: RegionEpoch,
    },
    /// ADR-0030: equip a weapon from the Hunter's Bag or swap dinosaur at Casa da Montaria.
    Loadout {
        command: LoadoutCommand,
        epoch: RegionEpoch,
    },
    Attack(EntityHandle),
    /// ADR-0028: a ranged Besta Tupi shot against a visible target.
    Shoot(EntityHandle),
    Resolve(ResultCode),
    Resync(RegionBegin),
}

pub(super) struct SessionState {
    pub lease: ControlLease,
    expires_at: CredentialExpiry,
    closed: Arc<AtomicBool>,
    reliable: mpsc::Sender<Reliable>,
    controls: Arc<Semaphore>,
    snapshots: watch::Sender<Option<Arc<Snapshot>>>,
    revoked: watch::Sender<Option<CloseReason>>,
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
        wallet: Wallet,
        expires_at: CredentialExpiry,
        tick: Tick,
        gate: Arc<AdmissionGate>,
        sender: mpsc::Sender<QueuedInput>,
    ) -> (Self, Session) {
        let closed = Arc::new(AtomicBool::new(false));
        let (reliable, reliable_rx) = mpsc::channel(RELIABLE_CAPACITY);
        let (snapshots, snapshots_rx) = watch::channel(None);
        let (revoked, revoked_rx) = watch::channel(None);
        let binding = lease.binding();
        let controls = Arc::new(Semaphore::new(CONTROL_RESERVE));
        let state = Self {
            lease,
            expires_at,
            closed: Arc::clone(&closed),
            reliable,
            controls: Arc::clone(&controls),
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
                session_generation: binding.generation().get(),
                world_id: binding.world().get(),
                character_id: binding.character().get(),
                wallet_balance: wallet.balance,
                wallet_revision: wallet.revision,
            },
            begin: state.begin(tick),
            reliable: reliable_rx,
            snapshots: snapshots_rx,
            revoked: revoked_rx,
            input: SessionInput {
                inner: Arc::new(InputBinding {
                    session: binding,
                    expires_at,
                    closed,
                    gate,
                    sender,
                    sequence: Mutex::new(ClientSequence::new()),
                    pending: Arc::new(Semaphore::new(MAX_PENDING)),
                    receipts: Arc::new(Semaphore::new(RELIABLE_CAPACITY - CONTROL_RESERVE)),
                    controls,
                }),
            },
        };
        (state, session)
    }

    pub fn close_reason(&self, now: Instant) -> Option<CloseReason> {
        if self.expires_at.expired(now) {
            return Some(CloseReason::CredentialExpired);
        }
        (self.closed.load(Ordering::Acquire) || self.reliable.is_closed())
            .then_some(CloseReason::Detached)
    }

    pub fn revoke(self, reason: CloseReason) {
        self.revoked.send_replace(Some(reason));
        self.closed.store(true, Ordering::Release);
    }

    pub fn prepare(
        &mut self,
        input: &QueuedInput,
        catalog: &Catalog,
        tick: Tick,
        transfer_fenced: bool,
    ) -> Option<Operation> {
        if input.seq.get() != self.next_request {
            return None;
        }
        self.next_request = self.next_request.checked_add(1)?;
        // C004-I05 and C008-I03. Resolve overload in FIFO order with the
        // reliable slot held by this request. Earlier admitted work still runs.
        if input.overloaded {
            return Some(Operation::Resolve(ResultCode::Busy));
        }
        match input.request {
            Request::Intent(intent) if intent.region_epoch != self.epoch.get() => {
                Some(Operation::Resolve(ResultCode::StaleView))
            }
            _ if transfer_fenced => Some(Operation::Resolve(ResultCode::Busy)),
            Request::Intent(intent) => Some(match intent.kind {
                IntentKind::Move { dir_x, dir_z } => match Direction::new(dir_x, dir_z) {
                    Some(direction) => Operation::Move {
                        direction,
                        epoch: self.epoch,
                    },
                    None => Operation::Resolve(ResultCode::InvalidIntent),
                },
                // ADR-0024: the same held-direction path at any heading.
                IntentKind::Steer { dir_x, dir_z } => match Direction::steer(dir_x, dir_z) {
                    Some(direction) => Operation::Move {
                        direction,
                        epoch: self.epoch,
                    },
                    None => Operation::Resolve(ResultCode::InvalidIntent),
                },
                IntentKind::AttackTarget {
                    entity_id,
                    entity_generation,
                } => self.target(entity_id, entity_generation).map_or(
                    Operation::Resolve(ResultCode::UnknownTarget),
                    Operation::Attack,
                ),
                IntentKind::Dismount => Operation::Ride {
                    command: RideCommand::Dismount,
                    epoch: self.epoch,
                },
                IntentKind::Mount => Operation::Ride {
                    command: RideCommand::Mount,
                    epoch: self.epoch,
                },
                IntentKind::ShootTarget {
                    entity_id,
                    entity_generation,
                } => self.target(entity_id, entity_generation).map_or(
                    Operation::Resolve(ResultCode::UnknownTarget),
                    Operation::Shoot,
                ),
                IntentKind::SelectWeapon { weapon_id } => Operation::Loadout {
                    command: LoadoutCommand::SelectWeapon(weapon_id),
                    epoch: self.epoch,
                },
                IntentKind::SelectMount { mount_ordinal } => {
                    match catalog.definition_id(mount_ordinal) {
                        Some(id) if id.kind == tbg_world_core::content::DefinitionKind::Mount => {
                            Operation::Loadout {
                                command: LoadoutCommand::SelectMount(id.key.to_owned()),
                                epoch: self.epoch,
                            }
                        }
                        _ => Operation::Resolve(ResultCode::RuleRejected),
                    }
                }
            }),
            Request::Resync(resync) => {
                if resync.known_region_epoch > self.epoch.get()
                    || (resync.known_region_epoch == self.epoch.get()
                        && resync.known_view_seq > self.view_seq)
                {
                    return Some(Operation::Resolve(ResultCode::StaleView));
                }
                self.reset_view()?;
                Some(Operation::Resync(self.begin(tick)))
            }
        }
    }

    fn target(&self, id: u64, generation: u64) -> Option<EntityHandle> {
        let actor = self.lease.entity();
        let handle = EntityHandle {
            id: EntityId::new(id)?,
            generation: EntityGeneration::new(generation)?,
            ..actor
        };
        self.previous.contains(&handle).then_some(handle)
    }

    fn reset_view(&mut self) -> Option<()> {
        self.epoch = self.epoch.checked_next()?;
        self.view_seq = 0;
        self.last_applied = 0;
        self.previous.clear();
        self.snapshots.send_replace(None);
        self.force_view = true;
        Some(())
    }

    /// A pending notice and its terminal control have separate credits.
    pub fn reserve_control_pair(&self) -> Option<(OwnedSemaphorePermit, OwnedSemaphorePermit)> {
        let pending = reserve(&self.controls).ok()?;
        let terminal = reserve(&self.controls).ok()?;
        Some((pending, terminal))
    }

    pub fn reserve_control(&self) -> Option<OwnedSemaphorePermit> {
        reserve(&self.controls).ok()
    }

    pub fn reward_notice(
        &self,
        notice: RewardNotice,
        slot: OwnedSemaphorePermit,
        now: Instant,
    ) -> bool {
        self.send(ServerMsg::RewardNotice(notice), slot, now)
    }

    pub fn transfer_notice(
        &self,
        destination: tbg_world_core::RegionId,
        phase: TransferPhase,
        slot: OwnedSemaphorePermit,
        now: Instant,
    ) -> bool {
        self.send(
            ServerMsg::TransferNotice(TransferNotice {
                source_epoch: self.epoch.get(),
                destination_region_id: destination.get(),
                phase,
            }),
            slot,
            now,
        )
    }

    pub fn reject_transfer(&self, destination: tbg_world_core::RegionId, now: Instant) -> bool {
        reserve(&self.controls)
            .is_ok_and(|slot| self.transfer_notice(destination, TransferPhase::Rejected, slot, now))
    }

    pub fn establish_destination(
        &mut self,
        lease: ControlLease,
        tick: Tick,
        slot: OwnedSemaphorePermit,
        now: Instant,
    ) -> bool {
        if self.lease.binding() != lease.binding() {
            return false;
        }
        self.lease = lease;
        self.reset_view().is_some()
            && self.send(ServerMsg::RegionBegin(self.begin(tick)), slot, now)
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
            | Operation::Ride { epoch, .. }
            | Operation::Loadout { epoch, .. }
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
        let recipient = self.lease.entity();
        let Ok(view) = region.project_view(
            recipient,
            &self.previous,
            region.effective_threats(recipient),
        ) else {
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
                    hp: entity.hp,
                    max_hp: entity.max_hp,
                    life: match entity.life {
                        tbg_world_core::EntityLife::Live => tbg_world_protocol::EntityLife::Live,
                        tbg_world_core::EntityLife::Returning => {
                            tbg_world_protocol::EntityLife::Returning
                        }
                        tbg_world_core::EntityLife::Defeated => {
                            tbg_world_protocol::EntityLife::Defeated
                        }
                        tbg_world_core::EntityLife::Parked => {
                            tbg_world_protocol::EntityLife::Parked
                        }
                    },
                    action: match entity.action {
                        tbg_world_core::EntityAction::None => 0,
                        tbg_world_core::EntityAction::Strike => 1,
                        tbg_world_core::EntityAction::Windup => 2,
                        tbg_world_core::EntityAction::Charge => 3,
                        tbg_world_core::EntityAction::Mounting => 4,
                        tbg_world_core::EntityAction::Dismounting => 5,
                        tbg_world_core::EntityAction::Shoot => 6,
                        tbg_world_core::EntityAction::Reload => 7,
                    },
                    weapon_id: entity.weapon_id,
                    action_seq: entity.action_seq,
                })
            })
            .collect::<Option<Vec<_>>>();
        let Some(rows) = rows else {
            return Projection::Failed;
        };
        let Ok(attack_ready_tick) = region.attack_ready_tick(recipient) else {
            return Projection::Failed;
        };
        let Ok(experience) = region.character_experience(recipient) else {
            return Projection::Failed;
        };
        self.snapshots.send_replace(Some(Arc::new(Snapshot {
            region_epoch: self.epoch.get(),
            view_seq,
            server_tick: tick,
            last_applied_move_seq: self.last_applied,
            last_resolved_client_seq: self.last_resolved,
            self_attack_ready_tick: attack_ready_tick.get(),
            self_experience: experience,
            rows,
        })));
        self.previous = view.iter().map(|entity| entity.handle).collect();
        self.view_seq = view_seq;
        self.force_view = false;
        Projection::Published(self.previous.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::time::{Duration, SystemTime};
    use tbg_world_core::{
        CharacterId, CharacterRevision, Position, RegionActivation, RegionId, RegionRunId, WorldId,
        WorldState,
    };
    use tbg_world_protocol::{Intent, Resync};

    fn connection(
        now: Instant,
        gate: &Arc<AdmissionGate>,
    ) -> (Catalog, SessionState, Session, mpsc::Receiver<QueuedInput>) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let catalog = crate::load_catalog(&root).unwrap();
        let capital = RegionId::FIRST;
        let forest = RegionId::new(2).unwrap();
        let mut world = WorldState::new(
            WorldId::FIRST,
            &catalog,
            [
                RegionActivation {
                    region: capital,
                    catalog_key: "capital",
                    run: RegionRunId::new(1).unwrap(),
                },
                RegionActivation {
                    region: forest,
                    catalog_key: "outer-forest",
                    run: RegionRunId::new(2).unwrap(),
                },
            ],
            0,
        )
        .unwrap();
        let entity = world
            .spawn_character(
                capital,
                CharacterId::FIRST,
                CharacterRevision::FIRST,
                Position::new(0, 0),
            )
            .unwrap();
        let lease = world.attach_control(entity).unwrap();
        let (sender, receiver) = mpsc::channel(MAX_PENDING);
        let ttl = Duration::from_secs(60);
        let expiry = CredentialExpiry {
            wall: SystemTime::now() + ttl,
            monotonic: now + ttl,
        };
        let (state, session) = SessionState::open(
            lease,
            Wallet {
                balance: 0,
                revision: 1,
            },
            expiry,
            Tick::ZERO,
            Arc::clone(gate),
            sender,
        );
        (catalog, state, session, receiver)
    }

    #[test]
    fn overload_preserves_admitted_work_and_resolves_new_requests_in_order() {
        // C004-I05 and C008-I03. The connection keeps its sequence and its
        // reliable acknowledgements when the scheduler briefly falls behind.
        let now = Instant::now();
        let gate = Arc::new(AdmissionGate::default());
        let (catalog, mut state, mut session, mut receiver) = connection(now, &gate);
        let submit = |client_seq| {
            session.input.submit(ClientMsg::Intent(Intent {
                client_seq,
                region_epoch: RegionEpoch::FIRST.get(),
                kind: IntentKind::Move { dir_x: 1, dir_z: 0 },
            }))
        };
        assert_eq!(submit(1), Ok(()));
        gate.overloaded.store(true, Ordering::Release);
        assert_eq!(submit(2), Ok(()));
        gate.overloaded.store(false, Ordering::Release);
        assert_eq!(submit(3), Ok(()));
        gate.draining.store(true, Ordering::Release);
        assert_eq!(submit(4), Err(SubmitError::Closing(CloseReason::Draining)));

        for (client_seq, result_code) in [
            (1, ResultCode::Accepted),
            (2, ResultCode::Busy),
            (3, ResultCode::Accepted),
        ] {
            let input = receiver.try_recv().unwrap();
            let operation = state
                .prepare(&input, &catalog, Tick::new(1), false)
                .unwrap();
            match result_code {
                ResultCode::Busy => {
                    assert!(matches!(operation, Operation::Resolve(ResultCode::Busy)))
                }
                _ => assert!(matches!(operation, Operation::Move { .. })),
            }
            assert!(state.resolve(input, operation, result_code, now));
            assert_eq!(
                session.reliable.try_recv().unwrap().message,
                ServerMsg::IntentResult(IntentResult {
                    client_seq,
                    result_code
                })
            );
        }
        assert_eq!(state.last_applied, 3);
        assert_eq!(state.last_resolved, 3);
    }

    #[test]
    fn c003_i04_connection_sequence_survives_epoch_reset_but_old_view_does_not() {
        let now = Instant::now();
        let gate = Arc::new(AdmissionGate::default());
        let (catalog, mut state, mut session, mut receiver) = connection(now, &gate);
        assert_eq!(
            session.input.submit(ClientMsg::Resync(Resync {
                client_seq: 1,
                known_region_epoch: 1,
                known_view_seq: 0,
            })),
            Ok(())
        );
        assert_eq!(
            session.input.submit(ClientMsg::Intent(Intent {
                client_seq: 2,
                region_epoch: 1,
                kind: IntentKind::Move { dir_x: 1, dir_z: 0 },
            })),
            Ok(())
        );

        let request = receiver.try_recv().unwrap();
        let operation = state
            .prepare(&request, &catalog, Tick::new(1), false)
            .unwrap();
        assert!(matches!(operation, Operation::Resync(_)));
        assert!(state.resolve(request, operation, ResultCode::Accepted, now));
        let request = receiver.try_recv().unwrap();
        assert_eq!(request.session, state.lease.binding());
        let operation = state
            .prepare(&request, &catalog, Tick::new(1), false)
            .unwrap();
        assert!(matches!(
            operation,
            Operation::Resolve(ResultCode::StaleView)
        ));
        assert!(state.resolve(request, operation, ResultCode::StaleView, now));

        assert!(matches!(
            session.reliable.try_recv().unwrap().message,
            ServerMsg::IntentResult(IntentResult {
                client_seq: 1,
                result_code: ResultCode::Accepted
            })
        ));
        assert!(matches!(
            session.reliable.try_recv().unwrap().message,
            ServerMsg::RegionBegin(RegionBegin {
                region_epoch: 2,
                ..
            })
        ));
        assert!(matches!(
            session.reliable.try_recv().unwrap().message,
            ServerMsg::IntentResult(IntentResult {
                client_seq: 2,
                result_code: ResultCode::StaleView
            })
        ));
    }
}
