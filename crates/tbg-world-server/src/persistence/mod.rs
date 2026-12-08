//! Bounded asynchronous PostgreSQL storage for the Origins authority.

pub(crate) mod accounts;
pub(crate) mod arena;
pub(crate) mod armory;
pub(crate) mod caravan;
mod checkpoint;
pub(crate) mod chronicles;
pub(crate) mod clan;
pub(crate) mod climate;
mod config;
pub(crate) mod customization;
pub(crate) mod discovery;
mod economy_report;
pub use economy_report::report_window;
pub(crate) mod farmers;
pub(crate) mod ground;
mod identity;
#[cfg(test)]
mod lawless_pg_test;
pub(crate) mod life;
pub(crate) mod market;
#[cfg(test)]
mod mount_experience_pg_test;
pub(crate) mod mount_gear;
pub(crate) mod outfit;
pub(crate) mod ranch;
mod reward;
mod roster;
mod schema;
pub(crate) mod social;
mod telemetry;
mod transfer;
pub(crate) mod vault;
mod workers;
pub(crate) mod workshop;
pub(crate) mod world_events;

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use tbg_world_core::{
    CharacterId, CharacterRevision, WorldId,
    content::{Catalog, CatalogDigest},
};
use tokio::sync::{Mutex, mpsc, oneshot, watch};
use tokio_postgres::error::SqlState;

pub use checkpoint::Checkpoint;
pub use config::{DatabaseConfig, DatabasePurpose};
pub(crate) use identity::VersionedIdentity;
pub use identity::{AuthenticatedCharacter, CredentialDigest, StoredCharacter, credential_digest};
pub use reward::{RewardReceipt, RewardRequest, Wallet};
pub use transfer::{TransferDecision, TransferReceipt, TransferRequest};

use checkpoint::PreparedCheckpoint;
use reward::PreparedReward;
use schema::CatalogBinding;
use telemetry::{DatabaseMetrics, Telemetry};
use transfer::PreparedTransfer;
use workers::{
    CheckpointRequest, IdentityRequest, Job, checkpoint_worker, driver_is_live, identity_worker,
    runtime_client,
};

const IDENTITY_QUEUE: usize = 64;
const CHECKPOINT_QUEUE: usize = 128;
const IDENTITY_WORKERS: usize = 4;
pub(super) const OPERATION_DEADLINE: Duration = Duration::from_secs(3);
const MAX_CREDENTIAL_LIFETIME_MICROS: i64 = 24 * 60 * 60 * 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageError {
    UnsafeConfiguration,
    Incompatible,
    Busy,
    RejectedCredential,
    InvalidCredentialLifetime,
    InvalidPlacement,
    Conflict,
    RejectedOperation,
    Unavailable,
    UnknownOutcome,
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnsafeConfiguration => "invalid Origins database configuration",
            Self::Incompatible => "incompatible Origins database or durable state",
            Self::Busy => "Origins database work is busy",
            Self::RejectedCredential => "development credential rejected",
            Self::InvalidCredentialLifetime => "invalid development credential lifetime",
            Self::InvalidPlacement => "invalid checkpoint placement or revision",
            Self::Conflict => "durable operation conflicts with current state",
            Self::RejectedOperation => "PostgreSQL rejected the durable operation",
            Self::Unavailable => "Origins database unavailable",
            Self::UnknownOutcome => "durable operation outcome is unknown",
        })
    }
}

impl std::error::Error for StorageError {}

/// Every accepted job owns a single completion slot before reaching a worker.
pub(super) type Completion<T> = oneshot::Sender<Result<T, StorageError>>;
type Received<T> = oneshot::Receiver<Result<T, StorageError>>;

struct WriterReservation {
    queue: mpsc::OwnedPermit<Job<CheckpointRequest>>,
    driver_exit: watch::Receiver<bool>,
}

impl WriterReservation {
    fn dispatch(self, request: CheckpointRequest) -> Result<(), StorageError> {
        if !driver_is_live(&self.driver_exit) {
            return Err(StorageError::Unavailable);
        }
        self.queue.send(Job::new(request));
        Ok(())
    }
}

