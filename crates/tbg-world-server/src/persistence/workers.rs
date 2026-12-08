//! Dedicated asynchronous identity and single-writer checkpoint PostgreSQL worker tasks.

use std::future::Future;
use std::sync::Arc;

use tokio::sync::{Mutex, mpsc, watch};
use tokio::time::{Instant, timeout, timeout_at};
use tokio_postgres::Client;

use super::checkpoint::{self, PreparedCheckpoint};
use super::identity::{self, AuthenticatedCharacter, CredentialDigest, StoredCharacter};
use super::reward::{self, PreparedReward, RewardReceipt};
use super::schema::{self, CatalogBinding};
use super::telemetry::{Operation, Telemetry};
use super::transfer::{self, PreparedTransfer, TransferDecision, TransferReceipt};
use super::{Completion, DatabaseConfig, DatabasePurpose, OPERATION_DEADLINE, StorageError};

pub(super) struct Job<T> {
    queued_at: Instant,
    request: T,
}

impl<T> Job<T> {
    pub(super) fn new(request: T) -> Self {
        Self {
            queued_at: Instant::now(),
            request,
        }
    }
}

pub(super) enum IdentityRequest {
    Vault(
        super::vault::Request,
        Completion<tbg_world_protocol::VaultView>,
    ),
    Farmer(
        super::farmers::Request,
        Completion<tbg_world_protocol::FarmNotice>,
    ),
    Market(
        super::market::Request,
        Completion<tbg_world_protocol::MarketView>,
    ),
    Workshop(
        super::workshop::Request,
        Completion<tbg_world_protocol::CraftView>,
    ),
    /// ADR-0052: a ranch purchase or view, and the off-tick restock pass with its board.
    Ranch(super::ranch::Request, Completion<super::ranch::Outcome>),
    RanchRefresh(
        Arc<super::ground::rules::Hunting>,
        String,
        Completion<tbg_world_protocol::RanchBoard>,
    ),
    /// ECO05: a stable gear request.
    MountGear(
        super::mount_gear::Request,
        Completion<super::mount_gear::Outcome>,
    ),
    /// ADR-0055: a per-individual cosmetic mount customization request.
    MountCustomization(
        super::customization::Request,
        Completion<super::customization::Reply>,
    ),
    /// ADR-0056: an outfit request.
    Outfit(super::outfit::Request, Completion<super::outfit::Outcome>),
    /// ECO04: the carried weapons after a pickup changed the bag.
    Belt(i64, Completion<(u64, Vec<tbg_world_protocol::WeaponCard>)>),
    /// ECO06: one page of the wanted board.
    Wanted(u8, Completion<(u8, Vec<super::life::Bandit>)>),
    /// ADR-0057: Lawless Frontier physical loot bags, world events, caravans, clans, parties, chat.
    LootBagsList(Completion<std::collections::BTreeMap<i64, Vec<super::life::bags::ActiveBag>>>),
    LootBag(
        super::life::bags::BagRequest,
        Completion<super::life::bags::BagOutcome>,
    ),
    WorldEventsSync {
        cfg: tbg_world_core::content::WorldEventConfig,
        online_players: usize,
        red_enabled: bool,
        events_enabled: bool,
        completion: Completion<Vec<tbg_world_protocol::WorldEventRow>>,
    },
    WorldEventClaim(
        tbg_world_core::content::WorldEventConfig,
        super::world_events::ClaimRequest,
        Completion<super::world_events::ClaimOutcome>,
    ),
    Caravan(
        tbg_world_core::content::CaravanConfig,
        super::caravan::CaravanRequest,
        Completion<super::caravan::CaravanOutcome>,
    ),
    ExpireContracts(Completion<usize>),
    Clan(
        super::clan::ClanRequest,
        Completion<super::clan::ClanOutcome>,
    ),
    Party(
        super::social::PartyRequest,
        Completion<super::social::PartyOutcome>,
    ),
    SocialMeta {
        who: i64,
        active_mount: Option<u64>,
        mount_capacity: u16,
        completion: Completion<super::social::SocialMeta>,
    },
    ChatMod(
        super::social::ChatModRequest,
        Completion<super::social::ChatModOutcome>,
    ),
    /// ADR-0064: load, flush, and buy regional map discovery charts.
    DiscoveryLoad(i64, Completion<super::discovery::StoredDiscovery>),
    DiscoveryFlush(super::discovery::FlushBatch, Completion<()>),
    BuyChart(
        super::discovery::BuyChartRequest,
        Completion<super::discovery::BuyChartOutcome>,
    ),
    /// ADR-0070: an explorer's arena record and one finished bout.
    ArenaLoad(i64, Completion<Option<tbg_world_protocol::ArenaRecord>>),
    ArenaSettle(super::arena::BoutSettle, Completion<bool>),
    /// ADR-0067: hydrate, flush, claim and deliver for the Chronicles of the Frontier.
    ChroniclesLoad(i64, Completion<Option<super::chronicles::StoredChronicles>>),
    ChroniclesFlush(super::chronicles::FlushBatch, Completion<()>),
    ChroniclesClaim(
        super::chronicles::ClaimRequest,
        Completion<super::chronicles::ClaimOutcome>,
    ),
    ChroniclesDeliver(
        super::chronicles::DeliverRequest,
        Completion<super::chronicles::DeliverOutcome>,
    ),
    Account(super::accounts::Request, Completion<super::accounts::Reply>),
    Authenticate(CredentialDigest, Completion<AuthenticatedCharacter>),
    Issue(CredentialDigest, i64, Completion<StoredCharacter>),
    Revoke(CredentialDigest, Completion<()>),
}

