# TBG Origins — Persistent Data Model (`BE00–BE23`)

PostgreSQL 19 (`tbg_origins` schema) is the authoritative persistent store.
The backend extends the live `tbg-world-server` schema additively: the
server migrations `0001`–`0003`, their checksums and their objects never
change. No SQL adapter for the backend domain exists yet (the domain runs in
memory), so backend migrations `1004`–`1005` have never been applied.

## 1. Server Preview Tables (`migrations/0001`–`0003`, Preserved)

Owned by `crates/tbg-world-server/src/persistence/schema.rs`; versions are
recorded in `tbg_origins.schema_migrations`.

| Table | Primary key | Purpose |
| --- | --- | --- |
| `application` | `singleton` | Marker row `application_id = 'TBG-ORIGINS'` |
| `schema_migrations` | `version` | Server migration log (`1..3`) with SHA-256 `checksum` |
| `worlds` | `world_id` | World and its bound `catalog_digest` |
| `regions` | `(world_id, region_id)` | Numeric region id plus content key; `UNIQUE (world_id, region_content_id)` |
| `characters` | `(world_id, character_id)` | Identity column `character_id`, `mount_content_id` |
| `character_locations` | `(world_id, character_id)` | `region_id`, `x_cm`, `z_cm`, `character_revision`, `checkpoint_at`, `experience` (added by `0003`) |
| `dev_credentials` | `token_digest` | Preview credentials for one character, at most 24 h |
| `character_balances` | `(world_id, character_id, currency_key)` | Preview `reward_token` `balance >= 0`, `economy_revision` |
| `transfer_receipts` | `(world_id, character_id, transfer_id)` | Immutable region transfer outcomes (`C017`) |
| `reward_receipts` | `(world_id, region_run_id, spawn_ordinal)` | Immutable kill reward outcomes; FK to `character_balances` |

## 2. Backend Schema (`migrations/backend/1004`–`1005`)

### 2.1 Versioning and migrator

- Backend versions are `1004` and `1005`, recorded in
  `tbg_origins.backend_schema_migrations` (`CHECK (version >= 1004)`), so they
  can never be mistaken for server versions.
- They require server schema versions `1..3`. `tbg-backend-admin migrate`
  verifies that `schema_migrations` records versions 1, 2 and 3 with the
  checksums of the files embedded in the binary before applying anything.
- One transaction per version. Each takes
  `pg_try_advisory_xact_lock_shared` on the server `MIGRATION_LOCK` key (it
  coexists with server runtime sessions but never with a server migration)
  and an exclusive backend key; either failing is a "busy" error. It runs
  under `lock_timeout = 3s`, `statement_timeout = 30s` and
  `search_path = pg_catalog`.
- Files use plain `CREATE` statements. An applied version is detected by
  `to_regclass` plus a checksum comparison; it is never re-run. A recorded
  version newer than the binary, a gap or a checksum drift aborts the run.
- The migrator reads `TBG_ORIGINS_MIGRATOR_URL` from the environment, as the
  server does, and never prints it.
- Creating the foreign keys to `characters` and `regions` briefly takes a
  `SHARE ROW EXCLUSIVE` lock on those server tables; under load the 3 s lock
  timeout may abort the run, which is then retried.

### 2.2 Identities

- **Regions** are addressed by their content key everywhere in the backend,
  matching the Rust domain (`region_id: String`). Every region-scoped table
  carries `world_id bigint NOT NULL` and `region_content_id text COLLATE "C"`
  with `FOREIGN KEY (world_id, region_content_id) REFERENCES regions
  (world_id, region_content_id)`: `character_progression`
  (`respawn_region_content_id`), `trade_sessions`, `territories`,
  `region_ownership` and `world_checkpoints`. `world_checkpoints` also
  references `region_ownership`.