/// Capacity for one location decision and its completion, held before fencing.
pub struct TransferPermit {
    writer: WriterReservation,
    binding: Arc<CatalogBinding>,
    completion: Completion<TransferReceipt>,
    result: Received<TransferReceipt>,
}

impl TransferPermit {
    /// An error here leaves the request undispatched. After dispatch, an
    /// absent completion must be resolved with the same durable request ID.
    pub fn dispatch(
        self,
        request: TransferRequest,
        decision: TransferDecision,
    ) -> Result<Received<TransferReceipt>, StorageError> {
        let prepared = PreparedTransfer::new(request, &self.binding)?;
        self.writer.dispatch(CheckpointRequest::Transfer(
            prepared,
            decision,
            self.completion,
        ))?;
        Ok(self.result)
    }
}

/// Bounded writer and completion capacity reserved before a lethal hit.
pub struct RewardPermit {
    writer: WriterReservation,
    binding: Arc<CatalogBinding>,
    completion: Completion<RewardReceipt>,
    result: Received<RewardReceipt>,
}

impl RewardPermit {
    /// After dispatch, a lost completion can only be retried with the same
    /// original reward request. Dropping an unused permit admits no work.
    pub fn dispatch(self, request: RewardRequest) -> Result<Received<RewardReceipt>, StorageError> {
        let prepared = PreparedReward::new(request, &self.binding)?;
        self.writer
            .dispatch(CheckpointRequest::Reward(prepared, self.completion))?;
        Ok(self.result)
    }
}

#[derive(Clone)]
struct CheckpointWriter {
    requests: mpsc::Sender<Job<CheckpointRequest>>,
    closed: watch::Receiver<bool>,
    lost: watch::Receiver<bool>,
}

impl CheckpointWriter {
    fn is_available(&self) -> bool {
        !self.requests.is_closed() && driver_is_live(&self.lost)
    }
}

#[derive(Clone)]
pub struct Database {
    identity: mpsc::Sender<Job<IdentityRequest>>,
    identity_drivers: Vec<watch::Receiver<bool>>,
    checkpoints: Option<CheckpointWriter>,
    binding: Arc<CatalogBinding>,
    telemetry: Arc<Telemetry>,
    climate: Option<climate::ClimateRecord>,
}

impl Database {
    pub async fn migrate(config: &DatabaseConfig, catalog: &Catalog) -> Result<(), StorageError> {
        schema::migrate(config, catalog).await
    }

    pub async fn rebind_catalog(
        config: &DatabaseConfig,
        expected: CatalogDigest,
        replacement: &Catalog,
    ) -> Result<(), StorageError> {
        schema::rebind_catalog(config, expected, replacement).await
    }

    /// Open the verified database for local credential operations.
    pub async fn open(config: &DatabaseConfig, catalog: &Catalog) -> Result<Self, StorageError> {
        Self::open_workers(config, catalog, false).await
    }

    /// Acquire exclusive database authority before opening the checkpoint writer.
    pub async fn open_authority(
        config: &DatabaseConfig,
        catalog: &Catalog,
    ) -> Result<Self, StorageError> {
        Self::open_workers(config, catalog, true).await
    }

    async fn open_workers(
        config: &DatabaseConfig,
        catalog: &Catalog,
        authority: bool,
    ) -> Result<Self, StorageError> {
        let binding = Arc::new(CatalogBinding::new(catalog)?);
        let telemetry = Arc::new(Telemetry::default());
        let mut auth_clients = Vec::with_capacity(IDENTITY_WORKERS);
        let mut identity_drivers = Vec::with_capacity(IDENTITY_WORKERS);
        for _ in 0..IDENTITY_WORKERS {
            let (exit, lost) = watch::channel(false);
            auth_clients.push(runtime_client(config, &binding, exit).await?);
            identity_drivers.push(lost);
        }

        let mut climate = None;
        let checkpoints = if authority {
            let (driver_exit, lost) = watch::channel(false);
            let client = runtime_client(config, &binding, driver_exit).await?;
            schema::admit_authority(&client).await?;
            if let Some(profile) = catalog.climate() {
                climate = Some(
                    tokio::time::timeout(
                        OPERATION_DEADLINE,
                        climate::load(&client, WorldId::FIRST, profile),
                    )
                    .await
                    .map_err(|_| StorageError::Unavailable)??,
                );
            }
            let (requests, receiver) = mpsc::channel(CHECKPOINT_QUEUE);
            let (released, closed) = watch::channel(false);
            tokio::spawn(checkpoint_worker(
                client,
                Arc::clone(&binding),
                lost.clone(),
                receiver,
                released,
                Arc::clone(&telemetry),
            ));
            Some(CheckpointWriter {
                requests,
                closed,
                lost,
            })
        } else {
            None
        };

        let (identity, identity_receiver) = mpsc::channel(IDENTITY_QUEUE);
        let identity_receiver = Arc::new(Mutex::new(identity_receiver));
        for (client, lost) in auth_clients.into_iter().zip(&identity_drivers) {
            tokio::spawn(identity_worker(
                client,
                Arc::clone(&binding),
                lost.clone(),
                Arc::clone(&identity_receiver),
                Arc::clone(&telemetry),
            ));
        }
        Ok(Self {
            identity,
            identity_drivers,
            checkpoints,
            binding,
            telemetry,
            climate,
        })
    }