impl IdentityRequest {
    fn operation(&self) -> Operation {
        match self {
            Self::Vault(..)
            | Self::Farmer(..)
            | Self::Market(..)
            | Self::Workshop(..)
            | Self::Ranch(..)
            | Self::RanchRefresh(..)
            | Self::MountGear(..)
            | Self::MountCustomization(..)
            | Self::Outfit(..)
            | Self::Belt(..)
            | Self::Wanted(..)
            | Self::LootBagsList(..)
            | Self::LootBag(..)
            | Self::WorldEventsSync { .. }
            | Self::WorldEventClaim(..)
            | Self::Caravan(..)
            | Self::ExpireContracts(..)
            | Self::Clan(..)
            | Self::Party(..)
            | Self::SocialMeta { .. }
            | Self::ChatMod(..)
            | Self::DiscoveryLoad(..)
            | Self::DiscoveryFlush(..)
            | Self::BuyChart(..)
            | Self::ArenaLoad(..)
            | Self::ArenaSettle(..)
            | Self::ChroniclesLoad(..)
            | Self::ChroniclesFlush(..)
            | Self::ChroniclesClaim(..)
            | Self::ChroniclesDeliver(..)
            | Self::Account(..)
            | Self::Authenticate(..) => Operation::Authenticate,
            Self::Issue(..) => Operation::Issue,
            Self::Revoke(..) => Operation::Revoke,
        }
    }
}

pub(super) enum CheckpointRequest {
    Write(
        PreparedCheckpoint,
        Completion<tbg_world_core::CharacterRevision>,
    ),
    Reconcile {
        world: i64,
        character: i64,
        completion: Completion<StoredCharacter>,
    },
    Transfer(
        PreparedTransfer,
        TransferDecision,
        Completion<TransferReceipt>,
    ),
    Reward(PreparedReward, Completion<RewardReceipt>),
    Ground(super::ground::Round, Completion<super::ground::Settled>),
    Experience {
        world: i64,
        character: i64,
        mount: tbg_world_core::MountLedger,
        experience: i64,
        completion: Completion<()>,
    },
    /// ECO04: wear of carried weapons, monotonic within each repair generation.
    Wear {
        character: i64,
        reports: Vec<super::armory::Wear>,
        completion: Completion<()>,
    },
    /// ECO06: the batched life write, a life request, a death and loot expiry.
    LifeWrite {
        snapshot: super::life::Snapshot,
        completion: Completion<()>,
    },
    Life(super::life::Request, Completion<super::life::Outcome>),
    Seize(
        super::life::Seizure,
        Completion<Vec<tbg_world_protocol::LootGood>>,
    ),
    ExpireLoot(Completion<usize>),
}

impl CheckpointRequest {
    fn operation(&self) -> Operation {
        match self {
            Self::Write(..)
            | Self::Experience { .. }
            | Self::Wear { .. }
            | Self::LifeWrite { .. }
            | Self::Life(..)
            | Self::Seize(..)
            | Self::ExpireLoot(..) => Operation::Checkpoint,
            Self::Reconcile { .. } => Operation::Reconcile,
            Self::Transfer(..) => Operation::Transfer,
            Self::Ground(..) | Self::Reward(..) => Operation::Reward,
        }
    }
}

pub(super) fn driver_is_live(driver_exit: &watch::Receiver<bool>) -> bool {
    !*driver_exit.borrow() && driver_exit.has_changed().is_ok()
}