- **Characters** are referenced as `(world_id, <character column>)` →
  `characters (world_id, character_id)` by every table that holds or moves
  value: `account_characters`, `character_progression`, `character_mounts`,
  `item_instances.owner_character_id`, the three slot tables,
  `pending_rewards`, `wallet_accounts`, `resource_reservations`,
  `trade_sessions.char_a/char_b`, `trade_offers`, `market_listings.seller_id`,
  `market_transactions.buyer_id/seller_id`, `crafting_receipts`,
  `quest_progress`, `world_event_claims`, `guilds.leader_id`, `guild_members`
  and `mail_messages.sender_id/recipient_id`. `trade_offers`,
  `market_transactions`, `world_event_occurrences`, `world_event_claims`,
  `guilds`, `guild_members`, `territories`, `territory_history` and
  `npc_shop_stock` carry `world_id` for this reason.
- **Accounts** use `account_id`; `friends` and `blocked_accounts` reference
  it. `parties` stays account-free transient state without foreign keys.

### 2.3 Tables in `1004-be-accounts-economy.sql`

| Table | Key columns and invariants |
| --- | --- |
| `backend_schema_migrations` | `version PK (>= 1004)`, `checksum` (32 bytes), `applied_at` |
| `accounts` | `account_id PK`, unique `lower(username)`, unique `lower(email)`, `length(email) <= 254`, Argon2id `password_hash`, `role IN ('Player','Moderator','Admin')`, `status IN ('Active','Suspended')`, `session_generation >= 1` |
| `account_sessions` | `session_id PK`, `account_id FK`, unique `token_hash` and `refresh_token_hash`, `chain_started_at`, `expires_at`, `revoked_at` |
| `account_characters` | `(world_id, character_id) PK FK`, `account_id FK`, `display_name` |
| `character_progression` | `(world_id, character_id) PK FK`, `level 1..100`, `xp >= 0`, `active_mount_id`, `respawn_region_content_id FK`, capacities |
| `character_mounts` | `(world_id, character_id, mount_id) PK`, `species_id`, `evolution_stage 0..5`, `mount_xp` |
| `item_definitions` | `item_id PK`, `category`, `UNIQUE (item_id, category)`, `stackable`, `max_stack`, `max_durability`, `catalog_revision` |
| `item_instances` | `instance_id PK`, `item_id FK`, `(world_id, owner_character_id) FK`, `location_kind`, `durability <= max_durability`, `upgrade_level 0..15` |
| `inventory_slots` / `storage_slots` | `(world_id, character_id, slot_index) PK`, `quantity >= 1`, `instance_id UNIQUE NULL` (instance implies quantity 1); inventory adds `reserved_qty <= quantity` |
| `equipment_slots` | `(world_id, character_id, equip_slot) PK`, `instance_id UNIQUE NOT NULL FK` |
| `pending_rewards` | `reward_id PK`, character FK, `item_id FK`, `quantity >= 1`, `instance_id` unique while unclaimed, `claimed_at` |
| `wallet_accounts` | `(world_id, character_id, currency_key) PK`, `available >= 0`, `reserved >= 0`, `economy_revision` |
| `wallet_transactions` | `tx_id PK`, `UNIQUE (operation_id, kind)`, `kind` lowercase key |
| `wallet_entries` | `entry_id PK`, `tx_id FK`, `account_kind`, `account_ref`, `delta_amount <> 0` (balanced sum per `tx_id` = 0) |
| `item_transactions` | `tx_id PK`, `operation_id`, `world_id`, `character_id`, `item_id`, `instance_id`, `delta_qty <> 0`, `reason` |
| `resource_reservations` | `reservation_id PK`, character FK, `kind`, `reserved_tokens >= 0`, `instance_id`, `state`, `expires_at` |
| `operation_receipts` | `operation_id PK`, `actor_id`, `operation_kind`, `payload_sha256`, `status`, `response_json` |
| `outbox_events` | `event_id PK`, `operation_id`, `topic`, `payload_json`, `status`, `attempts`, `next_attempt_at`, `processed_at` |

`wallet_transactions` uses `UNIQUE (operation_id, kind)` because one
operation may post several balanced transactions of different kinds: a
two-sided trade commit posts `trade_commit_a_to_b` and `trade_commit_b_to_a`
under one `operation_id`. A replay of either side is still rejected.

### 2.4 Tables in `1005-be-commerce-social-ops.sql`

