//! Versioned compact Postcard domain wire protocol v2 with strict frame, version, and trailing-byte bounds (`BE018`, `BE25` F2).

mod reply;

use serde::{Deserialize, Serialize};

use crate::content::EquipSlot;
use crate::error::{BackendError, BackendResult};
use crate::ids::{
    CharacterId, GuildId, ItemInstanceId, ListingId, MailId, OperationId, PartyId,
    SessionGeneration, TradeId, Uuid128,
};
use crate::marketplace::MarketSearchQuery;
use crate::social::{ChatChannel, GuildRole};

pub use reply::DomainReply;

/// Domain protocol version 2 (adds `TradeAddStack`, storage instances, pending reward claim,
/// password recovery, preview character claim, and party/guild actions; v1 is explicitly refused).
pub const DOMAIN_PROTOCOL_VERSION: u16 = 2;
pub const MAX_DOMAIN_FRAME_BYTES: usize = 16_384;

/// A password or token in a command: serialized as a plain string, never
/// printed by `Debug` (`BE024`).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<redacted>")
    }
}

impl Secret {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

/// Versioned envelope carrying every reliable domain command over WebSocket or UDS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainEnvelope {
    pub protocol_version: u16,
    pub session_generation: SessionGeneration,
    pub operation_id: OperationId,
    pub command: DomainCommand,
}

/// Complete set of reliable domain commands separated from 10 Hz simulation snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DomainCommand {
    RegisterAccount {
        username: String,
        email: Option<String>,
        password: Secret,
    },
    Login {
        username: String,
        password: Secret,
    },
    RefreshSession {
        refresh_token: Secret,
    },
    Logout,
    StartPasswordRecovery {
        username: String,
    },
    CompletePasswordRecovery {
        recovery_token: Secret,
        new_password: Secret,
    },
    ClaimPreviewCharacter {
        dev_credential: Secret,
    },
    CreateCharacter {
        display_name: String,
    },
    SelectCharacter {
        character_id: CharacterId,
    },
    InventoryMove {
        from_slot: usize,
        to_slot: usize,
    },
    InventorySplit {
        from_slot: usize,
        to_slot: usize,
        amount: u32,
    },
    InventoryMerge {
        from_slot: usize,
        to_slot: usize,
    },
    InventoryDestroy {
        slot: usize,
    },
    StorageDepositStack {
        item_id: String,
        qty: u32,
    },
    StorageWithdrawStack {
        item_id: String,
        qty: u32,
    },
    StorageDepositInstance {
        instance_id: ItemInstanceId,
    },
    StorageWithdrawInstance {
        instance_id: ItemInstanceId,
    },
    ClaimPendingReward {
        reward_id: Uuid128,
    },
    EquipItem {
        instance_id: ItemInstanceId,
        slot: EquipSlot,
    },
    UnequipItem {
        slot: EquipSlot,
    },
    RepairItem {
        instance_id: ItemInstanceId,
    },
    NpcShopBuy {
        shop_id: String,
        item_id: String,
        qty: u32,
        price_revision: u32,
    },
    NpcShopSell {
        shop_id: String,
        item_id: String,
        qty: u32,
        price_revision: u32,
    },
    TradeRequest {
        target_character_id: CharacterId,
    },
    TradeAccept {
        trade_id: TradeId,
    },
    TradeSetTokens {
        trade_id: TradeId,
        tokens: i64,
    },
    TradeAddInstance {
        trade_id: TradeId,
        instance_id: ItemInstanceId,
    },
    TradeAddStack {
        trade_id: TradeId,
        item_id: String,
        qty: u32,
    },
    TradeLock {
        trade_id: TradeId,
    },
    TradeConfirm {
        trade_id: TradeId,
        expected_revision: u64,
    },
    TradeCancel {
        trade_id: TradeId,
    },
    MarketListStack {
        item_id: String,
        qty: u32,
        total_price: i64,
        ttl_ms: u64,
    },
    MarketListInstance {
        instance_id: ItemInstanceId,
        total_price: i64,
        ttl_ms: u64,
    },
    MarketSearch(MarketSearchQuery),
    MarketBuy {
        listing_id: ListingId,
    },
    MarketCancel {
        listing_id: ListingId,
    },
    /// The server derives nearby crafting stations from the character's
    /// authoritative region and position; clients never assert a station id.
    CraftRecipe {
        recipe_id: String,
        upgrade_instance_id: Option<ItemInstanceId>,
    },
    /// The server decides whether the target makes this PvP; the client
    /// only names who it aims at (`AGENTS.md` authority rule).
    UseAbility {
        ability_id: String,
        target_character_id: Option<CharacterId>,
    },
    SwitchMount {
        mount_id: String,
    },
    QuestAccept {
        quest_id: String,
    },
    QuestClaim {
        quest_id: String,
    },
    ClaimWorldEvent {
        event_id: String,
        occurrence_id: u64,
    },
    SendChat {
        channel: ChatChannel,
        text: String,
    },
    PartyCreate,
    PartyInvite {
        party_id: PartyId,
        invitee_id: CharacterId,
    },
    PartyAcceptInvite {
        party_id: PartyId,
    },
    GuildCreate {
        name: String,
    },
    GuildAddMember {
        guild_id: GuildId,
        target_id: CharacterId,
    },
    GuildSetRole {
        guild_id: GuildId,
        target_id: CharacterId,
        role: GuildRole,
    },
    GuildKickMember {
        guild_id: GuildId,
        target_id: CharacterId,
    },
    SendMail {
        recipient_id: CharacterId,
        subject: String,
        body: String,
        attached_tokens: i64,
        attached_instance_id: Option<ItemInstanceId>,
    },
    ClaimMail {
        mail_id: MailId,
    },
    /// Capture points are computed by the server from the contribution,
    /// never taken from the client.
    TerritoryContest {
        territory_id: String,
    },
}