pub(super) async fn runtime_client(
    config: &DatabaseConfig,
    binding: &CatalogBinding,
    driver_exit: watch::Sender<bool>,
) -> Result<Client, StorageError> {
    let client = config
        .connect(DatabasePurpose::Runtime, Some(driver_exit))
        .await?;
    schema::admit_runtime(&client, binding).await?;
    Ok(client)
}

pub(super) async fn identity_worker(
    mut client: Client,
    binding: Arc<CatalogBinding>,
    mut driver_exit: watch::Receiver<bool>,
    receiver: Arc<Mutex<mpsc::Receiver<Job<IdentityRequest>>>>,
    telemetry: Arc<Telemetry>,
) {
    loop {
        let job = tokio::select! {
            biased;
            _ = driver_exit.wait_for(|lost| *lost) => break,
            job = async { receiver.lock().await.recv().await } => job,
        };
        let Some(Job { queued_at, request }) = job else {
            break;
        };
        let attempt = Attempt {
            queued_at,
            operation: request.operation(),
            telemetry: &telemetry,
        };
        let needs_reset = match request {
            IdentityRequest::Vault(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::vault::perform(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::Farmer(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::farmers::perform(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::Market(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::market::perform(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::Ranch(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::ranch::perform(&mut client, &binding, request),
                    )
                    .await
            }
            IdentityRequest::RanchRefresh(hunting, ranch, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::ranch::refresh(&mut client, &binding, &hunting, &ranch),
                    )
                    .await
            }
            IdentityRequest::Workshop(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::workshop::perform(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::MountGear(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::mount_gear::perform(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::MountCustomization(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::customization::execute(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::Outfit(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::outfit::perform(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::Wanted(page, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::life::page(&client, page),
                    )
                    .await
            }
            IdentityRequest::LootBagsList(completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::life::bags::list_active(&mut client),
                    )
                    .await
            }
            IdentityRequest::LootBag(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::life::bags::perform(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::WorldEventsSync {
                cfg,
                online_players,
                red_enabled,
                events_enabled,
                completion,
            } => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::world_events::sync_and_schedule(
                            &mut client,
                            &cfg,
                            online_players,
                            red_enabled,
                            events_enabled,
                        ),
                    )
                    .await
            }
            IdentityRequest::WorldEventClaim(cfg, request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::world_events::complete_interaction(&mut client, &cfg, request),
                    )
                    .await
            }
            IdentityRequest::Caravan(cfg, request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::caravan::perform(&mut client, &cfg, request),
                    )
                    .await
            }
            IdentityRequest::ExpireContracts(completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::caravan::expire_contracts(&mut client),
                    )
                    .await
            }
            IdentityRequest::Clan(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::clan::perform(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::Party(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::social::perform_party(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::SocialMeta {
                who,
                active_mount,
                mount_capacity,
                completion,
            } => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::social::load_social_meta(
                            &mut client,
                            who,
                            active_mount,
                            mount_capacity,
                        ),
                    )
                    .await
            }
            IdentityRequest::ChatMod(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::social::perform_chat_moderation(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::Belt(who, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::armory::reload(&mut client, who),
                    )
                    .await
            }
            IdentityRequest::Account(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::accounts::perform(&mut client, &binding, request),
                    )
                    .await
            }
            IdentityRequest::DiscoveryLoad(who, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::Unavailable,
                        super::discovery::load(&client, who),
                    )
                    .await
            }
            IdentityRequest::DiscoveryFlush(batch, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::discovery::flush(&mut client, batch),
                    )
                    .await
            }
            IdentityRequest::BuyChart(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::discovery::buy_chart(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::ArenaLoad(who, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::Unavailable,
                        super::arena::load(&client, who),
                    )
                    .await
            }
            IdentityRequest::ArenaSettle(bout, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::arena::settle(&mut client, bout),
                    )
                    .await
            }
            IdentityRequest::ChroniclesLoad(who, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::Unavailable,
                        super::chronicles::load(&client, who),
                    )
                    .await
            }
            IdentityRequest::ChroniclesFlush(batch, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::chronicles::flush(&mut client, batch),
                    )
                    .await
            }
            IdentityRequest::ChroniclesClaim(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::chronicles::claim(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::ChroniclesDeliver(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::chronicles::deliver(&mut client, request),
                    )
                    .await
            }
            IdentityRequest::Authenticate(digest, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::Unavailable,
                        identity::authenticate(&client, &binding, digest),
                    )
                    .await
            }
            IdentityRequest::Issue(digest, lifetime, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        identity::issue(&mut client, &binding, digest, lifetime),
                    )
                    .await
            }
            IdentityRequest::Revoke(digest, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        identity::revoke(&mut client, digest),
                    )
                    .await
            }
        };
        if needs_reset && !reset_transaction(&client).await {
            break;
        }
    }
}

pub(super) async fn checkpoint_worker(
    mut client: Client,
    binding: Arc<CatalogBinding>,
    mut driver_exit: watch::Receiver<bool>,
    mut receiver: mpsc::Receiver<Job<CheckpointRequest>>,
    released: watch::Sender<bool>,
    telemetry: Arc<Telemetry>,
) {
    let drained = loop {
        let job = tokio::select! {
            biased;
            _ = driver_exit.wait_for(|lost| *lost) => break false,
            job = receiver.recv() => job,
        };
        let Some(Job { queued_at, request }) = job else {
            break true;
        };
        let attempt = Attempt {
            queued_at,
            operation: request.operation(),
            telemetry: &telemetry,
        };
        let needs_reset = match request {
            CheckpointRequest::Write(checkpoint, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        checkpoint::commit(&mut client, checkpoint),
                    )
                    .await
            }
            CheckpointRequest::Reconcile {
                world,
                character,
                completion,
            } => {
                attempt
                    .finish(
                        completion,
                        StorageError::Unavailable,
                        checkpoint::load(&client, &binding, world, character),
                    )
                    .await
            }
            CheckpointRequest::Transfer(transfer, decision, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        transfer::settle(&mut client, &binding, transfer, decision),
                    )
                    .await
            }
            CheckpointRequest::Ground(round, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::ground::perform_settled(&mut client, round),
                    )
                    .await
            }
            CheckpointRequest::Reward(reward, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        reward::settle(&mut client, &binding, reward),
                    )
                    .await
            }
            CheckpointRequest::Experience {
                world,
                character,
                mount,
                experience,
                completion,
            } => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        checkpoint::record_experience(
                            &client,
                            &binding.mount_key,
                            world,
                            character,
                            &mount,
                            experience,
                        ),
                    )
                    .await
            }
            CheckpointRequest::Wear {
                character,
                reports,
                completion,
            } => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::armory::record_wear(&client, character, &reports),
                    )
                    .await
            }
            CheckpointRequest::LifeWrite {
                snapshot,
                completion,
            } => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::life::write(&mut client, &snapshot),
                    )
                    .await
            }
            CheckpointRequest::Life(request, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::life::perform(&mut client, request),
                    )
                    .await
            }
            CheckpointRequest::Seize(seizure, completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::life::seize(&mut client, seizure),
                    )
                    .await
            }
            CheckpointRequest::ExpireLoot(completion) => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        super::life::expire(&mut client),
                    )
                    .await
            }
        };
        if needs_reset && !reset_transaction(&client).await {
            break false;
        }
    };
    let unlocked = drained
        && timeout(OPERATION_DEADLINE, schema::release_authority(&client))
            .await
            .unwrap_or(false);
    drop(client);
    released.send_replace(unlocked);
}

