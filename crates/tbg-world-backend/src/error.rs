//! Canonical error types for the TBG Origins persistent MMORPG backend.

use std::fmt;

/// Authoritative domain, security, protocol, persistence, and operations errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendError {
    /// Caller reused an `OperationId` with a different request payload.
    IdempotencyConflict(String),
    /// Available `reward_token` balance is insufficient (reserved funds excluded).
    InsufficientFunds { available: i64, required: i64 },
    /// Required stackable item quantity is unavailable or reserved.
    InsufficientItems {
        item_id: String,
        available: u32,
        required: u32,
    },
    /// NPC merchant has insufficient remaining limited stock.
    InsufficientStock {
        shop_id: String,
        item_id: String,
        remaining: u32,
    },
    /// Character inventory lacks space for the requested addition or transfer.
    InventoryFull,
    /// Character personal storage lacks free slots.
    StorageFull,
    /// Character bounded pending reward box is full; transaction rejected cleanly.
    PendingRewardsFull,
    /// Unique item instance is already held in escrow, equipped, or reserved.
    ItemUnavailable(String),
    /// Entity, item, listing, recipe, quest, or session does not exist.
    NotFound(String),
    /// Duplicate username, guild name, or unique constraint violation.
    AlreadyExists(String),
    /// Character level is below the item, recipe, mount, or quest requirement.
    LevelTooLow { required: u32, actual: u32 },
    /// Equipment slot does not match item definition.
    InvalidEquipmentSlot(String),
    /// Caller-provided NPC shop `price_revision` is stale.
    PriceRevisionMismatch { expected: u32, actual: u32 },
    /// Characters or NPC are not in the same region or within proximity radius.
    OutOfRange(String),
    /// Direct trade with oneself or buying one's own listing is forbidden.
    SelfActionForbidden(String),
    /// Operation is illegal in the current state machine state.
    InvalidState(String),
    /// Marketplace listing, session, recovery token, or `OperationId` retention window has expired.
    Expired(String),
    /// Credentials failed authentication.
    Unauthorized(String),
    /// Replaced session attempted to execute a stale queued command.
    SessionSuperseded { expected: u64, provided: u64 },
    /// Account is suspended by moderation/administration.
    AccountSuspended(String),
    /// Account or guild member lacks required permissions.
    PermissionDenied(String),
    /// Rate limit exceeded for login, chat, search, or domain commands.
    RateLimited(String),
    /// Stale worker or route attempted a write with an outdated `owner_generation`.
    StaleOwnerGeneration { expected: u64, provided: u64 },
    /// PostgreSQL persistence layer is unavailable; economic writes fail closed.
    DatabaseUnavailable(String),
    /// Content bundle validation or live-content transition failed.
    ContentValidation(String),
    /// Wire protocol version, frame limit, or Postcard decoding failed.
    Protocol(String),
    /// Caller supplied malformed or out-of-bounds input.
    InvalidInput(String),
    /// Economy reconciliation detected an invariant violation.
    EconomyInvariantViolation(String),
    /// Rolling deployment headroom or compatibility gate rejected transition.
    DeploymentRejected(String),
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for BackendError {}

/// Convenience result alias for backend operations.
pub type BackendResult<T> = Result<T, BackendError>;
