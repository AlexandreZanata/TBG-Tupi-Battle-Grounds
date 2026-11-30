//! Bounded asynchronous PostgreSQL storage for the Origins authority.

mod checkpoint;
mod config;
mod identity;
mod schema;

use std::fmt;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tbg_world_core::CharacterRevision;
use tbg_world_core::content::Catalog;
use tokio::sync::{Mutex, mpsc, oneshot, watch};
use tokio::time::{Instant, timeout, timeout_at};
use tokio_postgres::Client;

pub use checkpoint::Checkpoint;
pub use config::{DatabaseConfig, DatabasePurpose};
pub use identity::{AuthenticatedCharacter, CredentialDigest, StoredCharacter, credential_digest};

use checkpoint::PreparedCheckpoint;
use schema::CatalogBinding;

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
    deadline: Instant,
    request: T,
}

enum IdentityRequest {
    Authenticate(CredentialDigest, Completion<AuthenticatedCharacter>),
    Issue(CredentialDigest, i64, Completion<StoredCharacter>),
    Revoke(CredentialDigest, Completion<()>),
}

struct CheckpointRequest {
    checkpoint: PreparedCheckpoint,
    completion: Completion<CharacterRevision>,
}

#[derive(Clone)]
struct CheckpointWriter {
    requests: mpsc::Sender<Job<CheckpointRequest>>,
    closed: watch::Receiver<bool>,
    lost: watch::Receiver<bool>,
}

#[derive(Clone)]
pub struct Database {
    identity: mpsc::Sender<Job<IdentityRequest>>,
    checkpoints: Option<CheckpointWriter>,
    binding: Arc<CatalogBinding>,
    health: Arc<AtomicBool>,
}