struct Attempt<'a> {
    queued_at: Instant,
    operation: Operation,
    telemetry: &'a Telemetry,
}

impl Attempt<'_> {
    async fn finish<T>(
        self,
        completion: Completion<T>,
        timeout_error: StorageError,
        operation: impl Future<Output = Result<T, StorageError>>,
    ) -> bool {
        let started = Instant::now();
        let deadline = self.queued_at + OPERATION_DEADLINE;
        let wait = started.saturating_duration_since(self.queued_at);
        let (result, run, timed_out) = if deadline <= started {
            (Err(StorageError::Busy), None, false)
        } else {
            let finished = timeout_at(deadline, operation).await;
            let elapsed = Instant::now().saturating_duration_since(started);
            let timed_out = finished.is_err();
            (
                finished.unwrap_or(Err(timeout_error)),
                Some(elapsed),
                timed_out,
            )
        };
        self.telemetry.completed(
            self.operation,
            wait,
            run,
            result.as_ref().err().copied(),
            timed_out,
        );
        let needs_reset = matches!(result, Err(StorageError::UnknownOutcome));
        let _ = completion.send(result);
        needs_reset
    }
}

async fn reset_transaction(client: &Client) -> bool {
    // A cancelled BEGIN can leave a transaction without a local guard.
    // ROLLBACK follows the previously dispatched SQL on this connection;
    // it clears a still-open transaction and cannot undo a completed COMMIT.
    matches!(
        timeout(OPERATION_DEADLINE, client.batch_execute("ROLLBACK")).await,
        Ok(Ok(()))
    )
}
