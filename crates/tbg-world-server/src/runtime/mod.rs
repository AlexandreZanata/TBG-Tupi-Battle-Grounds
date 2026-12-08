//! The Tokio owner for both authoritative regions and their bounded ingress.

mod appearance;
mod arena;
mod armory;
mod checkpoint;
mod chronicles;
mod climate;
mod customization;
pub(crate) mod cutover;
mod discovery;
mod drain;
mod farmers;
mod handoff;
mod hunting;
mod ingress;
mod lawless;
mod life;
mod life_service;
mod loop_tick;
mod market;
mod mount_gear;
mod outfit;
mod progress;
mod ranch;
mod reward;
mod session;
mod vault;
mod workshop;

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use checkpoint::Location;
use handoff::Handoff;
use life::COMBAT_RETENTION;
use progress::Progress;
use reward::PendingReward;
pub use session::{CloseReason, Reliable, Session, SubmitError};
use session::{Operation, QueuedInput, SessionState};
use tbg_world_core::{
    CharacterId, ClientSeq, ControlLease, EncounterEvent, EntityHandle, PassageEntry,
    PlayerIdentity, Position, RegionId, TICK_DURATION_MS, WorldError, WorldState, content::Catalog,
};
use tbg_world_protocol::ResultCode;
use tokio::sync::{OwnedSemaphorePermit, mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::Instant;

pub(crate) use climate::ClimateNotice;

use crate::metrics::{ContactTotals, Latency, StepTiming};
use crate::persistence::{
    AuthenticatedCharacter, Database, StoredCharacter, VersionedIdentity, Wallet,
};

pub(super) const STEP: Duration = Duration::from_millis(TICK_DURATION_MS as u64);
pub(super) const ADMISSIONS: usize = 16;
pub(super) const INPUTS: usize = 128 * 8;
pub(super) const DISCONNECT_GRACE: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdmitError {
    Busy,
    Unavailable,
    InvalidLocation,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RuntimeHealth {
    pub accepting: bool,
    pub draining: bool,
    pub overloaded: bool,
    pub ticks: u64,
    pub delayed_ticks: u64,
    /// Completed owner steps and their processing time, apart from scheduling lag.
    pub steps: u64,
    pub step_micros_total: u64,
    pub step_micros_max: u64,
    pub lag_micros_total: u64,
    pub lag_micros_max: u64,
    pub(crate) owner_timing: StepTiming,
    pub(crate) climate_evaluation: Latency,
    pub(crate) region_timings: Vec<(String, StepTiming)>,
    /// Dynamic Body Contact counters, in `region_timings` order (ADR-0044).
    pub(crate) region_contacts: Vec<ContactTotals>,
    pub sessions: usize,
    /// Resident characters, including those retained after a disconnect.
    pub residents: usize,
    pub reserved_characters: usize,
    pub public_entities: usize,
    pub queued_commands: usize,
    pub input_backlog_max: usize,
    pub rejected_commands: u64,
    pub overload_rejections: u64,
    /// Complete views produced, the largest row count and fail-closed projections.
    pub views_projected: u64,
    pub view_rows_total: u64,
    pub view_rows_max: usize,
    pub view_failures: u64,
    /// Reliable controls awaiting writers now, and the deepest single queue seen.
    pub reliable_backlog: usize,
    pub reliable_backlog_max: usize,
    pub checkpoint_failures: u64,
    pub checkpoint_recoveries: u64,
    pub transfers_pending: usize,
    pub transfers_committed: u64,
    pub transfers_rejected: u64,
    pub transfers_aborted: u64,
    pub rewards_pending: usize,
    pub rewards_committed: u64,
    pub ground_store_retries: u64,
    pub rewards_unavailable: u64,
    pub player_respawns: u64,
    pub creature_oldest_spawn_due_ticks: u64,
    encounter_events: [u64; EncounterEvent::COUNT],
    pub checkpoint_in_flight: usize,
    pub oldest_dirty_checkpoint_ms: u64,
    /// ADR-0067: aggregate Chronicles counters (no player labels).
    pub(crate) chronicles: chronicles::ChronicleTotals,
}

impl RuntimeHealth {
    pub fn encounter_event_count(&self, event: EncounterEvent) -> u64 {
        self.encounter_events[event as usize]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DrainReport {
    pub clean: bool,
    pub unconfirmed_checkpoints: usize,
    pub unconfirmed_transfers: usize,
    pub unconfirmed_rewards: usize,
}

#[derive(Default)]
pub(super) struct AdmissionGate {
    draining: AtomicBool,
    overloaded: AtomicBool,
    hot_paused: AtomicBool,
}

impl AdmissionGate {
    pub(super) fn accepting(&self) -> bool {
        !self.draining.load(Ordering::Acquire)
            && !self.overloaded.load(Ordering::Acquire)
            && !self.hot_paused.load(Ordering::Acquire)
    }

    pub(super) fn set_draining(&self, draining: bool) {
        self.draining.store(draining, Ordering::Release);
    }

    pub(super) fn set_overloaded(&self, overloaded: bool) {
        self.overloaded.store(overloaded, Ordering::Release);
    }

    pub(super) fn is_draining(&self) -> bool {
        self.draining.load(Ordering::Acquire)
    }

    pub(super) fn is_overloaded(&self) -> bool {
        self.overloaded.load(Ordering::Acquire)
    }
}

#[derive(Clone, Copy)]
pub(super) struct CredentialExpiry {
    wall: SystemTime,
    monotonic: Instant,
}

impl CredentialExpiry {
    pub(super) fn expired(self, now: Instant) -> bool {
        now >= self.monotonic || SystemTime::now() >= self.wall
    }
}

#[derive(Clone)]
pub struct WorldHandle {
    hot: mpsc::Sender<cutover::Request>,
    digest: [u8; 32],
    admissions: mpsc::Sender<Admission>,
    identities: mpsc::Sender<(CharacterId, VersionedIdentity)>,
    shutdown: watch::Sender<bool>,
    pub(crate) health: watch::Receiver<RuntimeHealth>,
    gate: Arc<AdmissionGate>,
}

impl WorldHandle {
    pub(crate) fn spawn_prepared(
        world: WorldState,
        catalog: Catalog,
        db: Database,
        path: Option<std::path::PathBuf>,
        image: Option<cutover::Image>,
    ) -> Option<(Self, JoinHandle<DrainReport>)> {
        let (hot_requests, hot_receiver) = mpsc::channel(32);
        let (admissions, admission_rx) = mpsc::channel(ADMISSIONS);
        let (identities, identity_rx) = mpsc::channel(ADMISSIONS);
        let (ingress, input_rx) = mpsc::channel(INPUTS);
        let (shutdown, shutdown_rx) = watch::channel(false);
        let digest = world.catalog_digest();
        let regions: Vec<RegionId> = world.regions().map(|region| region.id()).collect();
        let region_timings: Vec<(String, StepTiming)> = world
            .regions()
            .map(|region| {
                (
                    region.definition().key().replace('-', "_"),
                    StepTiming::default(),
                )
            })
            .collect();
        let region_contacts = vec![ContactTotals::default(); region_timings.len()];
        let (reporter, health) = watch::channel(RuntimeHealth {
            accepting: image.is_none(),
            region_timings: region_timings.clone(),
            region_contacts: region_contacts.clone(),
            ..RuntimeHealth::default()
        });
        let gate = Arc::new(AdmissionGate::default());
        let climate = match (db.climate(), catalog.climate()) {
            (Some(record), Some(config)) => {
                let now = Instant::now();
                let utc = crate::persistence::climate::utc_ms(SystemTime::now())?;
                Some(climate::ClimateRuntime::new(
                    record, config, &world, now, utc,
                )?)
            }
            (None, None) => None,
            _ => return None,
        };
        let ground = hunting::GroundState::new()?;
        let chronicles = chronicles::ChroniclesRuntime::new(ground.hunting.clone(), &catalog);
        let mut owner = Owner {
            hot: cutover::Cutover::new(hot_receiver, path),
            db,
            world,
            catalog,
            climate,
            regions,
            residents: BTreeMap::new(),
            rewards: Vec::new(),
            ground,
            chronicles,
            life_settlement: Default::default(),
            ranch: Default::default(),
            lawless: Default::default(),
            arena: Default::default(),
            gate: Arc::clone(&gate),
            admissions: admission_rx,
            identities: identity_rx,
            ingress,
            input_rx,
            pending: VecDeque::new(),
            reporter,
            health: RuntimeHealth {
                region_timings,
                region_contacts,
                ..RuntimeHealth::default()
            },
        };
        if let Some(image) = image {
            owner.start_restored(image)?;
        }
        let handle = Self {
            hot: hot_requests,
            digest,
            admissions,
            identities,
            shutdown,
            health,
            gate,
        };
        Some((handle, tokio::spawn(owner.run(shutdown_rx))))
    }

    pub const fn catalog_digest(&self) -> [u8; 32] {
        self.digest
    }

    pub fn health(&self) -> RuntimeHealth {
        let mut health = self.health.borrow().clone();
        health.accepting = self.gate.accepting();
        health.draining = self.gate.is_draining();
        health
    }

    pub fn begin_shutdown(&self) {
        self.gate.set_draining(true);
        self.shutdown.send_replace(true);
    }

    pub async fn attach(
        &self,
        authenticated: AuthenticatedCharacter,
    ) -> Result<Session, AdmitError> {
        self.attach_with_peer(authenticated, None, false).await
    }

    pub(crate) async fn update_player_identity(
        &self,
        character: CharacterId,
        identity: PlayerIdentity,
        revision: u64,
    ) {
        // The write is already durable. Reattachment reloads it if the owner is shutting down.
        let _ = tokio::time::timeout(
            Duration::from_secs(1),
            self.identities.send((
                character,
                VersionedIdentity {
                    profile: identity,
                    revision,
                },
            )),
        )
        .await;
    }

    pub(crate) async fn attach_with_peer(
        &self,
        authenticated: AuthenticatedCharacter,
        peer: Option<cutover::Peer>,
        wants_player_identities: bool,
    ) -> Result<Session, AdmitError> {
        if !self.gate.accepting() {
            return Err(AdmitError::Busy);
        }
        // ADR-0035: the world opens only after the explorer has been created.
        if authenticated.onboarding_required {
            return Err(AdmitError::Unavailable);
        }
        let remaining = authenticated
            .expires_at
            .duration_since(SystemTime::now())
            .map_err(|_| AdmitError::Unavailable)?;
        let expires_at = CredentialExpiry {
            wall: authenticated.expires_at,
            monotonic: Instant::now()
                .checked_add(remaining)
                .ok_or(AdmitError::Unavailable)?,
        };
        let (reply, result) = oneshot::channel();
        self.admissions
            .try_send(Admission {
                peer,
                stored: authenticated.character,
                stabled: authenticated.stabled,
                roster: authenticated.roster,
                belt: authenticated.belt,
                gear: authenticated.gear,
                customization: authenticated.customization,
                outfit: authenticated.outfit,
                life: authenticated.life,
                carried_weapons: authenticated.carried_weapons,
                entitled_weapons: authenticated.entitled_weapons,
                carriage_revision: authenticated.carriage_revision,
                appearance: authenticated.appearance,
                identity: authenticated.identity,
                public_identity: authenticated.public_identity,
                wants_player_identities,
                account_session: authenticated.account_session,
                wallet: authenticated.wallet,
                expires_at,
                reply,
            })
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => AdmitError::Busy,
                mpsc::error::TrySendError::Closed(_) => AdmitError::Unavailable,
            })?;
        result.await.map_err(|_| AdmitError::Unavailable)?
    }
}

pub(super) struct Admission {
    pub peer: Option<cutover::Peer>,
    pub appearance: u8,
    /// ADR-0047: the permanent custom look, if the explorer has one.
    pub(super) identity: Option<crate::persistence::accounts::StoredIdentity>,
    pub(super) public_identity: Option<VersionedIdentity>,
    pub(super) wants_player_identities: bool,
    pub account_session: Option<[u8; 32]>,
    pub(super) stored: StoredCharacter,
    /// ADR-0031: experience of the mounts other than the starter.
    pub(super) carriage_revision: u64,
    pub(super) stabled: Vec<(String, u32)>,
    /// ADR-0035: the owned dinosaurs as individuals and the owned weapons.
    pub(super) roster: Option<Vec<tbg_world_core::RosterEntry>>,
    /// ECO04: the carried weapon instances; `None` keeps the legacy masks.
    pub(super) belt: Option<Vec<tbg_world_protocol::WeaponCard>>,
    /// ECO05: the gear installed on the owned dinosaurs, without catalog stats.
    pub(super) gear: Vec<tbg_world_protocol::GearCard>,
    /// ADR-0055: per-individual cosmetic mount skins read at authentication.
    pub(super) customization: Vec<crate::persistence::customization::MountState>,
    /// ADR-0056: the attire revision and the worn pieces, without catalog stats.
    pub(super) outfit: Option<(u32, Vec<tbg_world_protocol::WearCard>)>,
    /// ECO06: the stored health and record; `None` without independent life.
    pub(super) life: Option<crate::persistence::life::StoredLife>,
    pub(super) carried_weapons: u16,
    pub(super) entitled_weapons: u16,
    pub(super) wallet: Wallet,
    pub(super) expires_at: CredentialExpiry,
    pub(super) reply: oneshot::Sender<Result<Session, AdmitError>>,
}

pub(super) struct Resident {
    appearance: appearance::AppearanceState,
    public_identity: Option<Arc<VersionedIdentity>>,
    farm: Option<farmers::Pending>,
    vault: Option<vault::Pending>,
    market: Option<market::Pending>,
    workshop: Option<workshop::Pending>,
    /// ADR-0052: the ranch request in flight and the board revision this session holds.
    ranch: Option<ranch::Pending>,
    ranch_board: Option<(tbg_world_core::SessionBinding, u64)>,
    carriage_revision: u64,
    pub(super) handle: EntityHandle,
    pub(super) location: Location,
    pub(super) session: Option<SessionState>,
    pub(super) retired_at: Option<Instant>,
    pub(super) passage: Option<PassageEntry>,
    pub(super) transfer: Option<Handoff>,
    pub(super) wallet: Wallet,
    pub(super) combat_retained_until: Option<Instant>,
    pub(super) respawn_reservation: Option<tbg_world_core::CharacterReservation>,
    pub(super) respawn_control: Option<OwnedSemaphorePermit>,
    pub(super) progress: Progress,
    /// ECO04: the carried weapons' provenance, pushed belt and wear writes.
    pub(super) armory: armory::Armory,
    /// ECO05: the stable gear request in flight and gear rereads.
    pub(super) gear: mount_gear::GearState,
    /// ADR-0055: per-individual cosmetic styles and the customization request in flight.
    pub(super) customization: BTreeMap<u64, tbg_world_protocol::MountStyle>,
    customization_pending: Option<customization::Pending>,
    /// ECO06: the batched life writes, the life request in flight and the owner's view.
    pub(super) life: life_service::LifeState,
    /// ADR-0056: the outfit request in flight and outfit rereads.
    pub(super) outfit: outfit::OutfitState,
    /// ADR-0057: Lawless Frontier social/chat caches, active channel, and pending requests.
    pub(super) lawless: lawless::ResidentLawless,
    /// ADR-0064: per-region walked map discovery grids and survey chart purchase state.
    pub(super) discovery: discovery::ResidentDiscovery,
    /// ADR-0067: the explorer's Chronicles journal, its flush and the claim in flight.
    pub(super) chronicles: chronicles::ResidentChronicles,
    /// ADR-0070: the explorer's arena record, its load and the last arena view sent.
    pub(super) arena: arena::ResidentArena,
}

impl Resident {
    fn update_player_identity(&mut self, identity: VersionedIdentity) {
        if self
            .public_identity
            .as_ref()
            .is_none_or(|current| current.revision < identity.revision)
        {
            self.public_identity = Some(Arc::new(identity));
        }
    }
}

pub(super) struct Staged {
    pub(super) input: QueuedInput,
    pub(super) operation: Operation,
    pub(super) route: ControlLease,
}

pub(super) struct Owner {
    hot: cutover::Cutover,
    pub(super) world: WorldState,
    pub(super) catalog: Catalog,
    climate: Option<climate::ClimateRuntime>,
    pub(super) regions: Vec<RegionId>,
    pub(super) db: Database,
    pub(super) residents: BTreeMap<CharacterId, Resident>,
    rewards: Vec<PendingReward>,
    ground: hunting::GroundState,
    /// ADR-0067: the shared quest index, NPC positions and the bounded event inbox.
    chronicles: chronicles::ChroniclesRuntime,
    /// ECO06: deaths being settled and the loot expiry sweep.
    life_settlement: life_service::Settlement,
    /// ADR-0052: the public ranch board and its off-tick refresh.
    ranch: ranch::BoardState,
    /// ADR-0057: Lawless Frontier disputable world events and physical PvP loot bags.
    lawless: lawless::LawlessRuntime,
    /// ADR-0070: arena events to settle and finished bouts being written.
    arena: arena::ArenaRuntime,
    pub(super) gate: Arc<AdmissionGate>,
    pub(super) admissions: mpsc::Receiver<Admission>,
    identities: mpsc::Receiver<(CharacterId, VersionedIdentity)>,
    pub(super) ingress: mpsc::Sender<QueuedInput>,
    pub(super) input_rx: mpsc::Receiver<QueuedInput>,
    pub(super) pending: VecDeque<QueuedInput>,
    pub(super) reporter: watch::Sender<RuntimeHealth>,
    pub(super) health: RuntimeHealth,
}

pub(super) type Applied = BTreeMap<(ControlLease, ClientSeq), ResultCode>;

pub(super) fn spawn_admitted(
    world: &mut WorldState,
    stored: &StoredCharacter,
    stabled: &[(String, u32)],
    roster: Option<&[tbg_world_core::RosterEntry]>,
) -> Result<EntityHandle, AdmitError> {
    let reservation = world
        .reserve_character(stored.region, stored.character)
        .map_err(admit_error)?;
    match roster {
        Some(roster) => world.spawn_reserved_with_roster(
            reservation,
            stored.revision,
            stored.position,
            stored.experience,
            stabled,
            roster,
        ),
        None => world.spawn_reserved_with_mounts(
            reservation,
            stored.revision,
            stored.position,
            stored.experience,
            stabled,
        ),
    }
    .map_err(admit_error)
}

fn admit_error(error: WorldError) -> AdmitError {
    match error {
        WorldError::CharacterCapacity | WorldError::EntityCapacity => AdmitError::Busy,
        _ => AdmitError::InvalidLocation,
    }
}

pub(super) fn queue_movement(
    world: &mut WorldState,
    route: ControlLease,
    seq: ClientSeq,
    operation: Operation,
) -> Operation {
    let queued = match &operation {
        Operation::Move {
            direction, pace, ..
        } => world.enqueue_paced_movement(route, seq, *direction, *pace),
        Operation::Ride { command, .. } => world.enqueue_ride(route, seq, *command),
        Operation::Loadout { command, .. } => world.enqueue_loadout(route, seq, command.clone()),
        _ => return operation,
    };
    match queued {
        Ok(_) => operation,
        Err(WorldError::CommandCapacity) => Operation::Resolve(ResultCode::Busy),
        Err(_) => Operation::Resolve(ResultCode::RuleRejected),
    }
}

pub(super) fn detach(
    world: &mut WorldState,
    resident: &mut Resident,
    now: Instant,
    reason: CloseReason,
) {
    if let Some(session) = resident.session.take() {
        let _ = world.detach_control(session.lease);
        session.revoke(reason);
        resident.retired_at = Some(now + DISCONNECT_GRACE);
        resident.combat_retained_until = Some(now + COMBAT_RETENTION);
        resident.respawn_control = None;
    }
}

pub(super) fn position(world: &WorldState, entity: EntityHandle) -> Option<Position> {
    Some(
        world
            .region(entity.region)?
            .entity_view(entity)
            .ok()?
            .pose
            .position,
    )
}