    pub(crate) fn climate(&self) -> Option<climate::ClimateRecord> {
        self.climate
    }

    /// Observe the writer draining and PostgreSQL confirming release of its lock.
    pub fn authority_closed(&self) -> Option<watch::Receiver<bool>> {
        self.checkpoints
            .as_ref()
            .map(|writer| writer.closed.clone())
    }

    /// Observe the exit of the sole connection that holds the authority lock.
    pub fn authority_lost(&self) -> Option<watch::Receiver<bool>> {
        self.checkpoints.as_ref().map(|writer| writer.lost.clone())
    }

    pub fn is_available(&self) -> bool {
        !self.identity.is_closed()
            && self.identity_drivers.iter().any(driver_is_live)
            && self
                .checkpoints
                .as_ref()
                .is_none_or(CheckpointWriter::is_available)
    }

    pub(crate) fn metrics(&self) -> DatabaseMetrics {
        let identity = self
            .identity
            .max_capacity()
            .saturating_sub(self.identity.capacity());
        let writer = self.checkpoints.as_ref().map_or(0, |writer| {
            writer
                .requests
                .max_capacity()
                .saturating_sub(writer.requests.capacity())
        });
        self.telemetry.snapshot(identity, writer)
    }

    /// Independent of authentication lanes and per-operation SQL failures.
    pub fn checkpoint_authority_available(&self) -> bool {
        self.checkpoints
            .as_ref()
            .is_some_and(CheckpointWriter::is_available)
    }

    pub async fn authenticate(
        &self,
        token: &[u8; 32],
    ) -> Result<AuthenticatedCharacter, StorageError> {
        self.authenticate_digest(credential_digest(token)).await
    }

