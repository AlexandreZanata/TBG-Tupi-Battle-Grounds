//! Bounded asynchronous PostgreSQL storage for the Origins authority.

mod checkpoint;
mod config;
mod identity;
mod reward;
mod schema;
mod telemetry;
mod transfer;

use std::fmt;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use tbg_world_core::{
    CharacterId, CharacterRevision, WorldId,
    content::{Catalog, CatalogDigest},
};
use tokio::sync::{Mutex, mpsc, oneshot, watch};
use tokio::time::{Instant, timeout, timeout_at};
use tokio_postgres::{Client, error::SqlState};

pub use checkpoint::Checkpoint;
pub use config::{DatabaseConfig, DatabasePurpose};
pub use identity::{AuthenticatedCharacter, CredentialDigest, StoredCharacter, credential_digest};
pub use reward::{RewardReceipt, RewardRequest, Wallet};
pub use transfer::{TransferDecision, TransferReceipt, TransferRequest};

use checkpoint::PreparedCheckpoint;
use reward::PreparedReward;
use schema::CatalogBinding;
use telemetry::{DatabaseMetrics, Operation, Telemetry};
use transfer::PreparedTransfer;

const IDENTITY_QUEUE: usize = 16;
const CHECKPOINT_QUEUE: usize = 48;
const OPERATION_DEADLINE: Duration = Duration::from_secs(3);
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
type Completion<T> = oneshot::Sender<Result<T, StorageError>>;
type Received<T> = oneshot::Receiver<Result<T, StorageError>>;

struct Job<T> {
    queued_at: Instant,
    request: T,
}

impl<T> Job<T> {
    fn new(request: T) -> Self {
        Self {
            queued_at: Instant::now(),
            request,
        }
    }
}

enum IdentityRequest {
    Authenticate(CredentialDigest, Completion<AuthenticatedCharacter>),
    Issue(CredentialDigest, i64, Completion<StoredCharacter>),
    Revoke(CredentialDigest, Completion<()>),
}

impl IdentityRequest {
    fn operation(&self) -> Operation {
        match self {
            Self::Authenticate(..) => Operation::Authenticate,
            Self::Issue(..) => Operation::Issue,
            Self::Revoke(..) => Operation::Revoke,
        }
    }
}

enum CheckpointRequest {
    Write(PreparedCheckpoint, Completion<CharacterRevision>),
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
    Experience {
        world: i64,
        character: i64,
        experience: i64,
        completion: Completion<()>,
    },
}

impl CheckpointRequest {
    fn operation(&self) -> Operation {
        match self {
            Self::Write(..) | Self::Experience { .. } => Operation::Checkpoint,
            Self::Reconcile { .. } => Operation::Reconcile,
            Self::Transfer(..) => Operation::Transfer,
            Self::Reward(..) => Operation::Reward,
        }
    }
}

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
    identity_drivers: [watch::Receiver<bool>; 2],
    checkpoints: Option<CheckpointWriter>,
    binding: Arc<CatalogBinding>,
    telemetry: Arc<Telemetry>,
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
        let (exit_one, lost_one) = watch::channel(false);
        let (exit_two, lost_two) = watch::channel(false);
        let (auth_one, auth_two) = tokio::try_join!(
            runtime_client(config, &binding, exit_one),
            runtime_client(config, &binding, exit_two),
        )?;

        let checkpoints = if authority {
            let (driver_exit, lost) = watch::channel(false);
            let client = runtime_client(config, &binding, driver_exit).await?;
            schema::admit_authority(&client).await?;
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
        let identity_drivers = [lost_one, lost_two];
        for (client, lost) in [auth_one, auth_two].into_iter().zip(&identity_drivers) {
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
        })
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
        let (complete, result) = oneshot::channel();
        self.submit_identity(IdentityRequest::Authenticate(
            credential_digest(token),
            complete,
        ))?;
        result.await.map_err(|_| StorageError::Unavailable)?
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
        let checkpoint = PreparedCheckpoint::new(checkpoint, &self.binding)?;
        let (completion, result) = oneshot::channel();
        self.submit_checkpoint(CheckpointRequest::Write(checkpoint, completion))?;
        Ok(result)
    }

    /// Submit a monotonic experience write on the location writer (ADR-0024).
    pub fn try_record_experience(
        &self,
        world: WorldId,
        character: CharacterId,
        experience: u32,
    ) -> Result<Received<()>, StorageError> {
        let (completion, result) = oneshot::channel();
        self.submit_checkpoint(CheckpointRequest::Experience {
            world: checkpoint::bigint(world.get())?,
            character: checkpoint::bigint(character.get())?,
            experience: i64::from(experience),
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

fn driver_is_live(driver_exit: &watch::Receiver<bool>) -> bool {
    !*driver_exit.borrow() && driver_exit.has_changed().is_ok()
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

async fn runtime_client(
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

async fn identity_worker(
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

async fn checkpoint_worker(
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
                experience,
                completion,
            } => {
                attempt
                    .finish(
                        completion,
                        StorageError::UnknownOutcome,
                        checkpoint::record_experience(&client, world, character, experience),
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

fn statement_failure(error: tokio_postgres::Error) -> StorageError {
    match error.as_db_error().map(|failure| failure.code()) {
        Some(code)
            if *code == SqlState::INSUFFICIENT_PRIVILEGE || code.code().starts_with("23") =>
        {
            StorageError::RejectedOperation
        }
        _ => StorageError::Unavailable,
    }
}

fn commit_failure(error: tokio_postgres::Error) -> StorageError {
    if error
        .as_db_error()
        .is_none_or(|failure| *failure.code() == SqlState::T_R_STATEMENT_COMPLETION_UNKNOWN)
    {
        StorageError::UnknownOutcome
    } else {
        statement_failure(error)
    }
}

fn uuid_text(id: u128) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        id >> 96,
        id >> 80 & 0xffff,
        id >> 64 & 0xffff,
        id >> 48 & 0xffff,
        id & 0xffff_ffff_ffff,
    )
}
