# TBG Origins — Domain Protocol & Admin API (`C007`, `C008`, `BE014`, `BE017`)

## 0. Status Today

Nothing in this page is reachable over a network yet:

- No binary decodes a `DomainEnvelope` or dispatches a `DomainCommand`; the
  live `tbg-world-server` speaks only `tbg-world-protocol` (wire 1.5).
- No binary mounts `build_admin_router`, so the `/health/*`, `/metrics` and
  `/admin/*` routes of `tbg-world-backend` are not served. The live operations
  endpoint is the server's own `127.0.0.1:8788` (`GET /health`, `GET /metrics`,
  see [DEPLOYMENT](DEPLOYMENT.md)).
- No binary calls the `gateway` module; `tbg-world-server` has no gateway or
  worker role.

The codec, envelope and router exist as library code in
`crates/tbg-world-backend` and are exercised only by its tests.

## 1. Plane Separation (Target Design)

| Plane | Transport | Ordering / Durability | Purpose | Today |
| --- | --- | --- | --- | --- |
| Real-time simulation | `tbg-world-protocol` over WebSocket | Latest state wins | Movement, AOI, combat telegraphs | Live (preview server) |
| Reliable domain commands | Postcard `DomainEnvelope` (`tbg_world_backend::protocol`) | Idempotent by `OperationId` | Accounts, inventory, commerce, social | Codec only, unwired |
| Restricted admin API | Loopback HTTP (`tbg_world_backend::admin`) | Audited, with receipts | Health, metrics, audit, suspension, grants | Router only, unmounted |

## 2. Domain Framing (`src/protocol.rs`)

- `DOMAIN_PROTOCOL_VERSION: u16 = 1`, carried in every `DomainEnvelope`
  (`protocol_version`, `session_generation`, `operation_id`, `command`) and
  `DomainReply` (`protocol_version`, `operation_id`, `ok`, `code`,
  `payload_json`).
- Encoding: `postcard` (`to_allocvec` / `take_from_bytes`).
- `MAX_DOMAIN_FRAME_BYTES = 16_384`. `decode_envelope` and `decode_reply`
  reject an empty frame or one longer than this before decoding, reject
  trailing bytes after the value, and reject any `protocol_version` other
  than exactly `1`. `encode_envelope` and `encode_reply` refuse an encoded
  value longer than the limit.
- Every failure is `BackendError::Protocol(String)`; there is no separate
  protocol error type and no version-negotiation message.
- `Secret(String)` carries passwords and refresh tokens. It serializes as a
  plain string and prints `<redacted>` in `Debug`.

## 3. `DomainCommand` Variants

| Family | Variants (fields) |
| --- | --- |
| Account & session | `RegisterAccount { username, email: Option<String>, password: Secret }`, `Login { username, password: Secret }`, `RefreshSession { refresh_token: Secret }`, `Logout`, `CreateCharacter { display_name }`, `SelectCharacter { character_id }` |
| Inventory, storage, equipment | `InventoryMove { from_slot, to_slot }`, `InventorySplit { from_slot, to_slot, amount }`, `InventoryMerge { from_slot, to_slot }`, `InventoryDestroy { slot }`, `StorageDepositStack { item_id, qty }`, `StorageWithdrawStack { item_id, qty }`, `EquipItem { instance_id, slot }`, `UnequipItem { slot }`, `RepairItem { instance_id }` |
| NPC shop | `NpcShopBuy { shop_id, item_id, qty, price_revision }`, `NpcShopSell { shop_id, item_id, qty, price_revision }` |
| Direct trade | `TradeRequest { target_character_id }`, `TradeAccept { trade_id }`, `TradeSetTokens { trade_id, tokens }`, `TradeAddInstance { trade_id, instance_id }`, `TradeLock { trade_id }`, `TradeConfirm { trade_id, expected_revision }`, `TradeCancel { trade_id }` |
| Marketplace | `MarketListStack { item_id, qty, total_price, ttl_ms }`, `MarketListInstance { instance_id, total_price, ttl_ms }`, `MarketSearch(MarketSearchQuery)`, `MarketBuy { listing_id }`, `MarketCancel { listing_id }` |
| Crafting & combat | `CraftRecipe { recipe_id, upgrade_instance_id: Option<ItemInstanceId> }`, `UseAbility { ability_id, target_character_id: Option<CharacterId> }` |
| Progression, quests, events | `SwitchMount { mount_id }`, `QuestAccept { quest_id }`, `QuestClaim { quest_id }`, `ClaimWorldEvent { event_id, occurrence_id }` |
| Social & territories | `SendChat { channel, text }`, `PartyCreate`, `PartyInvite { party_id, invitee_id }`, `GuildCreate { name }`, `GuildSetRole { guild_id, target_id, role }`, `SendMail { recipient_id, subject, body, attached_tokens, attached_instance_id: Option<ItemInstanceId> }`, `ClaimMail { mail_id }`, `TerritoryContest { territory_id }` |

Authority notes:

- `CraftRecipe` carries no `station_id`: the server derives nearby stations
  from `CraftingStationDef` entries in the character's authoritative region and
  position (`BackendEngine::nearby_crafting_stations`).
- `UseAbility` names only a target. `BackendEngine::activate_ability` treats a
  different existing character as a PvP target and allows it only where PvP is
  active in the attacker's region at that moment (content baseline, or an open
  contest window with window PvP).
- `TerritoryContest` carries no capture points. `TerritoryStore::contribute_capture`
  takes points from its server-side caller; no caller computes them yet.