    pub(crate) async fn authenticate_digest(
        &self,
        digest: [u8; 32],
    ) -> Result<AuthenticatedCharacter, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Authenticate(digest, complete))?;
        result.await.map_err(|_| StorageError::Unavailable)?
    }

    pub(crate) fn try_ground(
        &self,
        request: ground::Round,
    ) -> Result<Received<ground::Settled>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.reserve_writer()?
            .dispatch(CheckpointRequest::Ground(request, complete))?;
        Ok(result)
    }
    pub(crate) fn try_vault(
        &self,
        request: vault::Request,
    ) -> Result<oneshot::Receiver<Result<tbg_world_protocol::VaultView, StorageError>>, StorageError>
    {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Vault(request, complete))?;
        Ok(result)
    }
    pub(crate) fn try_farmer(
        &self,
        request: farmers::Request,
    ) -> Result<oneshot::Receiver<Result<tbg_world_protocol::FarmNotice, StorageError>>, StorageError>
    {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Farmer(request, complete))?;
        Ok(result)
    }
    pub(crate) fn try_market(
        &self,
        request: market::Request,
    ) -> Result<oneshot::Receiver<Result<tbg_world_protocol::MarketView, StorageError>>, StorageError>
    {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Market(request, complete))?;
        Ok(result)
    }
    /// ADR-0052: a ranch request at a counter the authority found in reach.
    pub(crate) fn try_ranch(
        &self,
        request: ranch::Request,
    ) -> Result<oneshot::Receiver<Result<ranch::Outcome, StorageError>>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Ranch(request, complete))?;
        Ok(result)
    }
    /// ADR-0052: restock what elapsed time allows and read the public board, off the tick.
    pub(crate) fn try_ranch_refresh(
        &self,
        hunting: Arc<ground::rules::Hunting>,
        ranch: String,
    ) -> Result<oneshot::Receiver<Result<tbg_world_protocol::RanchBoard, StorageError>>, StorageError>
    {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::RanchRefresh(hunting, ranch, complete))?;
        Ok(result)
    }
    pub(crate) fn try_workshop(
        &self,
        request: workshop::Request,
    ) -> Result<oneshot::Receiver<Result<tbg_world_protocol::CraftView, StorageError>>, StorageError>
    {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Workshop(request, complete))?;
        Ok(result)
    }
    /// ECO05: inspect, equip or unequip mount gear at Casa da Montaria.
    pub(crate) fn try_mount_gear(
        &self,
        request: mount_gear::Request,
    ) -> Result<Received<mount_gear::Outcome>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::MountGear(request, complete))?;
        Ok(result)
    }
    /// ADR-0055: inspect, unlock or apply per-individual cosmetic mount skins.
    pub(crate) fn try_customization(
        &self,
        request: customization::Request,
    ) -> Result<Received<customization::Reply>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::MountCustomization(request, complete))?;
        Ok(result)
    }
    /// ADR-0056: inspect, wear, remove or dye the explorer's outfit.
    pub(crate) fn try_outfit(
        &self,
        request: outfit::Request,
    ) -> Result<Received<outfit::Outcome>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Outfit(request, complete))?;
        Ok(result)
    }
    /// ECO04: reread the carried weapons after a pickup changed the bag.
    pub(crate) fn try_belt(
        &self,
        character: i64,
    ) -> Result<Received<(u64, Vec<tbg_world_protocol::WeaponCard>)>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Belt(character, complete))?;
        Ok(result)
    }
    pub(crate) fn try_account(
        &self,
        operation: accounts::Request,
    ) -> Result<oneshot::Receiver<Result<accounts::Reply, StorageError>>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Account(operation, complete))?;
        Ok(result)
    }
    pub(crate) async fn account(
        &self,
        operation: accounts::Request,
    ) -> Result<accounts::Reply, StorageError> {
        self.try_account(operation)?
            .await
            .map_err(|_| StorageError::UnknownOutcome)?
    }

    pub async fn issue_credential(
        &self,
        token: &[u8; 32],
        lifetime: Duration,
    ) -> Result<StoredCharacter, StorageError> {
        let micros = i64::try_from(lifetime.as_micros())
            .ok()
            .filter(|micros| (1..=MAX_CREDENTIAL_LIFETIME_MICROS).contains(micros))
            .ok_or(StorageError::InvalidCredentialLifetime)?;
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Issue(
            credential_digest(token),
            micros,
            complete,
        ))?;
        result.await.map_err(|_| StorageError::UnknownOutcome)?
    }

    pub async fn revoke_credential(&self, token: &[u8; 32]) -> Result<(), StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Revoke(credential_digest(token), complete))?;
        result.await.map_err(|_| StorageError::UnknownOutcome)?
    }

    /// Submit one sample without waiting on a worker or acquiring a database connection.
    pub fn try_checkpoint(
        &self,
        checkpoint: Checkpoint,
    ) -> Result<Received<CharacterRevision>, StorageError> {
        self.try_respawn_checkpoint(checkpoint, checkpoint.region)
    }

    pub(crate) fn try_respawn_checkpoint(
        &self,
        checkpoint: Checkpoint,
        destination: tbg_world_core::RegionId,
    ) -> Result<Received<CharacterRevision>, StorageError> {
        let checkpoint = PreparedCheckpoint::new(checkpoint, destination, &self.binding)?;
        let (completion, result) = oneshot::channel();
        self.submit_checkpoint(CheckpointRequest::Write(checkpoint, completion))?;
        Ok(result)
    }

    /// Submit a monotonic write of one ledger's experience on the location
    /// writer (ADR-0024, ADR-0031, ADR-0052).
    pub fn try_record_experience(
        &self,
        world: WorldId,
        character: CharacterId,
        mount: tbg_world_core::MountLedger,
        experience: u32,
    ) -> Result<Received<()>, StorageError> {
        let (completion, result) = oneshot::channel();
        self.submit_checkpoint(CheckpointRequest::Experience {
            world: checkpoint::bigint(world.get())?,
            character: checkpoint::bigint(character.get())?,
            mount,
            experience: i64::from(experience),
            completion,
        })?;
        Ok(result)
    }

    /// ECO06: store the live health, fallen dinosaurs and record on the single-writer lane.
    pub(crate) fn try_record_life(
        &self,
        snapshot: life::Snapshot,
    ) -> Result<Received<()>, StorageError> {
        let (completion, result) = oneshot::channel();
        self.submit_checkpoint(CheckpointRequest::LifeWrite {
            snapshot,
            completion,
        })?;
        Ok(result)
    }

    /// ECO06: a recovery, consumption, claim or inspection, ordered after the life writes.
    pub(crate) fn try_life(
        &self,
        request: life::Request,
    ) -> Result<Received<life::Outcome>, StorageError> {
        let (completion, result) = oneshot::channel();
        self.submit_checkpoint(CheckpointRequest::Life(request, completion))?;
        Ok(result)
    }

    /// ECO06: record a death and move PvP loot into escrow.
    pub(crate) fn try_seize(
        &self,
        seizure: life::Seizure,
    ) -> Result<Received<Vec<tbg_world_protocol::LootGood>>, StorageError> {
        let (completion, result) = oneshot::channel();
        self.submit_checkpoint(CheckpointRequest::Seize(seizure, completion))?;
        Ok(result)
    }

    /// ECO06: return unclaimed loot to its victims.
    pub(crate) fn try_expire_loot(&self) -> Result<Received<usize>, StorageError> {
        let (completion, result) = oneshot::channel();
        self.submit_checkpoint(CheckpointRequest::ExpireLoot(completion))?;
        Ok(result)
    }

    /// ECO06: one page of the wanted board.
    pub(crate) fn try_wanted(
        &self,
        page: u8,
    ) -> Result<Received<(u8, Vec<life::Bandit>)>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Wanted(page, complete))?;
        Ok(result)
    }

    /// ADR-0057: list all active physical PvP loot bags across regions.
    pub(crate) fn try_list_loot_bags(
        &self,
    ) -> Result<Received<std::collections::BTreeMap<i64, Vec<life::bags::ActiveBag>>>, StorageError>
    {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::LootBagsList(complete))?;
        Ok(result)
    }

    /// ADR-0057: inspect or take items from a physical PvP loot bag.
    pub(crate) fn try_loot_bag(
        &self,
        request: life::bags::BagRequest,
    ) -> Result<Received<life::bags::BagOutcome>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::LootBag(request, complete))?;
        Ok(result)
    }

    /// ADR-0057: deadline-driven disputable world events sync & schedule.
    pub(crate) fn try_world_events_sync(
        &self,
        cfg: tbg_world_core::content::WorldEventConfig,
        online_players: usize,
        red_enabled: bool,
        events_enabled: bool,
    ) -> Result<Received<Vec<tbg_world_protocol::WorldEventRow>>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::WorldEventsSync {
            cfg,
            online_players,
            red_enabled,
            events_enabled,
            completion: complete,
        })?;
        Ok(result)
    }

    /// ADR-0057: complete a world event claim or vein collection atomically.
    pub(crate) fn try_world_event_claim(
        &self,
        cfg: tbg_world_core::content::WorldEventConfig,
        request: world_events::ClaimRequest,
    ) -> Result<Received<world_events::ClaimOutcome>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::WorldEventClaim(cfg, request, complete))?;
        Ok(result)
    }

    /// ADR-0057: caravan cargo and regional transport contract operation.
    pub(crate) fn try_caravan(
        &self,
        cfg: tbg_world_core::content::CaravanConfig,
        request: caravan::CaravanRequest,
    ) -> Result<Received<caravan::CaravanOutcome>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Caravan(cfg, request, complete))?;
        Ok(result)
    }

    /// ADR-0057: deadline sweep expiring overdue transport contracts.
    pub(crate) fn try_expire_contracts(&self) -> Result<Received<usize>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::ExpireContracts(complete))?;
        Ok(result)
    }

    /// ADR-0057: clan, role, invite, and bilateral alliance operation.
    pub(crate) fn try_clan(
        &self,
        request: clan::ClanRequest,
    ) -> Result<Received<clan::ClanOutcome>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Clan(request, complete))?;
        Ok(result)
    }

    /// ADR-0057: party roster and invite operation.
    pub(crate) fn try_party(
        &self,
        request: social::PartyRequest,
    ) -> Result<Received<social::PartyOutcome>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Party(request, complete))?;
        Ok(result)
    }

    /// ADR-0057: load social/chat/cargo metadata once on session admission.
    pub(crate) fn try_load_social_meta(
        &self,
        who: i64,
        active_mount: Option<u64>,
        mount_capacity: u16,
    ) -> Result<Received<social::SocialMeta>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::SocialMeta {
            who,
            active_mount,
            mount_capacity,
            completion: complete,
        })?;
        Ok(result)
    }

    /// ADR-0057: block, unblock, or report a chat message.
    pub(crate) fn try_chat_mod(
        &self,
        request: social::ChatModRequest,
    ) -> Result<Received<social::ChatModOutcome>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::ChatMod(request, complete))?;
        Ok(result)
    }

    /// ADR-0070: load an explorer's arena record (`None` without migration 1022).
    pub(crate) fn try_arena_load(
        &self,
        who: i64,
    ) -> Result<Received<Option<tbg_world_protocol::ArenaRecord>>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::ArenaLoad(who, complete))?;
        Ok(result)
    }

    /// ADR-0070: write one finished bout and its fighters' records, once.
    pub(crate) fn try_arena_settle(
        &self,
        bout: arena::BoutSettle,
    ) -> Result<Received<bool>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::ArenaSettle(bout, complete))?;
        Ok(result)
    }

    /// ADR-0064: load persisted map discovery bitsets and regional chart flags on admission.
    pub(crate) fn try_discovery_load(
        &self,
        who: i64,
    ) -> Result<Received<discovery::StoredDiscovery>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::DiscoveryLoad(who, complete))?;
        Ok(result)
    }

    /// ADR-0064: batch-flush dirty walked-cell discovery bitsets asynchronously.
    pub(crate) fn try_discovery_flush(
        &self,
        batch: discovery::FlushBatch,
    ) -> Result<Received<()>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::DiscoveryFlush(batch, complete))?;
        Ok(result)
    }

    /// ADR-0064: purchase a regional survey chart at Explorer City atomically (`C016`).
    pub(crate) fn try_buy_chart(
        &self,
        request: discovery::BuyChartRequest,
    ) -> Result<Received<discovery::BuyChartOutcome>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::BuyChart(request, complete))?;
        Ok(result)
    }

    /// ADR-0067: hydrate one explorer's Chronicles on admission.
    pub(crate) fn try_chronicles_load(
        &self,
        who: i64,
    ) -> Result<Received<Option<chronicles::StoredChronicles>>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::ChroniclesLoad(who, complete))?;
        Ok(result)
    }

    /// ADR-0067: write the dirty non-economic quest counters behind the tick.
    pub(crate) fn try_chronicles_flush(
        &self,
        batch: chronicles::FlushBatch,
    ) -> Result<Received<()>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::ChroniclesFlush(batch, complete))?;
        Ok(result)
    }

    /// ADR-0067: settle one ready quest in a single durable transaction (`C-R01`).
    pub(crate) fn try_chronicles_claim(
        &self,
        request: chronicles::ClaimRequest,
    ) -> Result<Received<chronicles::ClaimOutcome>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::ChroniclesClaim(request, complete))?;
        Ok(result)
    }

    /// ADR-0067: hand the goods of open delivery objectives to an NPC, durably.
    pub(crate) fn try_chronicles_deliver(
        &self,
        request: chronicles::DeliverRequest,
    ) -> Result<Received<chronicles::DeliverOutcome>, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::ChroniclesDeliver(request, complete))?;
        Ok(result)
    }

    /// ECO04: record live weapon wear on the single-writer lane, off the simulation tick.
    pub(crate) fn try_record_wear(
        &self,
        character: CharacterId,
        reports: Vec<armory::Wear>,
    ) -> Result<Received<()>, StorageError> {
        let (completion, result) = oneshot::channel();
        self.submit_checkpoint(CheckpointRequest::Wear {
            character: checkpoint::bigint(character.get())?,
            reports,
            completion,
        })?;
        Ok(result)
    }

    /// Read current durable placement after the sole writer's older attempts.
    /// Admission's independent read connection cannot settle an uncertain write.
    pub fn try_reconcile_location(
        &self,
        world: WorldId,
        character: CharacterId,
    ) -> Result<Received<StoredCharacter>, StorageError> {
        let (completion, result) = oneshot::channel();
        self.submit_checkpoint(CheckpointRequest::Reconcile {
            world: checkpoint::bigint(world.get())?,
            character: checkpoint::bigint(character.get())?,
            completion,
        })?;
        Ok(result)
    }

    /// Reserve bounded worker and completion capacity without waiting on I/O.
    pub fn try_reserve_transfer(&self) -> Result<TransferPermit, StorageError> {
        let writer = self.reserve_writer()?;
        let (completion, result) = oneshot::channel();
        Ok(TransferPermit {
            writer,
            binding: Arc::clone(&self.binding),
            completion,
            result,
        })
    }

    /// Reserve receipt settlement before the related combat mutation.
    pub fn try_reserve_reward(&self) -> Result<RewardPermit, StorageError> {
        let writer = self.reserve_writer()?;
        let (completion, result) = oneshot::channel();
        Ok(RewardPermit {
            writer,
            binding: Arc::clone(&self.binding),
            completion,
            result,
        })
    }

    fn reserve_writer(&self) -> Result<WriterReservation, StorageError> {
        let writer = self.telemetry.submission(self.checkpoint_writer())?;
        let queue = self.telemetry.submission(
            writer
                .requests
                .clone()
                .try_reserve_owned()
                .map_err(queue_error),
        )?;
        Ok(WriterReservation {
            queue,
            driver_exit: writer.lost.clone(),
        })
    }

    fn submit_identity(&self, request: IdentityRequest) -> Result<(), StorageError> {
        let result = if self.is_available() {
            submit(&self.identity, request)
        } else {
            Err(StorageError::Unavailable)
        };
        self.telemetry.submission(result)
    }

    fn submit_checkpoint(&self, request: CheckpointRequest) -> Result<(), StorageError> {
        let writer = self.telemetry.submission(self.checkpoint_writer())?;
        self.telemetry.submission(submit(&writer.requests, request))
    }

    fn checkpoint_writer(&self) -> Result<&CheckpointWriter, StorageError> {
        self.checkpoints
            .as_ref()
            .filter(|writer| writer.is_available())
            .ok_or(StorageError::Unavailable)
    }
}