| Table | Key columns and invariants |
| --- | --- |
| `npc_shop_stock` | `(world_id, shop_id, item_id) PK`, `remaining_stock` (`NULL` = unlimited, else `>= 0`), `price_revision` |
| `trade_sessions` | `trade_id PK`, `UNIQUE (world_id, trade_id)`, region FK, `char_a`/`char_b` FKs, `state`, `offer_revision >= 1`, `expires_at`, `char_a <> char_b` |
| `trade_offers` | `(trade_id, character_id) PK`, `(world_id, trade_id) FK`, character FK, `offered_tokens >= 0`, `offered_items_json` |
| `market_listings` | `listing_id PK`, `UNIQUE (world_id, listing_id)`, seller FK, `(item_id, category) FK` to `item_definitions` (`ON UPDATE CASCADE`), `quantity >= 1`, `total_price >= 1`, `status IN ('Active','Sold','Cancelled','Expired','Reclaimed')`, `expires_at` |
| `market_escrow` | `listing_id PK FK`, `item_id FK`, `quantity >= 1`, `instance_id` unique while `Held`, `state` |
| `market_transactions` | `market_tx_id PK`, `(world_id, listing_id) FK`, `listing_id UNIQUE`, buyer and seller FKs, `net_seller_amount = gross_price - fee_amount`, `operation_id UNIQUE` |
| `crafting_receipts` | `receipt_id PK`, `operation_id UNIQUE`, character FK, `recipe_id`, `output_item_id`, `output_qty`, `fee_paid` |
| `quest_progress` | `(world_id, character_id, quest_id) PK FK`, `status`, `progress_json` |
| `world_event_occurrences` | `(world_id, event_id, occurrence_id) PK`, `state`, `starts_at < ends_at`, `participants_json` |
| `world_event_claims` | `(world_id, event_id, occurrence_id, character_id) PK`, occurrence and character FKs, `operation_id UNIQUE` |
| `friends` | `(account_a, account_b) PK`, `account_a < account_b`, `requested_by` is one of the pair |
| `blocked_accounts` | `(blocker_id, blocked_id) PK`, `blocker_id <> blocked_id` |
| `parties` | `party_id PK`, `leader_id`, `member_ids_json`, `max_size 2..5` |
| `guilds` | `guild_id PK`, `UNIQUE (world_id, guild_id)`, unique `(world_id, lower(name))`, leader FK |
| `guild_members` | `(guild_id, character_id) PK`, `UNIQUE (world_id, character_id)` (one guild per character), guild and character FKs, `role` |
| `mail_messages` | `mail_id PK`, sender and recipient FKs, `attached_item_id FK`, `attached_instance_id` unique while unsettled, at most one of `claimed_at` / `refunded_at`, `expires_at` |
| `territories` | `(world_id, territory_id) PK`, region FK, `(world_id, owner_guild_id) FK`, `pvp_enabled`, `control_progress` |
| `territory_history` | `history_id PK`, `(world_id, territory_id) FK`; guild ids without FK so history outlives guilds |
| `region_ownership` | `(world_id, region_content_id) PK FK`, `owner_worker_id`, `owner_generation >= 1`, `state`, `lease_expires_at` |
| `world_checkpoints` | `checkpoint_id PK`, region and `region_ownership` FKs, `owner_generation`, `schema_version`, `snapshot_sha256`, `payload_bytes` |
| `deployment_journal` | `deployment_id PK`, `from_slot <> to_slot`, `phase`, at most one open entry |
| `content_revisions` | `revision PK`, `bundle_sha256`, `status`, at most one `Active` |
| `admin_audit_logs` | `audit_id PK`, `actor_role IN ('Moderator','Admin')`, `reason` of at least 3 characters, `operation_id UNIQUE`; triggers reject `UPDATE`, `DELETE` and `TRUNCATE` |

Trade tokens stay in `wallet_accounts.reserved` until commit and are never
modelled as escrow-pool rows. Enumerated text columns use the Rust variant
names (PascalCase).

### 2.4b Tables and columns in `1006-be-wiring-runtime.sql` (BE25 Decision 5)