/// Encodes a `DomainEnvelope` with bounded size check.
pub fn encode_envelope(envelope: &DomainEnvelope) -> BackendResult<Vec<u8>> {
    let bytes = postcard::to_allocvec(envelope)
        .map_err(|e| BackendError::Protocol(format!("postcard encode envelope: {e}")))?;
    if bytes.len() > MAX_DOMAIN_FRAME_BYTES {
        return Err(BackendError::Protocol(format!(
            "encoded envelope {} bytes exceeds limit {MAX_DOMAIN_FRAME_BYTES}",
            bytes.len()
        )));
    }
    Ok(bytes)
}

/// Decodes a `DomainEnvelope`, rejecting oversized payloads, wrong versions (including v1),
/// and trailing garbage bytes.
pub fn decode_envelope(bytes: &[u8]) -> BackendResult<DomainEnvelope> {
    if bytes.is_empty() || bytes.len() > MAX_DOMAIN_FRAME_BYTES {
        return Err(BackendError::Protocol(format!(
            "frame size {} out of bounds (1..={MAX_DOMAIN_FRAME_BYTES})",
            bytes.len()
        )));
    }
    // Check the leading version varint first so v1 frames with older enum layouts
    // always produce an explicit version mismatch error rather than a decode failure.
    let (wire_version, _): (u16, &[u8]) = postcard::take_from_bytes(bytes)
        .map_err(|e| BackendError::Protocol(format!("postcard decode version: {e}")))?;
    if wire_version != DOMAIN_PROTOCOL_VERSION {
        return Err(BackendError::Protocol(format!(
            "unsupported domain protocol version {wire_version} (expected {DOMAIN_PROTOCOL_VERSION})"
        )));
    }
    let (env, rest): (DomainEnvelope, &[u8]) = postcard::take_from_bytes(bytes)
        .map_err(|e| BackendError::Protocol(format!("postcard decode envelope: {e}")))?;
    if !rest.is_empty() {
        return Err(BackendError::Protocol(format!(
            "unexpected {} trailing bytes in domain frame",
            rest.len()
        )));
    }
    Ok(env)
}

/// Encodes a `DomainReply` with bounded size enforcement.
pub fn encode_reply(reply: &DomainReply) -> BackendResult<Vec<u8>> {
    let bytes = postcard::to_allocvec(reply)
        .map_err(|e| BackendError::Protocol(format!("postcard encode reply: {e}")))?;
    if bytes.len() > MAX_DOMAIN_FRAME_BYTES {
        return Err(BackendError::Protocol(
            "reply exceeds max frame size".into(),
        ));
    }
    Ok(bytes)
}

/// Decodes a `DomainReply`, rejecting trailing bytes and version mismatches.
pub fn decode_reply(bytes: &[u8]) -> BackendResult<DomainReply> {
    if bytes.is_empty() || bytes.len() > MAX_DOMAIN_FRAME_BYTES {
        return Err(BackendError::Protocol(
            "reply frame size out of bounds".into(),
        ));
    }
    let (wire_version, _): (u16, &[u8]) = postcard::take_from_bytes(bytes)
        .map_err(|e| BackendError::Protocol(format!("postcard decode reply version: {e}")))?;
    if wire_version != DOMAIN_PROTOCOL_VERSION {
        return Err(BackendError::Protocol(format!(
            "reply protocol version mismatch: got {wire_version} (expected {DOMAIN_PROTOCOL_VERSION})"
        )));
    }
    let (reply, rest): (DomainReply, &[u8]) = postcard::take_from_bytes(bytes)
        .map_err(|e| BackendError::Protocol(format!("postcard decode reply: {e}")))?;
    if !rest.is_empty() {
        return Err(BackendError::Protocol(
            "trailing bytes in reply frame".into(),
        ));
    }
    Ok(reply)
}
