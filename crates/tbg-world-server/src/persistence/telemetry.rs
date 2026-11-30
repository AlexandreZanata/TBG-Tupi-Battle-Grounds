//! Fixed operation families for the private PostgreSQL telemetry surface.

use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering::Relaxed},
};
use std::time::Duration;

use crate::metrics::Latency;

use super::StorageError;

#[derive(Clone, Copy)]
pub(super) enum Operation {
    Authenticate,
    Issue,
    Revoke,
    Checkpoint,
    Reconcile,
    Transfer,
    Reward,
}

const OPERATION_NAMES: [&str; 7] = [
    "authenticate",
    "issue",
    "revoke",
    "checkpoint",
    "reconcile",
    "transfer",
    "reward",
];

#[derive(Clone, Copy)]
enum Outcome {
    Success,
    Busy,
    RejectedCredential,
    RejectedOperation,
    Conflict,
    Unavailable,
    Unknown,
    Invalid,
}

const OUTCOME_NAMES: [&str; 8] = [
    "success",
    "busy",
    "rejected_credential",
    "rejected_operation",
    "conflict",
    "unavailable",
    "unknown",
    "invalid",
];

impl Outcome {
    fn from_error(error: Option<StorageError>) -> Self {
        match error {
            None => Self::Success,
            Some(StorageError::Busy) => Self::Busy,
            Some(StorageError::RejectedCredential) => Self::RejectedCredential,
            Some(StorageError::RejectedOperation) => Self::RejectedOperation,
            Some(StorageError::Conflict) => Self::Conflict,
            Some(StorageError::Unavailable) => Self::Unavailable,
            Some(StorageError::UnknownOutcome) => Self::Unknown,
            Some(
                StorageError::UnsafeConfiguration
                | StorageError::Incompatible
                | StorageError::InvalidCredentialLifetime
                | StorageError::InvalidPlacement,
            ) => Self::Invalid,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct OperationMetrics {
    pub(crate) wait: Latency,
    pub(crate) run: Latency,
    pub(crate) expired: u64,
    pub(crate) timeouts: u64,
    outcomes: [u64; OUTCOME_NAMES.len()],
}

impl OperationMetrics {
    pub(crate) fn outcomes(self) -> impl Iterator<Item = (&'static str, u64)> {
        OUTCOME_NAMES.into_iter().zip(self.outcomes)
    }
}

pub(crate) struct DatabaseMetrics {
    pub(crate) identity_queue_used: usize,
    pub(crate) writer_queue_used: usize,
    pub(crate) busy: u64,
    pub(crate) unavailable: u64,
    operations: [OperationMetrics; OPERATION_NAMES.len()],
}

impl DatabaseMetrics {
    pub(crate) fn operations(self) -> impl Iterator<Item = (&'static str, OperationMetrics)> {
        OPERATION_NAMES.into_iter().zip(self.operations)
    }
}

#[derive(Default)]
pub(super) struct Telemetry {
    submit_busy: AtomicU64,
    submit_unavailable: AtomicU64,
    operations: Mutex<[OperationMetrics; OPERATION_NAMES.len()]>,
}

impl Telemetry {
    // Queue rejection reporting is also called by the world owner. It never
    // takes the mutex used for a telemetry snapshot or a worker completion.
    pub(super) fn submission<T>(&self, result: Result<T, StorageError>) -> Result<T, StorageError> {
        match &result {
            Err(StorageError::Busy) => self.submit_busy.fetch_add(1, Relaxed),
            Err(StorageError::Unavailable) => self.submit_unavailable.fetch_add(1, Relaxed),
            _ => 0,
        };
        result
    }

    pub(super) fn completed(
        &self,
        operation: Operation,
        wait: Duration,
        run: Option<Duration>,
        error: Option<StorageError>,
        timed_out: bool,
    ) {
        let Ok(mut operations) = self.operations.lock() else {
            return;
        };
        let sample = &mut operations[operation as usize];
        sample.wait.record(wait);
        if let Some(run) = run {
            sample.run.record(run);
        } else {
            sample.expired = sample.expired.saturating_add(1);
        }
        sample.timeouts = sample.timeouts.saturating_add(u64::from(timed_out));
        let count = &mut sample.outcomes[Outcome::from_error(error) as usize];
        *count = count.saturating_add(1);
    }

    pub(super) fn snapshot(&self, identity: usize, writer: usize) -> DatabaseMetrics {
        let operations = self
            .operations
            .lock()
            .map(|stats| *stats)
            .unwrap_or_default();
        DatabaseMetrics {
            identity_queue_used: identity,
            writer_queue_used: writer,
            busy: self.submit_busy.load(Relaxed),
            unavailable: self.submit_unavailable.load(Relaxed),
            operations,
        }
    }
}
