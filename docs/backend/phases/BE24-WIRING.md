# BE24 — Network, Dispatcher, PostgreSQL Persistence, Fencing, Admin Loopback, and Systemd Wiring

> **Status: Implemented & Verified in Disposable PostgreSQL 19 Fixture (BE25, 2026-12-01).**
> All 10 owner decisions in §8 were finalized and implemented across `BE25` phases F0–F9 on branch `phase/origins-be25-wiring` (PR #92).
> Live production deploy to `tupibg-vps` remains **Pending owner deploy window**; nothing touched `legacy/tbg-classic/`, `archive/`, `tupibg-vps`, or the live `tbg_origins` database.

## 1. Objective, Prerequisites, and Non-Goals

### 1.1 Objective

Wire the tested in-memory backend domain in `crates/tbg-world-backend` into runnable processes backed by PostgreSQL 19 (`migrations/backend/1004–1005`), without weakening any security, economic, fencing, or non-interference guarantee:

1. **Command dispatcher**: `WebSocket` → `GatewayRouter` → Unix Domain Socket (`UdsWorkerFrame`) → Worker (`decode_envelope` → auth / `authorize_character_command` → `BackendEngine` + PostgreSQL SQL transaction → `DomainReply`).
2. **Durable journal & persistence**: commit every durable domain mutation, receipt, outbox event, checkpoint, audit entry, and deployment journal step in `tbg_origins` (`1004–1005`) before acknowledging the client (`BE012-I01`, `BE012-I02`, `BE012-I05`).
3. **Fenced writes**: call `persistence::fenced_advance_region_owner` and enforce `owner_generation` predicates on every region-fenced write, checkpoint, gateway route, and dual-slot handoff (`BE020`, `BE023`).
4. **Loopback-only Admin HTTP router**: mount `admin::build_admin_router` inside a runnable binary bound strictly to loopback, backed by durable `admin_audit_logs` and operator tokens loaded from a restricted host file (`BE019`).
5. **Deployable systemd units**: replace the `NOT-DEPLOYABLE` template guards in `ops/origins/systemd/` only after the roles, readiness endpoint, polkit rule, and disposable-host verification exist (`BE020`).
6. **Disposable PostgreSQL test suite**: verify the entire stack end-to-end against throwaway PostgreSQL 19 containers via `scripts/origins-db-fixture.sh`.

### 1.2 Hard Prerequisites (Owner Decisions Required Before Coding)

`BE24` cannot go live until the four cutover decisions in [DATA-MODEL.md §4](../DATA-MODEL.md) and the schema review items in §3.5 below are resolved by the owner:

1. **Currency source of truth**: `wallet_accounts` vs preview `character_balances` (`reward_token` backfill with balanced ledger entries, and cutover of `reward_receipts`).
2. **Experience source of truth**: `character_progression.xp` vs preview `character_locations.experience` (`0003`).
3. **Region registration**: `tbg-world-server` currently admits only `capital` and `outer-forest` in `tbg_origins.regions`; additional backend regions (`outer_forest` vs `outer-forest` naming alignment and extra regions) require a coordinated server update before backend region FKs can reference them.
4. **Character ownership**: explicit claim or backfill rule linking preview `characters` (created under `dev_credentials`) to `accounts` via `account_characters`.
5. **Additive migration `1006` decision** (§3.5): whether to add `operation_watermarks`, `account_recovery_tokens`, `account_mutes`, and `item_definitions.bind_policy` in a new additive migration `1006-be-wiring-runtime.sql`.

### 1.3 Non-Goals

- No change to `migrations/0001–0003` or their checksums (`tbg_origins.schema_migrations`).
- No modification to `legacy/tbg-classic/` or `archive/`.
- No automatic Caddy cutover or live VPS deploy (`tupibg-vps` stays on `tbg-origins.service` until a separate owner-approved cutover window).
- No changes to the gameplay protocol used by `tbg-world-server serve --preview` until the gateway cutover phase.

---

## 2. Dispatcher Architecture (`DomainEnvelope` → `authorize_character_command` → Engine)

### 2.1 End-to-End Request Flow

```text
Client (WebSocket)
  │  Binary frame (<= 16_384 B, DOMAIN_PROTOCOL_VERSION)
  ▼
Gateway Process (`--role gateway`, 127.0.0.1:8797)
  │  1. Enforce TLS-terminated WebSocket frame size (<= MAX_DOMAIN_FRAME_BYTES)
  │  2. Per-IP and per-connection rate limit (`GatewayRouter::route_client_frame`)
  │  3. Auth boundary:
  │     - Unauthenticated connections may send ONLY `RegisterAccount`, `Login`, `RefreshSession`
  │     - Authenticated connections carry server-side `(account_id, session_generation, active_character_id, region_id)`
  │       derived from the verified bearer session — NEVER trusted from client payload
  │  4. Verify `envelope.session_generation == connection.session_generation`
  │  5. Route to active worker slot (`RegionRoute`) or hold in bounded `HandoffBuffer`
  │     during `< 250 ms` region handoff; encode as `UdsWorkerFrame`
  ▼  Local UDS (`/run/tbg-origins/worker-{a,b}.sock`, length-prefixed Postcard)
World Worker Process (`--role worker --slot a|b`)
  │  1. `decode_uds_frame` -> verify `frame.owner_generation` matches active owned region
  │  2. `decode_envelope(&frame.payload)` -> reject wrong version, oversize, or trailing bytes
  │  3. Route by command class:
  │     (a) Auth commands (`RegisterAccount`, `Login`):
  │         run prepare -> `Argon2Pool` off-lock (`DEFAULT_MAX_CONCURRENT_ARGON2 = 4`) -> SQL commit -> engine commit
  │     (b) Session/account commands (`RefreshSession`, `Logout`, `CreateCharacter`, `SelectCharacter`):
  │         verify bearer token + `session_generation` against `account_sessions` / `accounts`
  │     (c) Character-scoped domain commands:
  │         call `authorize_character_command(access_token, envelope.session_generation, active_character_id, server_now_ms)`
  │         then execute durable SQL transaction + synchronized engine state update
  │  4. Encode `DomainReply` tagged with worker slot & `owner_generation`
  ▼  Local UDS reply
Gateway Process
  │  1. `GatewayRouter::accept_worker_reply(region_id, slot, reply_generation)`
  │     (drops stale replies and increments `fencing_rejections_total`)
  │  2. Forward `DomainReply` to WebSocket client; on `SessionSuperseded`, close old socket cleanly
```

### 2.2 Authorization and Anti-Spoofing Rules

Every rule from [SECURITY.md](../SECURITY.md) and `AGENTS.md` §Non-negotiables applies at the dispatcher boundary:

- **Server-derived identity**: `account_id`, `role`, `session_generation`, `character_id`, authoritative `region_id`, and `(x_cm, z_cm)` come strictly from connection session state and authoritative region state, never from `DomainCommand` fields.
- **No client-supplied authority**:
  - `CraftRecipe` carries no `station_id`; the worker derives eligible stations from the character's authoritative region and position (`BackendEngine::nearby_crafting_stations`).
  - `UseAbility` carries only `ability_id` and optional `target_character_id`; the worker decides PvP eligibility and cooldown/cost settlement.
  - `TerritoryContest` carries only `territory_id`; the worker computes capture contribution from authoritative combat/presence state.
  - Creature kill rewards (`settle_creature_kill_reward`) are server-internal events triggered by authoritative combat simulation — never directly callable by a `DomainCommand`.
- **Session takeover (`BE014-I01`)**: `Login` advances `accounts.session_generation`, revokes prior `account_sessions`, and emits an internal disconnect notification over UDS so the Gateway immediately closes superseded sockets; any already-queued frame with an older `session_generation` is rejected by `authorize_character_command` with `SessionSuperseded`.
- **Argon2id isolation (`BE014-I02`)**: `RegisterAccount`, `Login`, and password recovery MUST run through `auth_pool::Argon2Pool` (`tokio::task::spawn_blocking` + bounded `Semaphore`). Neither the engine mutex nor any PostgreSQL transaction/connection may be held while Argon2id executes.
- **Simulation tick isolation (`BE013-I02`, `BE026-I01`)**: The 20 Hz simulation loop per region runs on dedicated worker tasks and MUST NOT `.await` PostgreSQL queries or Argon2id directly on the tick loop. Durable commands execute on an async command worker pool that commits to PostgreSQL first and applies the committed delta to region memory via bounded channels.

### 2.3 `DomainCommand` Dispatch Matrix

| Command group | `DomainCommand` variants | Auth gate | Idempotency (`OperationId`) | Engine / Persistence path |
| --- | --- | --- | --- | --- |
| Public Auth (off-lock Argon2) | `RegisterAccount`, `Login` | IP rate limit; no bearer required | None (rate-limited; registration unique on `lower(username)` / `lower(email)`) | `Argon2Pool` + `accounts`, `account_sessions` |
| Session Lifecycle | `RefreshSession`, `Logout` | Refresh token or active access token + `session_generation` | None (refresh rotation revokes chain on reuse) | `accounts`, `account_sessions` |
| Character Selection | `CreateCharacter`, `SelectCharacter` | Active session + `session_generation` | `CreateCharacter`: receipt per `acct:{id}` | `characters`, `account_characters`, `character_progression`, `character_mounts`, `wallet_accounts` |
| Inventory & Storage | `InventoryMove`, `InventorySplit`, `InventoryMerge`, `InventoryDestroy`, `StorageDepositStack`, `StorageWithdrawStack` | `authorize_character_command` | `InventoryDestroy`, `StorageDepositStack`, `StorageWithdrawStack` carry receipts | `inventory_slots`, `storage_slots`, `item_instances`, `item_transactions` (needs thin `BackendEngine` wrappers for slot/storage ops) |
| Equipment & Repair | `EquipItem`, `UnequipItem`, `RepairItem` | `authorize_character_command` | `RepairItem`: receipt per `char:{id}` | `equipment_slots`, `inventory_slots`, `item_instances`, `wallet_*` |
| NPC Shops | `NpcShopBuy`, `NpcShopSell` | `authorize_character_command` + region & NPC radius | Receipt per `char:{id}` | `npc_shop_stock`, `wallet_*`, `inventory_slots`, `item_instances`, `item_transactions` |
| Direct Trade | `TradeRequest`, `TradeAccept`, `TradeSetTokens`, `TradeAddInstance`, `TradeLock`, `TradeConfirm`, `TradeCancel` | `authorize_character_command` + same region & radius | Receipt per `char:{id}` on ALL sub-ops and confirm | `trade_sessions`, `trade_offers`, `resource_reservations`, `wallet_*`, `inventory_slots`, `item_instances`, `item_transactions` |
| Global Marketplace | `MarketListStack`, `MarketListInstance`, `MarketSearch`, `MarketBuy`, `MarketCancel` | `authorize_character_command` (`MarketSearch` read-only + rate-limited) | Receipt per `char:{id}` on list, buy, cancel | `market_listings`, `market_escrow`, `market_transactions`, `wallet_*`, `inventory_slots`, `item_instances`, `pending_rewards`, `item_transactions` |
| Crafting & Abilities | `CraftRecipe`, `UseAbility` | `authorize_character_command` + derived station / target checks | Receipt per `char:{id}` | `crafting_receipts`, `inventory_slots`, `item_instances`, `wallet_*`, `item_transactions` |
| Progression, Mounts, Quests, Events | `SwitchMount`, `QuestAccept`, `QuestClaim`, `ClaimWorldEvent` | `authorize_character_command` | Receipt per `char:{id}` on `QuestClaim`, `ClaimWorldEvent` | `character_progression`, `character_mounts`, `quest_progress`, `world_event_occurrences`, `world_event_claims`, `pending_rewards`, `wallet_*` |
| Social & Mail | `SendChat`, `PartyCreate`, `PartyInvite`, `GuildCreate`, `GuildSetRole`, `SendMail`, `ClaimMail` | `authorize_character_command` | Receipt per `char:{id}` on `SendMail`, `ClaimMail`, `GuildCreate` | `parties`, `guilds`, `guild_members`, `mail_messages`, `wallet_*`, `inventory_slots`, `item_instances`, `pending_rewards` |
| Territories | `TerritoryContest` | `authorize_character_command` + active PvP window | Rate-limited / server-scored | `territories`, `territory_history` |

**Wire protocol gaps to address in BE24** (requires explicit `DOMAIN_PROTOCOL_VERSION` bump from `1` to `2` if adding enum variants to `DomainCommand`, because Postcard encodes enum discriminants positionally):

- `TradeAddStack { trade_id, item_id, qty }` (already implemented on `BackendEngine::trade_add_stack`, not yet in `DomainCommand`).
- `StorageDepositInstance { instance_id }` and `StorageWithdrawInstance { instance_id }`.
- `ClaimPendingReward { reward_id }` (allows players to move items from bounded `pending_rewards` into freed `inventory_slots`).
- `StartPasswordRecovery` / `CompletePasswordRecovery` (or expose via dedicated public HTTPS auth flow).
- Missing `BackendEngine` facade methods for `InventoryMove`/`Split`/`Merge`/`Destroy`, `StorageDepositStack`/`WithdrawStack`, `SwitchMount`, `QuestAccept`, `PartyCreate`/`Invite`, `GuildCreate`/`SetRole`, and `TerritoryContest` (currently implemented on domain structs, need engine-level wiring + DB transactions).

### 2.4 Error-to-`DomainReply` Mapping (Zero Leakage)

`BackendError` MUST NEVER be formatted with `{err:?}` directly into `DomainReply::payload_json` when it carries internal context:

| `BackendError` variant | `DomainReply::code` | Client-visible rule |
| --- | --- | --- |
| `Unauthorized(_)` | `"UNAUTHORIZED"` | Fixed message `"invalid credentials"` or `"unauthorized"` (no username existence or hash detail) |
| `AccountSuspended(_)` | `"ACCOUNT_SUSPENDED"` | Fixed message `"account suspended"` (NEVER include `suspension_reason`) |
| `SessionSuperseded { .. }` | `"SESSION_SUPERSEDED"` | Gateway closes superseded socket after sending reply |
| `IdempotencyConflict(_)` | `"IDEMPOTENCY_CONFLICT"` | Safe static message; original receipt returned on exact replay (`ok: true`) |
| `Expired(_)` | `"EXPIRED"` | Safe static message (covers expired `OperationId` > 24 h, listing, trade, session) |
| `DatabaseUnavailable(_)` | `"SERVICE_UNAVAILABLE"` | Log full PostgreSQL error internally via `tracing::error!`; NEVER send SQL error text or DSN to client |
| `StaleOwnerGeneration { .. }` | `"RETRY_HANDOFF"` | Gateway/client retries against the new owner generation; never exposes internal worker slot IDs |
| `InsufficientFunds`, `InsufficientItems`, `InsufficientStock`, `InventoryFull`, `StorageFull`, `PendingRewardsFull`, `ItemUnavailable`, `LevelTooLow`, `PriceRevisionMismatch`, `OutOfRange`, `SelfActionForbidden`, `InvalidState`, `InvalidEquipmentSlot`, `RateLimited`, `PermissionDenied`, `NotFound`, `AlreadyExists`, `InvalidInput` | Uppercase snake_case matching variant | Sanitized domain message; no SQL/schema/internal stack details |

---

## 3. Durable Journal & PostgreSQL Persistence (`1004`–`1005`)

### 3.1 Connection Pool & Transaction Discipline

- **Role separation**: Workers and Gateway connect exclusively with `TBG_ORIGINS_DB_URL` (`tbg_origins_runtime`, least-privilege grants from `1004`/`1005`). Only `tbg-world-server migrate` and `tbg-backend-admin migrate` use `TBG_ORIGINS_MIGRATOR_URL`.
- **Pool sizing (single 4-vCPU / 8 GiB VPS)**: bounded pool (`max_size = 16` per worker slot, so dual-slot overlap peaks at `<= 32` connections, well below PostgreSQL's `max_connections = 100`).
- **Per-transaction safety settings**: every durable transaction begins with:
  ```sql
  SET LOCAL lock_timeout = '1s';
  SET LOCAL statement_timeout = '5s';
  SET LOCAL search_path = pg_catalog;
  ```
- **Fail-closed availability (`BE012-I05`)**: a background health probe updates `BackendEngine::set_db_available(bool)` and readiness state; any SQL pool acquisition failure or transaction commit failure aborts the command, leaves in-memory state untouched, returns `DatabaseUnavailable`, and flips `/health/ready` to `503`.
- **Commit-before-acknowledge**: in-memory engine state is updated ONLY after `tx.commit().await` succeeds, and `DomainReply` is sent ONLY after commit.

### 3.2 Canonical Row Lock Order (`DATA-MODEL.md §3`)

Every multi-entity SQL transaction MUST acquire `SELECT ... FOR UPDATE` locks in this exact order to eliminate deadlocks:

1. `tbg_origins.region_ownership` by `(world_id, region_content_id)` (when the command is region-fenced: NPC shop, craft, trade, kill reward, checkpoint).
2. Domain aggregate row (`trade_sessions` by `trade_id`, `market_listings` by `listing_id`, `npc_shop_stock` by `(world_id, shop_id, item_id)`, or `mail_messages` by `mail_id`).
3. `tbg_origins.wallet_accounts` sorted by ascending `character_id`.
4. `tbg_origins.inventory_slots`, `storage_slots`, `equipment_slots`, and `item_instances` sorted by ascending `(character_id, slot_index)` or `instance_id`.
5. `tbg_origins.operation_receipts` (`INSERT ... ON CONFLICT (operation_id) DO NOTHING RETURNING ...`).

### 3.3 Durable Idempotency & Journal Pattern (`1004` / `1005`)

Every state-changing durable command executes inside one PostgreSQL transaction:

1. **Idempotency & retention check**:
   - Reject UUIDv7 `operation_id` older than `24 h` (`IDEMPOTENCY_RETENTION_MS`) before touching domain rows.
   - Check `operation_receipts` for `operation_id`:
     - Found with matching `(actor_id, payload_sha256)` and `created_at >= clock_timestamp() - interval '24 hours'` → return stored `response_json` immediately without re-executing.
     - Found with matching `(actor_id, payload_sha256)` and `created_at < clock_timestamp() - interval '24 hours'` → return `Expired` (`BE012-I04`).
     - Found with different `actor_id` or `payload_sha256` → return `IdempotencyConflict`.
     - Not found, and `operation_id <= actor_watermark` (if watermark table is approved in `1006`) → return `Expired`.
2. **Apply domain mutations** in canonical lock order across the `1004`/`1005` tables:
   - Double-entry wallet mutations insert into `wallet_transactions` (`UNIQUE (operation_id, kind)`) and balanced rows into `wallet_entries` (`SUM(delta_amount) = 0`), then update `wallet_accounts` (`available`, `reserved`, `economy_revision = economy_revision + 1`).
   - Item mutations update `inventory_slots` / `equipment_slots` / `storage_slots` / `item_instances` / `pending_rewards` and append `item_transactions`.
   - Trade, market, crafting, quest, event, mail, and admin actions write their domain tables (`trade_sessions`, `trade_offers`, `resource_reservations`, `market_listings`, `market_escrow`, `market_transactions`, `crafting_receipts`, `quest_progress`, `world_event_claims`, `mail_messages`, `admin_audit_logs`).
3. **Record durable receipt & outbox** in the same transaction:
   - `INSERT INTO tbg_origins.operation_receipts (operation_id, actor_id, operation_kind, payload_sha256, status, response_json)`
   - `INSERT INTO tbg_origins.outbox_events (operation_id, topic, payload_json)` for asynchronous projections/notifications.
4. **Commit** (`tx.commit().await`).

### 3.4 Transactional Outbox Relay & Background Sweepers

- **Outbox worker**: polls `SELECT ... FROM tbg_origins.outbox_events WHERE status = 'Pending' AND next_attempt_at <= clock_timestamp() ORDER BY event_id LIMIT 64 FOR UPDATE SKIP LOCKED`, dispatches notifications/audit streams, marks `Processed` (or exponential backoff up to `MAX_OUTBOX_ATTEMPTS = 5` → `DeadLetter`), and deletes processed rows older than 7 days.
- **Expiry sweepers** (leader-elected or partitioned by region/shard, using bounded batches and idempotent system `OperationId`s):
  - `account_sessions`: delete revoked/expired sessions past chain retention.
  - `trade_sessions`: cancel expired open trades, releasing `wallet_accounts.reserved`, `inventory_slots.reserved_qty`, and `resource_reservations`.
  - `market_listings`: transition `Active` → `Expired` past `expires_at` (items stay safely in `market_escrow` until seller reclaims).
  - `mail_messages`: refund unsettled expired mail attachments to sender (`EscrowPool` → sender wallet / pending box).

### 3.5 Schema Gaps Requiring Owner Decision (Candidate Additive Migration `1006`)

Migrations `1004` and `1005` are complete for core persistence, with four runtime gaps discovered while designing `BE24`:

| Item | Current `1004–1005` state | Options for owner decision |
| --- | --- | --- |
| **1. Per-actor idempotency watermark (`BE012-I04`)** | `operation_receipts` has `SELECT, INSERT` for `tbg_origins_runtime` (append-only, no `DELETE`), and no watermark table. | **Option A (Recommended)**: additive migration `1006` adds `tbg_origins.operation_watermarks (actor_id text PRIMARY KEY, watermark_op_id uuid NOT NULL, updated_at timestamptz)` with `SELECT, INSERT, UPDATE` for runtime + a migrator/maintenance job that compacts receipts older than 24 h while advancing watermarks.<br>**Option B**: retain all `operation_receipts` rows during beta (no compaction) and enforce 24 h expiry via `created_at` + UUIDv7 timestamp check only. |
| **2. Password recovery tokens & chat mutes** | In-memory only (`AccountService::recovery_tokens`, `SocialService::mutes`); lost on restart. | **Option A (Recommended)**: include `tbg_origins.account_recovery_tokens` (storing SHA-256 hash, expiry, `used_at`) and `tbg_origins.account_mutes` (`account_id PK`, `muted_until`, `reason`, `updated_at`) in migration `1006`.<br>**Option B**: defer durable recovery/mutes to post-beta. |
| **3. `item_definitions.bind_policy`** | `item_definitions` has `category, stackable, max_stack, max_durability, catalog_revision`, but no `bind_policy` column (`items.json` now carries `bind_policy`). | **Option A (Recommended)**: add `bind_policy text NOT NULL DEFAULT 'None' CHECK (bind_policy IN ('None','BindOnPickup','BindOnEquip'))` in `1006` (additive, safe with `1004`).<br>**Option B**: derive bind policy solely from the loaded content bundle in memory (DB `item_instances.bound` already exists in `1004`). |
| **4. Live `content_revisions` writer role** | `tbg_origins_runtime` has `SELECT` only on `content_revisions` and `item_definitions` (`1004`/`1005`). | **Option A (Recommended)**: keep `content_revisions` / `item_definitions` migrator-only; `tbg-backend-admin publish-content` / `rollback-content` writes them using `TBG_ORIGINS_MIGRATOR_URL`, then notifies workers over loopback admin API to reload the active revision.<br>**Option B**: grant `INSERT`/`UPDATE` on `content_revisions` to runtime so the loopback HTTP API writes it directly. |

Note: rotated refresh token reuse detection (`retired_refresh`) does **not** need a new table — `account_sessions` already stores unique `refresh_token_hash` with `revoked_at`, so keeping rotated rows until `chain_started_at + max_chain_lifetime` lets the runtime detect reuse directly in `account_sessions`.

---

## 4. Fenced Writes & Dual-Slot Rolling Handoff (`fenced_advance_region_owner`)

### 4.1 Region-Fenced Write Predicate

Every SQL transaction whose authority depends on owning a region (`world_checkpoints` insert, kill reward settlement, NPC shop trade, crafting, direct trade, territory update) executes this guard as step 1 inside the transaction:

```sql
SELECT owner_worker_id, owner_generation, state, lease_expires_at
FROM tbg_origins.region_ownership
WHERE world_id = $1 AND region_content_id = $2
FOR SHARE;
```

The transaction proceeds ONLY when:
- `owner_worker_id == self.worker_id` (`"worker-a"` or `"worker-b"`),
- `owner_generation == expected_generation`,
- `state == 'Active'`, and
- `lease_expires_at > clock_timestamp()`.

Otherwise the transaction rolls back immediately, increments `fencing_rejections_total`, returns `BackendError::StaleOwnerGeneration`, and the worker self-fences that region locally (stops ticking and drops ownership until re-assigned).

### 4.2 Lease Heartbeat Loop

- Default region lease: `15 s`; worker renews every `5 s` via:
  ```sql
  UPDATE tbg_origins.region_ownership
  SET lease_expires_at = clock_timestamp() + interval '15 seconds',
      updated_at = clock_timestamp()
  WHERE world_id = $1
    AND region_content_id = $2
    AND owner_worker_id = $3
    AND owner_generation = $4
    AND state = 'Active'
  RETURNING lease_expires_at;
  ```
- Zero rows returned → immediate local self-fence (worker stops ticking that region and logs an alert).

### 4.3 Durable Dual-Slot Handoff Protocol

Implemented in a compiled controller subcommand (e.g., `tbg-backend-admin rolling-deploy --from a --to b` invoked by `ops/origins/rolling-deploy.sh` / `tbg-deploy-controller.service`), persisting every state transition to `tbg_origins.deployment_journal`:

1. **Preflight & Journal Open**:
   - Verify host headroom (`free_ram_mib >= 2048`, `free_disk_gib >= 10`, `cpu_utilization_pct <= 85`), schema/protocol compatibility (`ReleaseCompatibility::CompatibleRolling`), and active regions on `from_slot`.
   - `INSERT INTO tbg_origins.deployment_journal (deployment_id, from_slot, to_slot, phase, regions_json)` with `phase = 'Preflight'`. Unique index `deployment_journal_one_open_key` guarantees at most one concurrent deployment in PostgreSQL.
2. **Start Candidate Worker & Readiness Gate**:
   - Start `tbg-world-worker@<to_slot>.service` (via narrow polkit rule, §6.2).
   - Poll candidate's loopback `GET /health/ready` until `200 OK` (`ready: true`, `db_available: true`, matching `content_revision`) with a `30 s` timeout. Never use `systemctl is-active` as readiness.
   - Update `deployment_journal.phase = 'CandidateReady'`. On failure/timeout, stop candidate, mark `Aborted`, leave active slot untouched.
3. **Per-Region Fenced Cutover (for each region `R` at generation `G` on `from_slot`)**:
   - **Step 3a (Drain & Buffer)**:
     - Begin DB tx: set `region_ownership.state = 'Draining'` (`WHERE owner_worker_id = from_worker AND owner_generation = G AND state = 'Active'`) and update `deployment_journal` (`phase = 'HandingOff'`, `regions_json[R] = { step: "DrainingSource", drain_generation: G }`). Commit.
     - Instruct Gateway (`update_route(R, from_slot, G, handoff_buffering = true)`) to hold incoming frames for `R` in bounded `HandoffBuffer` (`max_handoff_buffer_ms = 1000`).
     - Instruct Source Worker to pause ticks for `R`, wait for in-flight DB transactions on `R` to drain (`<= 500 ms`), and export a sealed `RegionSnapshot` (ephemeral runtime state only — never wallet/inventory/ledger).
   - **Step 3b (Stage on Candidate)**:
     - Transfer `SealedRegionSnapshot` to Candidate Worker over loopback/UDS; Candidate verifies SHA-256 checksum and `schema_version` (`RegionSnapshot::unseal`), loads `R` in standby (`not yet ticking`).
     - Record `SnapshotLoadedOnCandidate` in `deployment_journal`.
   - **Step 3c (Atomic Fenced Cutover in PostgreSQL)**:
     - Inside one PostgreSQL transaction:
       1. Call `persistence::fenced_advance_region_owner(&tx, world_id, R, G, to_slot.worker_id(), lease)` → atomically transitions `(from_worker, G, Draining)` to `(to_worker, G + 1, Active)` with `SET LOCAL lock_timeout = '1s'`.
       2. Insert the candidate-sealed snapshot (`owner_generation = G + 1`) into `tbg_origins.world_checkpoints`.
       3. Update `deployment_journal.regions_json[R].step = "CutoverCommitted"`.
     - Commit. From this instant, any late write from `from_slot` at generation `G` is rejected by PostgreSQL (`StaleOwnerGeneration`).
   - **Step 3d (Gateway Switch & Resume)**:
     - Tell Candidate Worker to activate `R` at `G + 1` and start 20 Hz ticking.
     - Tell Gateway `update_route(R, to_slot, G + 1, handoff_buffering = false)` → Gateway atomically releases buffered frames relabeled to `G + 1` to Candidate Worker in arrival order before routing new frames.
     - Tell Source Worker to drop `R` from memory.
     - Record handoff pause duration (`rolling_handoff_pause_ms_max`, target `< 250 ms`) and increment `rolling_handoffs_total`.
4. **Complete & Drain Old Slot**:
   - Once all regions in `regions_json` are `CutoverCommitted`, update `deployment_journal` (`phase = 'Completed'`, `completed_at = clock_timestamp()`), stop `tbg-world-worker@<from_slot>.service`, and exit `0`.
5. **Crash Recovery & Forward Rollback**:
   - On controller startup (`tbg-backend-admin rolling-deploy --recover`), query any open row in `deployment_journal` (`phase IN ('Preflight', 'CandidateReady', 'HandingOff')`).
   - For each region in `DrainingSource` or `SnapshotLoadedOnCandidate`, if `region_ownership` is still at `(from_worker, G)`, call `fenced_advance_region_owner(..., G, from_worker, lease)` to return authority to `from_slot` at **`G + 1`** (strictly monotonic, never reusing `G`), instruct Gateway to unbuffer at `G + 1`, and mark `RolledBackForward`. Regions already `CutoverCommitted` at `G + 1` remain untouched on `to_slot`.
   - Operator-initiated rollback (`--rollback`) ALWAYS advances generation forward (`G + 1 → G + 2`).

### 4.4 Restoring Live Tick & Pool Metrics (`BE025-I01`)

Once the worker 20 Hz simulation loop and PostgreSQL pool are wired in `BE24`, restore and populate:
- `tbg_tick_duration_us_p95` / `tbg_tick_duration_us_p99` / `tbg_delayed_ticks_total` (measured from real 50 ms region tick wall-clock durations via `observability::LatencyWindow`).
- `tbg_db_pool_in_use` / `tbg_db_pool_wait_us_p99` (bounded-label gauges/histograms from the runtime SQL pool).
- `tbg_argon2_active_jobs` / `tbg_argon2_queue_wait_us_p99` (from `Argon2Pool`).

---

## 5. Loopback-Only Admin Router Mounted in a Binary (`BE019`)

### 5.1 Hard Binding & Secret-Loading Invariants

- **Mandatory loopback enforcement**: the function that binds the Admin/Metrics listener (e.g. `bind_loopback_admin_listener(addr: SocketAddr)`) MUST validate:
  ```rust
  if !addr.ip().is_loopback() {
      return Err(BackendError::InvalidInput(format!(
          "refusing non-loopback admin listener {addr}; only 127.0.0.1 or ::1 is permitted"
      )));
  }
  ```
  There is no CLI flag or environment override to bypass this check.
- **Operator token loading**:
  - Loaded from `TBG_ORIGINS_ADMIN_TOKENS_FILE` (default `/etc/tbg-origins/admin-tokens.json`, owned `root:tbg-origins`, mode `0640`, NEVER in git, NEVER passed via argv, NEVER printed in logs or error messages).
  - Startup refuses to bind `/admin/*` if file permissions are world-readable (`mode & 0o007 != 0`) or if any token is `< 32` bytes or maps to `AccountRole::Player`.
  - Tokens are immediately hashed with SHA-256 into `AdminHttpState::with_operator` and raw strings are dropped.
- **Port isolation from live preview (`127.0.0.1:8787`/`8788`)**:
  - Gateway metrics/health: `127.0.0.1:8789`
  - Worker Slot A loopback admin/readiness/metrics: `127.0.0.1:8790`
  - Worker Slot B loopback admin/readiness/metrics: `127.0.0.1:8791`

### 5.2 Complete Route Surface & RBAC

Extend `admin::build_admin_router` with full coverage of the audited operator actions already in `BackendEngine`:

| Route | Auth / Role | Backing persistence & behavior |
| --- | --- | --- |
| `GET /health/live` | Loopback only (no token) | Process alive (`200 OK`) |
| `GET /health/ready` | Loopback only (no token) | `200 OK` iff `db_available` (live `SELECT 1` probe < 5 s old) AND `content_revision >= 1` AND `!shutting_down`; else `503` |
| `GET /metrics` | Loopback only (no token) | Bounded-label Prometheus text (`metrics_snapshot_at`) |
| `GET /admin/audit` | `Moderator` or `Admin` | Paginated newest-first read from `tbg_origins.admin_audit_logs` (capped at `MAX_AUDIT_PAGE = 50`) |
| `POST /admin/suspend` | `Moderator` or `Admin` | Single SQL tx: update `accounts.status` + `suspension_reason` + revoke `account_sessions` + insert `admin_audit_logs` + `operation_receipts` + `outbox_events` |
| `POST /admin/mute` | `Moderator` or `Admin` | Single SQL tx: upsert `account_mutes` (if `1006` approved) + update in-memory `SocialService` + insert `admin_audit_logs` + `operation_receipts` |
| `POST /admin/grant-tokens` | **`Admin` only** | Single SQL tx: zero-sum `SystemMint` → `Character` in `wallet_transactions`/`wallet_entries`, update `wallet_accounts`, insert `admin_audit_logs` + `operation_receipts` |
| `POST /admin/content/publish` | **`Admin` only** | Validates bundle manifest, SHA-256, internal refs, AND `assets/registry.json` (`validate_against_asset_registry`), persists/reloads active revision, writes `admin_audit_logs` |
| `POST /admin/content/rollback` | **`Admin` only** | Refuses rollback if active items/pins exist (`referenced_item_ids`), rolls back to an older active revision, writes `admin_audit_logs` |

- Every `POST /admin/*` route enforces `DefaultBodyLimit::max(4_096)`, `#[serde(deny_unknown_fields)]`, mandatory `reason` (`3..=500` bytes), mandatory `operation_id`, and server-stamped `actor_id`/`actor_role`/`created_at` derived from the constant-time token hash lookup.
- Admin HTTP handlers execute asynchronously on the control Tokio runtime and never hold the engine mutex across SQL `.await` calls.

---

## 6. Deployable Systemd Units & Host Permissions

### 6.1 Binary Roles & CLI Surface

Match the planned CLI flags already documented in `ops/origins/systemd/*.service` (either inside `tbg-world-server` or a dedicated binary invoked by the units; keeping `tbg-world-server` preserves `install-release.sh` artifact layout while keeping legacy `serve --dev|--preview` untouched):

1. **Gateway (`tbg-gateway.service`)**:
   ```text
   /opt/tbg-origins/current/tbg-world-server \
     --role gateway \
     --listen 127.0.0.1:8797 \
     --metrics-listen 127.0.0.1:8789 \
     --uds-dir /run/tbg-origins
   ```
   - CLI flags MUST override `TBG_ORIGINS_GAME_BIND` and `TBG_ORIGINS_OPS_BIND` in `/etc/tbg-origins/server.env` so it cannot collide with `tbg-origins.service` (`8787`/`8788`).
   - Binds control socket `/run/tbg-origins/gateway-control.sock` (`0660`, `tbg-origins:tbg-origins`) for controller route updates.

2. **World Worker (`tbg-world-worker@a.service`, `tbg-world-worker@b.service`)**:
   ```text
   /opt/tbg-origins/current/tbg-world-server \
     --role worker \
     --slot %i \
     --uds /run/tbg-origins/worker-%i.sock \
     --admin-listen 127.0.0.1:8790   # (8790 for slot a, 8791 for slot b via Environment or drop-in)
   ```
   - Unlinks its own stale `/run/tbg-origins/worker-%i.sock` before bind (never touches the other slot's socket).
   - Creates UDS with `0660` permissions inside `/run/tbg-origins` (`RuntimeDirectoryPreserve=yes`, `RuntimeDirectoryMode=0750`).
   - Reads `TBG_ORIGINS_DB_URL` and `TBG_ORIGINS_ADMIN_TOKENS_FILE` from `/etc/tbg-origins/server.env`.
   - Retains `MemoryHigh=2G`, `MemoryMax=3G`, `LimitNOFILE=32768`, `NoNewPrivileges=yes`, `PrivateTmp=yes`, `ProtectSystem=strict`, `ProtectHome=yes`.

3. **Rolling Deployment Controller (`tbg-deploy-controller@.service` or parameterized `tbg-deploy-controller.service`)**:
   - Invokes `ops/origins/rolling-deploy.sh` which delegates to `tbg-backend-admin rolling-deploy --from <ACTIVE> --to <CANDIDATE>` (auto-detecting the active slot from `tbg_origins.region_ownership` when called with `--auto` from systemd).
   - Runs as `User=tbg-origins`, `Group=tbg-origins` (NEVER `root`).

### 6.2 Narrow Polkit Rule (No Root Controller)

Install `/etc/polkit-1/rules.d/50-tbg-origins-workers.rules` (owned `root:root`, `0644`) granting `tbg-origins` ONLY `start`/`stop`/`restart` on the two worker template instances:

```javascript
polkit.addRule(function(action, subject) {
    if (action.id === "org.freedesktop.systemd1.manage-units" &&
        subject.user === "tbg-origins") {
        var unit = action.lookup("unit");
        var verb = action.lookup("verb");
        if ((unit === "tbg-world-worker@a.service" || unit === "tbg-world-worker@b.service") &&
            (verb === "start" || verb === "stop" || verb === "restart")) {
            return polkit.Result.YES;
        }
    }
});
```

### 6.3 Checklist to Remove `AssertPathExists=/etc/tbg-origins/NOT-DEPLOYABLE-*`

Each `AssertPathExists` guard in `ops/origins/systemd/` is removed ONLY in the commit that satisfies ALL of its criteria:

- **`tbg-gateway.service`**: `--role gateway` implemented, WS + UDS routing verified against loopback workers, non-loopback `--metrics-listen` refused, unit tested cleanly with `systemd-analyze verify` and on a staging/disposable host.
- **`tbg-world-worker@.service`**: `--role worker` implemented, UDS bind/unlink verified, loopback `/health/ready` + `/metrics` + `/admin/*` wired to PostgreSQL `1004–1005`, fenced writes + lease renewal verified, unit tested cleanly.
- **`tbg-deploy-controller.service`**: compiled controller + `rolling-deploy.sh` handoff wired to durable `deployment_journal` and `fenced_advance_region_owner`, polkit rule verified for `User=tbg-origins` (refusing any other unit), end-to-end A→B→A handoff and mid-handoff crash recovery verified.
- **Caddy cutover (`8787` → `8797`)**: remains a separate, explicit owner-approved cutover step after all three units pass verification alongside the live service.

---

## 7. Disposable PostgreSQL Test Plan (`scripts/origins-db-fixture.sh`)

All persistence and wiring tests run locally against a disposable loopback PostgreSQL 19 container started by `scripts/origins-db-fixture.sh` (which exports `TBG_ORIGINS_TEST_MIGRATOR_URL` and `TBG_ORIGINS_TEST_RUNTIME_URL` with one-time passwords and destroys the volume on exit), executed under the shared host validation lock (`docs/VALIDATION.md`):

```bash
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-be-wiring-target \
  scripts/origins-db-fixture.sh \
  cargo test -p tbg-world-backend --test <test_target>
```

### 7.1 Planned Test Targets & Scenarios

| Test target | Scope & exact invariants verified against live PostgreSQL 19 |
| --- | --- |
| `tests/backend_migrations_pg.rs` (extend existing) | Migrations `0001–0003` + `1004–1005` (+ `1006` if approved) apply cleanly; idempotent re-run; checksum drift rejected; `tbg_origins_runtime` cannot `UPDATE accounts.role`, cannot `UPDATE`/`DELETE`/`TRUNCATE admin_audit_logs` (trigger fires `insufficient_privilege`), cannot write `backend_schema_migrations`. |
| `tests/be24_dispatcher_pg.rs` (new) | Real Gateway + Worker over temp-dir UDS + PostgreSQL: `RegisterAccount` & `Login` run Argon2id off engine lock while 20 Hz tick / read requests continue; session takeover invalidates old WS with `SessionSuperseded`; `authorize_character_command` blocks cross-account character spoofing; NPC buy/sell, craft (derived station), trade, market, mail, quest claim commit to `1004–1005`; worker process restarts cold from PostgreSQL and `reconcile_economy` passes with zero drift. |
| `tests/be24_concurrency_pg.rs` (new) | True parallel Tokio tasks against pooled PostgreSQL connections: (1) 10 concurrent `MarketBuy` on 1 listing → exactly 1 commits (`market_transactions.listing_id UNIQUE`), 9 cleanly rejected, zero negative balances; (2) 10 concurrent `TradeConfirm` on same trade → exactly 1 commits; (3) simultaneous A→B and B→A trades/mails verify canonical lock order produces zero SQL deadlocks (`40P01`); (4) duplicate `OperationId` replay across worker restart returns cached `operation_receipts.response_json`; (5) reused `OperationId` with altered payload returns `IdempotencyConflict`; (6) `OperationId` > 24 h returns `Expired` without re-execution (`BE012-I04`). |
| `tests/be24_fencing_handoff_pg.rs` (new) | Dual-slot Worker A + Worker B + Gateway over real UDS + PostgreSQL: (1) full rolling handoff A→B (`deployment_journal`, `fenced_advance_region_owner` `G → G+1`, `world_checkpoints`, Gateway buffer flush with zero dropped/reordered frames, handoff pause recorded); (2) stale Worker A write/checkpoint at generation `G` rejected by PostgreSQL with `StaleOwnerGeneration` and increments `fencing_rejections_total`; (3) simulated controller crash mid-handoff (`DrainingSource` & `SnapshotLoadedOnCandidate`) recovered deterministically from durable `deployment_journal` (`G → G+1` on source, never undoing already-committed `CutoverCommitted` regions); (4) forward rollback B→A advances to `G+2`. |
| `tests/be24_admin_loopback_pg.rs` (new) | Real Axum listener bound to `127.0.0.1:0`: (1) non-loopback bind (`0.0.0.0:0`) refused at startup; (2) world-readable token file refused; (3) Player token / bad token rejected `401`; Moderator allowed `/admin/suspend`, `/admin/mute`, `/admin/audit`, refused `/admin/grant-tokens` & `/admin/content/*` (`403`); Admin allowed all; (4) every mutation writes an immutable `admin_audit_logs` row in the same SQL transaction; (5) `GET /health/ready` returns `200` when healthy and `503` when DB connection fails or worker is draining; (6) `GET /metrics` exposes bounded-label Prometheus counters/latencies including real tick and fencing metrics. |
| `tests/be24_db_outage_pg.rs` (new) | Interrupt database connectivity (pause/disconnect pool or drop runtime connections): economic writes fail closed with `DatabaseUnavailable` without mutating in-memory balances/items; `DomainReply` returns sanitized `SERVICE_UNAVAILABLE` without leaking DSN or SQL details; `/health/ready` flips `503`; restoring DB restores `200` and clean reconciliation. |

### 7.2 Deferred Heavy / Host Verification (Owner-Authorized Only)

- Running the 10-profile `tbg-world-loadtest` ladder (`10 → 1000` bots) against live Gateway + Worker + PostgreSQL (`BE026-I01`) is a heavy benchmark run and stays deferred until explicitly requested by the owner (`docs/VALIDATION.md`).
- Systemd unit + polkit live host verification runs only on a staging host or during an owner-approved maintenance window — never on `tupibg-vps` without explicit authorization.

---

## 8. Owner Review Checklist (STOP Before Implementation)

Please review and confirm the following items before `BE24` implementation begins:

1. **Cutover decisions (`DATA-MODEL.md §4`)**: confirm authoritative ownership and backfill policy for `wallet_accounts` vs `character_balances`, `character_progression.xp` vs `character_locations.experience`, `regions` registration (`capital` / `outer-forest` vs backend region keys), and `account_characters` vs `dev_credentials`.
2. **Additive migration `1006` (§3.5)**: approve or adjust the recommended options for `operation_watermarks`, `account_recovery_tokens`, `account_mutes`, `item_definitions.bind_policy`, and keeping `content_revisions` migrator-only.
3. **Wire protocol v2 (§2.3)**: confirm bumping `DOMAIN_PROTOCOL_VERSION` from `1` to `2` to add `TradeAddStack`, `StorageDepositInstance`, `StorageWithdrawInstance`, and `ClaimPendingReward` before clients adopt the domain protocol.
4. **Binary topology (§6.1)**: confirm adding `--role gateway` and `--role worker` inside `tbg-world-server` (preserving `ops/origins/systemd/*.service` `ExecStart` paths and `install-release.sh` layout) vs shipping a separate binary.
5. **Loopback worker admin ports (§5.1)**: confirm `127.0.0.1:8790` (slot `a`) and `127.0.0.1:8791` (slot `b`) alongside gateway `127.0.0.1:8797` (game) / `127.0.0.1:8789` (metrics), keeping `8787`/`8788` untouched for `tbg-origins.service`.
