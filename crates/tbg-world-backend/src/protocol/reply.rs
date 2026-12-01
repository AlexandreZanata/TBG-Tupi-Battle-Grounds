//! Versioned `DomainReply` wire type and zero-leakage error sanitization (`BE018`, `BE24` §2.4).

use serde::{Deserialize, Serialize};

use crate::error::BackendError;
use crate::ids::OperationId;

use super::DOMAIN_PROTOCOL_VERSION;

/// Versioned server reply to a `DomainEnvelope`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainReply {
    pub protocol_version: u16,
    pub operation_id: OperationId,
    pub ok: bool,
    pub code: String,
    pub payload_json: String,
}

impl DomainReply {
    /// Constructs a successful v2 reply serializing `payload` as JSON.
    pub fn ok<T: Serialize>(operation_id: OperationId, payload: &T) -> Self {
        let payload_json = serde_json::to_string(payload).unwrap_or_else(|_| "{}".to_string());
        Self {
            protocol_version: DOMAIN_PROTOCOL_VERSION,
            operation_id,
            ok: true,
            code: "OK".to_string(),
            payload_json,
        }
    }

    /// Maps an internal [`BackendError`] to a sanitized client-facing reply (`BE24` §2.4).
    ///
    /// Never leaks SQL errors, DSNs, `suspension_reason`, username existence, or worker slot IDs.
    pub fn from_error(operation_id: OperationId, err: &BackendError) -> Self {
        let (code, message) = sanitize_error(err);
        let payload_json = serde_json::json!({ "error": message }).to_string();
        Self {
            protocol_version: DOMAIN_PROTOCOL_VERSION,
            operation_id,
            ok: false,
            code: code.to_string(),
            payload_json,
        }
    }
}

fn sanitize_error(err: &BackendError) -> (&'static str, &'static str) {
    match err {
        BackendError::Unauthorized(_) => ("UNAUTHORIZED", "unauthorized"),
        BackendError::AccountSuspended(_) => ("ACCOUNT_SUSPENDED", "account suspended"),
        BackendError::SessionSuperseded { .. } => ("SESSION_SUPERSEDED", "session superseded"),
        BackendError::IdempotencyConflict(_) => (
            "IDEMPOTENCY_CONFLICT",
            "operation_id already used with different payload",
        ),
        BackendError::Expired(_) => ("EXPIRED", "operation or resource expired"),
        BackendError::DatabaseUnavailable(_) => {
            ("SERVICE_UNAVAILABLE", "service temporarily unavailable")
        }
        BackendError::StaleOwnerGeneration { .. } => ("RETRY_HANDOFF", "retry against new owner"),
        BackendError::InsufficientFunds { .. } => ("INSUFFICIENT_FUNDS", "insufficient funds"),
        BackendError::InsufficientItems { .. } => ("INSUFFICIENT_ITEMS", "insufficient items"),
        BackendError::InsufficientStock { .. } => ("INSUFFICIENT_STOCK", "insufficient shop stock"),
        BackendError::InventoryFull => ("INVENTORY_FULL", "inventory full"),
        BackendError::StorageFull => ("STORAGE_FULL", "storage full"),
        BackendError::PendingRewardsFull => ("PENDING_REWARDS_FULL", "pending rewards full"),
        BackendError::ItemUnavailable(_) => ("ITEM_UNAVAILABLE", "item unavailable"),
        BackendError::LevelTooLow { .. } => ("LEVEL_TOO_LOW", "level too low"),
        BackendError::PriceRevisionMismatch { .. } => {
            ("PRICE_REVISION_MISMATCH", "shop price revision changed")
        }
        BackendError::OutOfRange(_) => ("OUT_OF_RANGE", "target out of range"),
        BackendError::SelfActionForbidden(_) => ("SELF_ACTION_FORBIDDEN", "self action forbidden"),
        BackendError::InvalidState(_) => ("INVALID_STATE", "invalid state"),
        BackendError::InvalidEquipmentSlot(_) => ("INVALID_EQUIPMENT_SLOT", "invalid equip slot"),
        BackendError::RateLimited(_) => ("RATE_LIMITED", "rate limited"),
        BackendError::PermissionDenied(_) => ("PERMISSION_DENIED", "permission denied"),
        BackendError::NotFound(_) => ("NOT_FOUND", "not found"),
        BackendError::AlreadyExists(_) => ("ALREADY_EXISTS", "already exists"),
        BackendError::InvalidInput(_) => ("INVALID_INPUT", "invalid input"),
        BackendError::Protocol(_) => ("PROTOCOL_ERROR", "protocol error"),
        BackendError::ContentValidation(_) => ("CONTENT_INVALID", "content validation failed"),
        BackendError::EconomyInvariantViolation(_) => ("INTERNAL_ERROR", "internal error"),
        BackendError::DeploymentRejected(_) => ("DEPLOYMENT_REJECTED", "deployment rejected"),
    }
}