fn submit<T>(sender: &mpsc::Sender<Job<T>>, request: T) -> Result<(), StorageError> {
    sender.try_send(Job::new(request)).map_err(queue_error)
}

fn queue_error<T>(error: mpsc::error::TrySendError<T>) -> StorageError {
    match error {
        mpsc::error::TrySendError::Full(_) => StorageError::Busy,
        mpsc::error::TrySendError::Closed(_) => StorageError::Unavailable,
    }
}

pub(super) fn statement_failure(error: tokio_postgres::Error) -> StorageError {
    match error.as_db_error().map(|failure| failure.code()) {
        Some(code)
            if *code == SqlState::INSUFFICIENT_PRIVILEGE || code.code().starts_with("23") =>
        {
            StorageError::RejectedOperation
        }
        _ => StorageError::Unavailable,
    }
}

pub(super) fn commit_failure(error: tokio_postgres::Error) -> StorageError {
    if error
        .as_db_error()
        .is_none_or(|failure| *failure.code() == SqlState::T_R_STATEMENT_COMPLETION_UNKNOWN)
    {
        StorageError::UnknownOutcome
    } else {
        statement_failure(error)
    }
}

pub(super) fn uuid_text(id: u128) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        id >> 96,
        id >> 80 & 0xffff,
        id >> 64 & 0xffff,
        id >> 48 & 0xffff,
        id & 0xffff_ffff_ffff,
    )
}
