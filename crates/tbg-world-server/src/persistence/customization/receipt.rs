//! Reuse the backend's UUIDv7 receipts and bounded replay window for cosmetic mutations.

use std::time::{SystemTime, UNIX_EPOCH};

use tbg_world_backend::{
    error::BackendError,
    ids::Uuid128,
    pg_store::receipts::{DurableReceiptCheck, check_durable_receipt, record_durable_receipt},
    transactions::{IDEMPOTENCY_RETENTION_MS, fingerprint_payload},
};
use tokio_postgres::Transaction;

use super::{Change, Status, StorageError};

const KIND: &str = "mount_customization";
const FUTURE_SKEW_MS: u64 = 300_000;

pub(super) struct Receipt {
    pub operation: Uuid128,
    actor: String,
    fingerprint: [u8; 32],
    observed: u64,
}

impl Receipt {
    pub fn new(
        actor: i64,
        mount_instance_id: i64,
        operation: u128,
        revision: u64,
        change: &Change,
    ) -> Option<Self> {
        let operation = Uuid128::from_u128(operation);
        let observed = u64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .ok()?
                .as_millis(),
        )
        .ok()?;
        let stamped = operation.v7_timestamp_ms()?;
        if stamped > observed.saturating_add(FUTURE_SKEW_MS)
            || observed.saturating_sub(stamped) >= IDEMPOTENCY_RETENTION_MS
        {
            return None;
        }
        let fingerprint =
            fingerprint_payload(KIND, &(1i64, actor, mount_instance_id, revision, change)).ok()?;
        Some(Self {
            operation,
            actor: format!("mount:1:{actor}"),
            fingerprint,
            observed,
        })
    }

    pub async fn check(&self, tx: &Transaction<'_>) -> Result<Option<Status>, StorageError> {
        match check_durable_receipt(
            tx,
            &self.actor,
            self.operation,
            self.fingerprint,
            self.observed,
        )
        .await
        {
            Ok(DurableReceiptCheck::Fresh) => Ok(None),
            Ok(DurableReceiptCheck::Replay(json)) => serde_json::from_str(&json)
                .map(Some)
                .map_err(|_| StorageError::Incompatible),
            Err(BackendError::IdempotencyConflict(_)) => Ok(Some(Status::Conflict)),
            Err(BackendError::Expired(_)) => Ok(Some(Status::Invalid)),
            Err(_) => Err(StorageError::Unavailable),
        }
    }

    pub async fn write(&self, tx: &Transaction<'_>, result: Status) -> Result<(), StorageError> {
        record_durable_receipt(
            tx,
            self.operation,
            &self.actor,
            KIND,
            self.fingerprint,
            &result,
        )
        .await
        .map_err(|error| match error {
            BackendError::IdempotencyConflict(_) => StorageError::Conflict,
            _ => StorageError::Unavailable,
        })?;
        Ok(())
    }
}
