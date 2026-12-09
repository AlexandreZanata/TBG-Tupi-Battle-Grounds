//! Per-session state machine preparing player intents and resolving receipts.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tbg_world_core::{
    ControlLease, Direction, EntityGeneration, EntityHandle, EntityId, LoadoutCommand, Pace,
    RegionEpoch, RideCommand, Tick, content::Catalog,
};
use tbg_world_protocol::{
    ClientSequence, IntentKind, IntentResult, RegionBegin, ResultCode, RewardNotice, ServerMsg,
    TransferNotice, TransferPhase, Welcome,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, watch};
use tokio::time::Instant;

use super::super::{AdmissionGate, ClimateNotice, CredentialExpiry, climate::ClimateRuntime};
use super::attires::MAX_ATTIRE_NOTICES;
use super::ledger::NoticeLedger;
use super::looks::MAX_APPEARANCE_NOTICES;
use super::{
    CHRONICLE_VIEWS, CONTROL_RESERVE, CloseReason, InputBinding, MAX_PENDING, Operation,
    QueuedInput, RELIABLE_CAPACITY, Reliable, Request, Session, SessionInput, reserve,
};
use crate::persistence::{VersionedIdentity, Wallet};

pub(crate) struct SessionState {
    pub(in crate::runtime) hot_peer: Option<crate::runtime::cutover::Peer>,
    pub(in crate::runtime) hot_attached: Arc<AtomicBool>,
    hot_freeze: watch::Sender<Option<u64>>,
    pub lease: ControlLease,
    expires_at: CredentialExpiry,
    closed: Arc<AtomicBool>,
    reliable: mpsc::Sender<Reliable>,
    controls: Arc<Semaphore>,
    chronicle_views: Arc<Semaphore>,
    pub(super) snapshots: watch::Sender<Option<Arc<tbg_world_protocol::Snapshot>>>,
    climate: watch::Sender<Option<ClimateNotice>>,
    climate_revision: u64,
    revoked: watch::Sender<Option<CloseReason>>,
    next_request: u64,
    pub(super) epoch: RegionEpoch,
    pub(super) view_seq: u64,
    pub(super) last_applied: u64,
    pub(super) last_resolved: u64,
    pub(super) previous: Vec<EntityHandle>,
    pub(in crate::runtime) wants_player_identities: bool,
    pub(super) identities_sent: Option<Vec<(EntityHandle, Arc<VersionedIdentity>)>>,
    pub(super) force_view: bool,
    /// The stable ledger this connection last received (ADR-0032). A new
    /// connection starts from the empty ledger its client also assumes.
    pub(super) stable_sent: tbg_world_protocol::StableView,
    /// ADR-0047: the custom looks this connection holds for the current region epoch.
    pub(super) looks: NoticeLedger,
    /// ADR-0055: the cosmetic mount styles this connection holds for the current region epoch.
    pub(super) mount_styles_sent: BTreeMap<EntityHandle, (u16, u16)>,
    /// ADR-0056: the attire of the explorers in view, for the same epoch.
    pub(super) attires: NoticeLedger,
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
        // Appearance and attire notices hold their own credits beside receipts and controls.
        let (reliable, reliable_rx) = mpsc::channel(
            RELIABLE_CAPACITY + MAX_APPEARANCE_NOTICES + MAX_ATTIRE_NOTICES + CHRONICLE_VIEWS,
        );
        let (snapshots, snapshots_rx) = watch::channel(None);
        let (climate, climate_rx) = watch::channel(None);
        let (revoked, revoked_rx) = watch::channel(None);
        let binding = lease.binding();
        let controls = Arc::new(Semaphore::new(CONTROL_RESERVE));
        let (hot_freeze, hot_frozen) = watch::channel(None);
        let state = Self {
            hot_peer: None,
            hot_attached: Arc::new(AtomicBool::new(false)),
            hot_freeze,
            lease,
            expires_at,
            closed: Arc::clone(&closed),
            reliable,
            controls: Arc::clone(&controls),
            chronicle_views: Arc::new(Semaphore::new(CHRONICLE_VIEWS)),
            snapshots,
            climate,
            climate_revision: 0,
            revoked,
            next_request: 1,
            epoch: RegionEpoch::FIRST,
            view_seq: 0,
            last_applied: 0,
            last_resolved: 0,
            previous: Vec::new(),
            wants_player_identities: false,
            identities_sent: None,
            force_view: true,
            stable_sent: tbg_world_protocol::StableView::default(),
            looks: NoticeLedger::new(MAX_APPEARANCE_NOTICES),
            mount_styles_sent: BTreeMap::new(),
            attires: NoticeLedger::new(MAX_ATTIRE_NOTICES),
        };
        let session = Session {
            hot_frozen,
            welcome: Welcome {
                session_generation: binding.generation().get(),
                world_id: binding.world().get(),
                character_id: binding.character().get(),
                wallet_balance: wallet.balance,
                wallet_revision: wallet.revision,
                nameplate_colors: tbg_world_core::Reputation::DEFAULT_NAMEPLATE_RGB,
            },
            begin: state.begin(tick),
            reliable: reliable_rx,
            snapshots: snapshots_rx,
            climate: climate_rx,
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

    pub(in crate::runtime) fn freeze_writer(&self) {
        self.hot_freeze.send_replace(Some(self.last_resolved));
    }

    pub(in crate::runtime) fn hot_image(&self) -> Option<crate::runtime::cutover::SessionImage> {
        if self.last_resolved.checked_add(1)? != self.next_request {
            return None;
        }
        let expiry = self
            .expires_at
            .wall
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?;
        Some(crate::runtime::cutover::SessionImage {
            peer: self.hot_peer?,
            generation: self.lease.generation().get(),
            expires_unix_ms: u64::try_from(expiry.as_millis()).ok()?,
            epoch: self.epoch.get(),
            view_seq: self.view_seq,
            climate_revision: self.climate_revision,
            applied: self.last_applied,
            resolved: self.last_resolved,
            previous: self.previous.clone(),
            wants_player_identities: self.wants_player_identities,
        })
    }

    pub(in crate::runtime) fn continue_hot(
        &mut self,
        saved: crate::runtime::cutover::SessionImage,
        socket: &mut Session,
    ) -> Option<()> {
        self.hot_peer = Some(saved.peer);
        self.next_request = saved.resolved.checked_add(1)?;
        self.epoch = RegionEpoch::new(saved.epoch)?;
        self.view_seq = saved.view_seq;
        self.climate_revision = saved.climate_revision;
        self.last_applied = saved.applied;
        self.last_resolved = saved.resolved;
        self.previous = saved.previous;
        self.wants_player_identities = saved.wants_player_identities;
        socket.begin.region_epoch = self.epoch.get();
        *socket.input.inner.sequence.lock().ok()? =
            ClientSequence::after_committed(saved.resolved)?;
        Some(())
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

    pub(in crate::runtime) fn epoch(&self) -> RegionEpoch {
        self.epoch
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
        match &input.request {
            Request::Intent(intent) if intent.region_epoch != self.epoch.get() => {
                Some(Operation::Resolve(ResultCode::StaleView))
            }
            _ if transfer_fenced => Some(Operation::Resolve(ResultCode::Busy)),
            Request::Intent(intent) => Some(match &intent.kind {
                IntentKind::Move { dir_x, dir_z } => match Direction::new(*dir_x, *dir_z) {
                    Some(direction) => Operation::Move {
                        direction,
                        pace: Pace::Walk,
                        epoch: self.epoch,
                    },
                    None => Operation::Resolve(ResultCode::InvalidIntent),
                },
                // ADR-0024: the same held-direction path at any heading.
                IntentKind::Steer { dir_x, dir_z } => match Direction::steer(*dir_x, *dir_z) {
                    Some(direction) => Operation::Move {
                        direction,
                        pace: Pace::Walk,
                        epoch: self.epoch,
                    },
                    None => Operation::Resolve(ResultCode::InvalidIntent),
                },
                // ADR-0062: the same held direction at a run; the rule decides whether the
                // body still has the stamina for it.
                IntentKind::Sprint { dir_x, dir_z } => match Direction::steer(*dir_x, *dir_z) {
                    Some(direction) => Operation::Move {
                        direction,
                        pace: Pace::Run,
                        epoch: self.epoch,
                    },
                    None => Operation::Resolve(ResultCode::InvalidIntent),
                },
                IntentKind::AttackTarget {
                    entity_id,
                    entity_generation,
                } => self.target(*entity_id, *entity_generation).map_or(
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
                } => self.target(*entity_id, *entity_generation).map_or(
                    Operation::Resolve(ResultCode::UnknownTarget),
                    Operation::Shoot,
                ),
                IntentKind::Aim { target } => match target {
                    Some((id, generation)) => self.target(*id, *generation).map_or(
                        Operation::Resolve(ResultCode::UnknownTarget),
                        |handle| Operation::Loadout {
                            command: LoadoutCommand::Aim(Some(handle)),
                            epoch: self.epoch,
                        },
                    ),
                    None => Operation::Loadout {
                        command: LoadoutCommand::Aim(None),
                        epoch: self.epoch,
                    },
                },
                IntentKind::Vault { revision, action } => Operation::Vault {
                    revision: *revision,
                    action: *action,
                },
                IntentKind::Market {
                    revision,
                    prices,
                    action,
                } => Operation::Market {
                    revision: *revision,
                    prices: *prices,
                    action: *action,
                },
                IntentKind::Craft {
                    revision,
                    catalog,
                    action,
                } => Operation::Craft {
                    revision: *revision,
                    catalog: *catalog,
                    action: *action,
                },
                IntentKind::Outfit { revision, action } => Operation::Outfit {
                    revision: *revision,
                    action: *action,
                },
                IntentKind::WorldEvent { action } => Operation::WorldEvent { action: *action },
                IntentKind::Caravan { revision, action } => Operation::Caravan {
                    revision: *revision,
                    action: action.clone(),
                },
                IntentKind::Clan { revision, action } => Operation::Clan {
                    revision: *revision,
                    action: action.clone(),
                },
                IntentKind::Chat { action } => Operation::Chat {
                    action: action.clone(),
                },
                IntentKind::LootBag { action } => Operation::LootBag {
                    action: action.clone(),
                },
                IntentKind::Party { revision, action } => Operation::Party {
                    _revision: *revision,
                    action: action.clone(),
                },
                // ADR-0067: validated against the resident journal by the owner.
                IntentKind::Chronicles { revision, action } => Operation::Chronicles {
                    revision: *revision,
                    action: action.clone(),
                },
                IntentKind::Arena { action } => Operation::Arena { action: *action },
                IntentKind::Discovery { revision, action } => Operation::Discovery {
                    revision: *revision,
                    action: *action,
                },
                IntentKind::MountGear { revision, action } => Operation::MountGear {
                    revision: *revision,
                    action: *action,
                },
                IntentKind::MountCustomize(intent) => Operation::MountCustomize(*intent),
                IntentKind::Life { revision, action } => Operation::Life {
                    revision: *revision,
                    action: *action,
                },
                IntentKind::Ranch { revision, action } => Operation::Ranch {
                    revision: *revision,
                    action: *action,
                },
                // ADR-0052: the stable checks ownership, reach and health when it applies.
                IntentKind::SelectIndividual { instance_id } => Operation::Loadout {
                    command: LoadoutCommand::SelectIndividual(*instance_id),
                    epoch: self.epoch,
                },
                IntentKind::Farm {
                    farmer,
                    operation,
                    revision,
                } => Operation::Farm {
                    farmer: *farmer,
                    operation: *operation,
                    revision: *revision,
                },
                IntentKind::SelectAppearance { ordinal } => Operation::Appearance(*ordinal),
                IntentKind::SelectWeapon { weapon_id } => Operation::Loadout {
                    command: LoadoutCommand::SelectWeapon(*weapon_id),
                    epoch: self.epoch,
                },
                IntentKind::ArmWeapon { slot } => Operation::Loadout {
                    command: LoadoutCommand::Arm(*slot),
                    epoch: self.epoch,
                },
                IntentKind::SelectMount { mount_ordinal } => {
                    match catalog.definition_id(*mount_ordinal) {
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
        // The client starts empty appearance and attire books with every RegionBegin.
        self.looks.forget();
        self.mount_styles_sent.clear();
        self.identities_sent = None;
        self.attires.forget();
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

    /// A credit for an unsolicited Chronicles view (ADR-0067). It is separate from the control
    /// credits, so a push never leaves a request without the credit its answer needs.
    pub fn reserve_chronicle_view(&self) -> Option<OwnedSemaphorePermit> {
        reserve(&self.chronicle_views).ok()
    }

    pub fn farm_notice(
        &self,
        notice: tbg_world_protocol::FarmNotice,
        slot: OwnedSemaphorePermit,
        now: Instant,
    ) -> bool {
        self.send(ServerMsg::FarmNotice(notice), slot, now)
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

    pub(in crate::runtime) fn publish_climate(&mut self, climate: Option<&ClimateRuntime>) {
        let Some(revision) = self.climate_revision.checked_add(1) else {
            return;
        };
        if let Some(notice) =
            climate.and_then(|climate| climate.notice(self.lease, self.epoch.get(), revision))
        {
            self.climate_revision = revision;
            self.climate.send_replace(Some(notice));
        }
    }

    pub(in crate::runtime) fn ground_epoch(&self) -> u64 {
        self.epoch.get()
    }

    pub(in crate::runtime) fn send(
        &self,
        message: ServerMsg,
        slot: OwnedSemaphorePermit,
        queued_at: Instant,
    ) -> bool {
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
        self.reliable
            .max_capacity()
            .saturating_sub(self.reliable.capacity())
    }
}