impl Database {
    pub async fn migrate(config: &DatabaseConfig, catalog: &Catalog) -> Result<(), StorageError> {
        schema::migrate(config, catalog).await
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
        let health = Arc::new(AtomicBool::new(true));
        let (auth_one, auth_two) = tokio::try_join!(
            runtime_client(config, &binding, &health, None),
            runtime_client(config, &binding, &health, None),
        )?;

        let checkpoints = if authority {
            let (driver_exit, lost) = watch::channel(false);
            let client = runtime_client(config, &binding, &health, Some(driver_exit)).await?;
            schema::admit_authority(&client).await?;
            let (requests, receiver) = mpsc::channel(CHECKPOINT_QUEUE);
            let (released, closed) = watch::channel(false);
            tokio::spawn(checkpoint_worker(
                client,
                Arc::clone(&health),
                receiver,
                released,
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
        for client in [auth_one, auth_two] {
            tokio::spawn(identity_worker(
                client,
                Arc::clone(&binding),
                Arc::clone(&health),
                Arc::clone(&identity_receiver),
            ));
        }
        Ok(Self {
            identity,
            checkpoints,
            binding,
            health,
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
        self.health.load(Ordering::Acquire)
    }

    pub async fn authenticate(
        &self,
        token: &[u8; 32],
    ) -> Result<AuthenticatedCharacter, StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit(
            &self.identity,
            IdentityRequest::Authenticate(credential_digest(token), complete),
        )?;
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
        self.submit(
            &self.identity,
            IdentityRequest::Issue(credential_digest(token), micros, complete),
        )?;
        result.await.map_err(|_| StorageError::UnknownOutcome)?
    }

    pub async fn revoke_credential(&self, token: &[u8; 32]) -> Result<(), StorageError> {
        let (complete, result) = oneshot::channel();
        self.submit(
            &self.identity,
            IdentityRequest::Revoke(credential_digest(token), complete),
        )?;
        result.await.map_err(|_| StorageError::UnknownOutcome)?
    }

    /// Submit one sample without waiting on a worker or acquiring a database connection.
    pub fn try_checkpoint(
        &self,
        checkpoint: Checkpoint,
    ) -> Result<Received<CharacterRevision>, StorageError> {
        let writer = self.checkpoints.as_ref().ok_or(StorageError::Unavailable)?;
        let checkpoint = PreparedCheckpoint::new(checkpoint, &self.binding)?;
        let (completion, result) = oneshot::channel();
        self.submit(
            &writer.requests,
            CheckpointRequest {
                checkpoint,
                completion,
            },
        )?;
        Ok(result)
    }

    fn submit<T>(&self, sender: &mpsc::Sender<Job<T>>, request: T) -> Result<(), StorageError> {
        if !self.is_available() {
            return Err(StorageError::Unavailable);
        }
        sender
            .try_send(Job {
                deadline: Instant::now() + OPERATION_DEADLINE,
                request,
            })
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => StorageError::Busy,
                mpsc::error::TrySendError::Closed(_) => StorageError::Unavailable,
            })
    }
}

async fn runtime_client(
    config: &DatabaseConfig,
    binding: &CatalogBinding,
    health: &Arc<AtomicBool>,
    authority_lost: Option<watch::Sender<bool>>,
) -> Result<Client, StorageError> {
    let client = config
        .connect(
            DatabasePurpose::Runtime,
            Some(Arc::clone(health)),
            authority_lost,
        )
        .await?;
    schema::admit_runtime(&client, binding).await?;
    Ok(client)
}

async fn identity_worker(
    mut client: Client,
    binding: Arc<CatalogBinding>,
    health: Arc<AtomicBool>,
    receiver: Arc<Mutex<mpsc::Receiver<Job<IdentityRequest>>>>,
) {
    loop {
        let job = receiver.lock().await.recv().await;
        let Some(Job { deadline, request }) = job else {
            break;
        };
        match request {
            IdentityRequest::Authenticate(digest, completion) => {
                finish(
                    deadline,
                    &health,
                    completion,
                    StorageError::Unavailable,
                    identity::authenticate(&client, &binding, digest),
                )
                .await;
            }
            IdentityRequest::Issue(digest, lifetime, completion) => {
                finish(
                    deadline,
                    &health,
                    completion,
                    StorageError::UnknownOutcome,
                    identity::issue(&mut client, &binding, digest, lifetime),
                )
                .await;
            }
            IdentityRequest::Revoke(digest, completion) => {
                finish(
                    deadline,
                    &health,
                    completion,
                    StorageError::UnknownOutcome,
                    identity::revoke(&mut client, digest),
                )
                .await;
            }
        }
    }
}

async fn checkpoint_worker(
    mut client: Client,
    health: Arc<AtomicBool>,
    mut receiver: mpsc::Receiver<Job<CheckpointRequest>>,
    released: watch::Sender<bool>,
) {
    while let Some(Job { deadline, request }) = receiver.recv().await {
        finish(
            deadline,
            &health,
            request.completion,
            StorageError::UnknownOutcome,
            checkpoint::commit(&mut client, request.checkpoint),
        )
        .await;
    }
    let unlocked = timeout(OPERATION_DEADLINE, schema::release_authority(&client))
        .await
        .unwrap_or(false);
    drop(client);
    released.send_replace(unlocked);
}

async fn finish<T>(
    deadline: Instant,
    health: &AtomicBool,
    completion: Completion<T>,
    timeout_error: StorageError,
    operation: impl Future<Output = Result<T, StorageError>>,
) {
    let result = if !health.load(Ordering::Acquire) {
        Err(StorageError::Unavailable)
    } else if deadline <= Instant::now() {
        Err(StorageError::Busy)
    } else {
        timeout_at(deadline, operation)
            .await
            .unwrap_or(Err(timeout_error))
    };
    if matches!(
        result,
        Err(StorageError::Unavailable | StorageError::UnknownOutcome)
    ) {
        health.store(false, Ordering::Release);
    }
    let _ = completion.send(result);
}

fn commit_failure(error: tokio_postgres::Error) -> StorageError {
    if error.as_db_error().is_some() {
        StorageError::Unavailable
    } else {
        StorageError::UnknownOutcome
    }
}