- There are no wire variants for trade stack offers, pending-reward claims,
  friends, blocks, guild invites or kicks, party responses, or password
  recovery, although the engine or its stores implement some of them.

`MarketSearchQuery` fields: `item_id`, `category`, `min_price`, `max_price`,
`sort` (`PriceAsc`, `PriceDesc`, `NewestFirst`), `offset`, `limit`.
`limit = 0` means 20; a limit above `MAX_MARKET_PAGE_LIMIT = 50` is refused.

## 4. Bounds Enforced by the Engine, Not the Codec

The codec checks only the frame size. Field limits are checked by the methods
that would handle each command:

| Limit | Value | Where |
| --- | --- | --- |
| Chat text | 1..=280 bytes after trim (`MAX_CHAT_BYTES`); 5 messages per 10 s per account | `social.rs` |
| Mail subject / body | `MAX_MAIL_SUBJECT_BYTES = 80`, `MAX_MAIL_BODY_BYTES = 1_024` | `social.rs`, `engine.rs` |
| Mail lifetime / inbox | `MAX_MAIL_TTL_MS` = 30 days; `MAX_INBOX_MAILS = 100` unsettled per recipient | `social.rs` |
| Listing lifetime / count | `MAX_LISTING_TTL_MS` = 7 days; `MAX_OPEN_LISTINGS_PER_SELLER = 50` | `maintenance.rs` |
| Open trades | `MAX_OPEN_TRADES_PER_CHARACTER = 3` | `maintenance.rs` |
| Username / password / email | 3..=32 of `[A-Za-z0-9_.-]` / 8..=128 bytes / at most 254 bytes | `accounts.rs` |
| Display name | 3..=24 bytes after trim | `engine.rs` |
| Admin reason | 3..=500 bytes after trim | `engine.rs` |

## 5. Gateway Framing (`src/gateway.rs`, library only)

- `GatewayRouter::route_client_frame` rejects a `protocol_version` other than
  `DOMAIN_PROTOCOL_VERSION` and a payload over `MAX_DOMAIN_FRAME_BYTES`,
  applies a per-IP fixed window (120 frames per 1,000 ms; at most 16,384
  tracked addresses, new addresses refused past that), and routes by
  `(region, slot, owner_generation)`.
- During a handoff a region buffers at most 256 frames, 8 per account, for at
  most 1,000 ms; a stalled episode drops its frames and refuses new ones until
  the route is updated. Ending buffering returns the held frames in arrival
  order, relabeled with the new slot and generation.
- `encode_uds_frame` / `decode_uds_frame`: 4-byte big-endian length prefix,
  body at most `MAX_DOMAIN_FRAME_BYTES + 256` bytes, trailing bytes rejected.
- The gateway module performs no authentication, TLS or socket I/O: the caller
  passes `account_id` and `session_generation`. There is no per-session rate
  limit.

## 6. Admin HTTP Router (`src/admin.rs`, unmounted)

| Route | Auth | Behavior |
| --- | --- | --- |
| `GET /health/live` | none | `200 {"live":true}` |
| `GET /health/ready` | none | `200` or `503` with readiness JSON; ready means the engine's `db_available` flag is set and the active content revision is at least 1 |
| `GET /metrics` | none | Prometheus text, `tbg_backend_*` |
| `GET /admin/audit` | operator token | The newest 50 in-memory audit entries, newest first |
| `POST /admin/suspend` | operator token | Body `{account_id, suspended, reason, operation_id}`; Moderator or Admin |
| `POST /admin/grant-tokens` | operator token | Body `{character_id, amount, reason, operation_id}`; Admin only |

- Each operator has its own token, registered with
  `AdminHttpState::with_operator` (at least 32 bytes; role Moderator or Admin;
  non-empty actor id). The server stores only its SHA-256 and maps it to the
  actor id and role, so a body never names who acts or with which role. The
  `x-tbg-admin-token` header is compared with every registered hash in
  constant time.
- Bodies are refused past 4 KiB (`DefaultBodyLimit`), unknown JSON fields are
  rejected, the server clock stamps each entry, and errors are JSON
  `{"error": "..."}`. A poisoned engine mutex answers `503` until restart.
- The router binds nothing itself; whoever mounts it must bind it to loopback
  ([SECURITY](SECURITY.md)). `/health/*` and `/metrics` are unauthenticated.
- Content publish and rollback (`admin_publish_content`,
  `admin_rollback_content`, Admin only) and mute (`admin_mute_account`,
  Moderator or Admin) are audited engine methods with receipts, but have **no
  HTTP route and no CLI command**.

## 7. `tbg-backend-admin` CLI

Implemented subcommands: `validate-content --content <dir> [--assets <registry.json>]`,
`list-migrations`, `migrate` (takes no arguments; reads the migrator URL from
`TBG_ORIGINS_MIGRATOR_URL`) and
`capacity-bench --content <dir> [--regions 20] [--players-per-region 50] [--ticks 100]`.
There is no `publish-content`, `rollback-content`, suspend, mute or grant
subcommand.

## 8. Compatibility Rule

`decode_envelope`, `decode_reply` and the gateway accept exactly
`protocol_version == 1`. Postcard is not self-describing, so adding, removing
or reordering a `DomainCommand` variant or field changes the wire format.
**Planned**: every such change bumps `DOMAIN_PROTOCOL_VERSION`, and a
handshake tells clients which version the gateway accepts. Neither minor
versions nor negotiation exist today.
