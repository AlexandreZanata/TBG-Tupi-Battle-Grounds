# TBG Origins — Domain API & Binary Wire Protocol (`BE018`, `C007`, `C008`)

## 1. Plane Separation

| Plane | Frequency | Transport | Ordering / Durability | Purpose |
| --- | --- | --- | --- | --- |
| Real-time Simulation | 10 Hz snapshots, 20 Hz ticks | Existing `tbg-world-protocol` over WebSocket | Latest-state wins; bounded drop on slow clients | Movement, AOI entities, combat telegraphs, animations |
| Reliable Domain Commands | On-demand | Versioned Postcard (`tbg_world_backend::protocol`) over WebSocket | Reliable, idempotent (`OperationId`), bounded payload | Accounts, character select, inventory, equip, storage, NPC shop, trade, marketplace, craft, quests, social, mail, territories |
| Restricted Admin API | Operator-only | Loopback HTTP (`127.0.0.1`) + `tbg-backend-admin` CLI | Authenticated + audited (`admin_audit_logs`) | Health, metrics, content publish/rollback, suspension, grant/adjust, deploy status |

## 2. Wire Framing & Bounds (`tbg_world_backend::protocol`)

- **Protocol version**: `DOMAIN_PROTOCOL_VERSION = 1` (carried explicitly in
  `DomainEnvelope` alongside `session_generation` and `operation_id`).
- **Encoding**: `postcard` (deterministic compact binary encoding, matching
  `tbg-world-protocol`).
- **Hard limits enforced before decoding**:
  - `MAX_DOMAIN_FRAME_BYTES = 16_384` (16 KiB max inbound command frame).
  - `MAX_PAGE_LIMIT = 50` (marketplace, mail, audit, and guild listings).
  - `MAX_CHAT_BYTES = 280`, `MAX_MAIL_BODY_BYTES = 1_024`,
    `MAX_OFFER_ITEMS = 12`.
  - Trailing unconsumed bytes after Postcard decode are rejected as protocol
    corruption (`TrailingBytes`).
  - Version mismatch returns an explicit structured `ProtocolError::VersionMismatch`
    without panicking.

## 3. Supported Domain Command Families

1. **Auth & Session**: `RegisterAccount`, `Login`, `RefreshSession`, `Logout`,
   `CreateCharacter`, `SelectCharacter`.
2. **Inventory, Storage & Equipment**: `InventoryMove`, `InventorySplit`,
   `InventoryMerge`, `InventoryConsume`, `InventoryDestroy`, `ClaimPendingReward`,
   `StorageDeposit`, `StorageWithdraw`, `EquipItem`, `UnequipItem`, `RepairItem`,
   `UpgradeItem`.
3. **Commerce**: `NpcShopBuy`, `NpcShopSell`, `TradeRequest`, `TradeRespond`,
   `TradeSetOffer`, `TradeLock`, `TradeConfirm`, `TradeCancel`,
   `MarketList`, `MarketSearch`, `MarketBuy`, `MarketCancel`, `CraftRecipe`.
4. **Progression, Mounts, Quests & Events**: `SwitchMount`, `QuestAccept`,
   `QuestTurnIn`, `ClaimWorldEventReward`.
5. **Social & Territories**: `SendChat`, `FriendRequest`, `FriendAccept`,
   `BlockAccount`, `PartyInvite`, `PartyRespond`, `GuildCreate`, `GuildInvite`,
   `GuildPromote`, `GuildKick`, `SendMail`, `ClaimMailAttachments`,
   `TerritoryContest`.

## 4. Compatibility Rule

Additive enum variants and optional trailing fields require bumping the domain
protocol minor version; breaking wire changes require a major version bump and
Gateway handshake rejection of unsupported clients.