| Object | Key columns and invariants |
| --- | --- |
| `operation_watermarks` | `actor_id PK`, `watermark_op_id uuid NOT NULL`, `updated_at` (per-actor 24 h `OperationId` expiry floor, `BE012-I04`) |
| `account_recovery_tokens` | `token_hash bytea PK` (32-byte SHA-256 only, zero plaintext), `account_id FK`, `expires_at > created_at`, `used_at` |
| `account_mutes` | `account_id PK FK`, `muted_until`, `reason` (`>= 3` chars), `updated_at` |
| `item_definitions.bind_policy` | `text NOT NULL DEFAULT 'None' CHECK (bind_policy IN ('None','BindOnPickup','BindOnEquip'))` |
| `idx_operation_receipts_actor_created` | Composite index `(actor_id, created_at)` accelerating watermark compaction |

### 2.5 Live-state uniqueness and indexes

An item instance may appear in history rows many times but in at most one
live holder. Plain `UNIQUE` is used only where a row exists solely while it
holds the instance (the three slot tables). Elsewhere a partial unique
index covers the live state:

| Holder | Partial unique index on the instance |
| --- | --- |
| `market_listings` | `WHERE status = 'Active'` |
| `market_escrow` | `WHERE state = 'Held'` |
| `mail_messages.attached_instance_id` | `WHERE claimed_at IS NULL AND refunded_at IS NULL` |
| `pending_rewards` | `WHERE claimed_at IS NULL` |
| `resource_reservations` | `WHERE state = 'Active' AND instance_id IS NOT NULL` |

Single-row invariants: `content_revisions` has a unique index on `status`
`WHERE status = 'Active'`; `deployment_journal` has a unique index on the
expression `phase IN ('Preflight', 'CandidateReady', 'HandingOff')` over
those open phases.

Search and sweeper indexes:

- `market_listings`, all `WHERE status = 'Active'`:
  `(world_id, item_id, total_price, created_at, listing_id)`,
  `(world_id, category, total_price, created_at, listing_id)`,
  `(world_id, total_price, created_at, listing_id)`,
  `(world_id, created_at DESC, listing_id)` and `(expires_at)`; plus
  `(world_id, seller_id, status)`.
- Expiry sweepers: `account_sessions (expires_at)`,
  `resource_reservations (expires_at) WHERE state = 'Active'`,
  `trade_sessions (expires_at)` over live states and
  `mail_messages (expires_at)` over unsettled mail.
- Lookups and referencing sides: `account_sessions (account_id)`,
  `friends (account_b)`, `blocked_accounts (blocked_id)`,
  `trade_sessions (world_id, char_a)` and `(world_id, char_b)` over live
  states, `territory_history (world_id, territory_id, recorded_at)`,
  `resource_reservations (instance_id)` and `(world_id, character_id)` while
  active, `item_instances (world_id, owner_character_id, location_kind)`.

### 2.6 Runtime grants

`tbg_origins_runtime` receives least privilege in the style of `0001`–`0003`.
No sequence is granted (identity columns need no sequence privilege) and
nothing is granted to `PUBLIC`.

| Access | Tables |
| --- | --- |
| `SELECT` only | `backend_schema_migrations`, `item_definitions`, `content_revisions` |
| `SELECT, INSERT` (append-only) | `wallet_transactions`, `wallet_entries`, `item_transactions`, `operation_receipts`, `market_transactions`, `crafting_receipts`, `world_event_claims`, `territory_history`, `world_checkpoints`, `admin_audit_logs` |
| `SELECT, INSERT, UPDATE, DELETE` | `inventory_slots`, `equipment_slots`, `storage_slots` (rows exist only while occupied) |
| `SELECT, INSERT` + column `UPDATE` | every other table, limited to the mutable state columns; `account_sessions`, `outbox_events` and `guild_members` also get `DELETE` for logout, pruning and kicks |

`accounts`: `INSERT (username, email, password_hash)` and `UPDATE` on every
mutable column except `role`. Promotions, catalog rows and content revisions
are written only by the migrator role through operator tooling.

## 3. Canonical Lock Order (Deadlock Prevention)

All multi-entity PostgreSQL transactions acquire row locks (`SELECT ... FOR
UPDATE`) in strictly ascending order:

1. `region_ownership` (by `(world_id, region_content_id)` if region-fenced)
2. `trade_sessions` / `market_listings` / `npc_shop_stock` (by resource UUID/key)
3. `wallet_accounts` sorted by ascending `character_id`
4. `inventory_slots` / `storage_slots` / `item_instances` sorted by ascending
   `(character_id, slot_index)` or `instance_id`
5. `operation_receipts` (inserted/verified under `operation_id` primary key)

`fenced_advance_region_owner` runs inside the caller's transaction with
`SET LOCAL lock_timeout = '1s'`, advances `owner_generation` by exactly one,
sets `state = 'Active'` and renews `lease_expires_at`. It returns `NotFound`
for a missing row and `StaleOwnerGeneration` for a generation mismatch.

## 4. Cutover Decisions & Implementation (BE25 F1 & F4 — Verified in PG Fixture)

All four owner cutover decisions are closed and implemented in `crates/tbg-world-backend/src/cutover.rs` (`tbg-backend-admin cutover --dry-run|--apply`) and `crates/tbg-world-server/src/persistence/{reward,checkpoint}.rs`:

1. **Currency source of truth (Decision 1).** `wallet_accounts` is authoritative. `cutover --apply` performs a one-time idempotent backfill from `character_balances` with balanced postings (`SUM(delta_amount) = 0`, `kind = 'preview_migration'`). When `wallet_accounts` is present, `tbg-world-server`'s reward path credits `wallet_accounts` in the same transaction as `reward_receipts`. `character_balances` stays frozen (no `DROP`). ADR-0036 makes the cutover explicit: `tbg-world-server migrate` backfills, reclassifies old vault escrow into `CharacterBank`, reconciles and only then sets `monetary_authority.state = 'ledger'`; every balance change goes through `pg_store::monetary` ([guide](../economy/TUPI-COINS.md)).
2. **Experience source of truth (Decision 2).** `character_progression.xp` is authoritative. `cutover --apply` copies `character_locations.experience` once, and `tbg-world-server`'s checkpoint path writes `character_progression.xp` when present. `migrations/0001–0003` remain untouched. Since ADR-0031 that value is the **starter mount's** experience; the game server keeps every mount's own value in `tbg_origins.mount_experience` (`migrations/0008`).
3. **Content-driven region registration (Decision 3).** `tbg-world-server` admits every region declared in `content/catalog.json` (kebab-case keys such as `capital`, `outer-forest`, `serra-dourada`), registering them in `tbg_origins.regions` on `migrate`/`rebind-catalog`. `cutover --apply` seeds `region_ownership` for every registered region (`worker-a`, gen `1`). Adding a new map requires only JSON + migrate/cutover, zero Rust code.
4. **Character ownership (Decision 4).** `DomainCommand::ClaimPreviewCharacter` (authenticated account + valid preview `dev_credential`, single-use, audited) links a preview character into `account_characters`. New characters are created solely via accounts; bots receive dedicated accounts via `--provision-bots`.

### Hosted monolith account bridge

Migration `0004-preview-accounts.sql` belongs to the monolithic world server migration ledger. It preserves every existing character, development credential, balance and location. Each verified mailbox or key identity in `preview_accounts` owns one existing-style character through the composite world/character foreign key. Enrollment creates its character, capital placement and wallet inside one transaction. Pending mailbox confirmations live in `preview_pending` until their 15-minute deadline. A key digest is reserved in `preview_key_history` for its full lifetime, including after revocation.

The current character appearance is a catalog identifier from `content/appearances.json`. The account's current hashed session binds preview gameplay entry and appearance edits to its own character. Login exchanges credentials for a fresh eight-hour session and replaces the prior session. The gateway/worker schema uses its own migration ledger.

Protocol v1.9 lets a linked player change appearance from the in-game roster. `SelectAppearance` carries a public catalog ordinal and the ordinary sequence/region epoch. The session supplies both credential and character. The region owner holds the last confirmed selection across transfers and respawns. It defers later intentions from that player until the database operation resolves, preserves normal FIFO receipts and limits changes to one per second with one in flight. Both mounted riders and characters on foot use the confirmed snapshot ordinal. Bit 7 of the appearance byte identifies a development character whose own client can use its local saved profile. The lower seven bits identify the same public catalog entry for observers.
