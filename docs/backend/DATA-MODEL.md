# TBG Origins — Persistent Data Model (`BE00–BE23`)

PostgreSQL 19 (`tbg_origins` schema) is the authoritative persistent store.
All new schema objects follow Expand-and-Contract migrations so existing
`0001`–`0003` tables remain 100% compatible with `tbg-world-server`.

## 1. Existing Preview Tables (`migrations/0001`–`0003`, Preserved)

| Table | Purpose |
| --- | --- |
| `tbg_origins.schema_migrations` | Checksummed migration log (`1..3`) |
| `tbg_origins.catalog_mappings` | Active content catalog revision & SHA-256 bindings |
| `tbg_origins.characters` | Persistent character core identity (`character_id`, `world_id`, `account_id`, `region_id`, coordinates) |
| `tbg_origins.character_balances` | Preview `reward_token` balance (`CHECK (reward_tokens >= 0)`) |
| `tbg_origins.processed_rewards` | Idempotent kill reward deduplication `(world_id, region_run_id, spawn_ordinal)` |
| `tbg_origins.transfer_reservations` | Cross-region handoff reservations (`C017`) |
| `tbg_origins.world_region_checkpoints` | Preview region checkpoint blobs |

## 2. Backend Foundation Expand Migrations (`migrations/backend/0004`–`0005`)

Migration `0004-be-accounts-economy.sql` (Accounts, Progression, Items,
Inventory, Equipment, Storage, Ledger, Escrow, Receipts, Outbox):

| Table | Key Columns & Invariants |
| --- | --- |
| `accounts` | `account_id PK`, `username UNIQUE`, `password_hash` (Argon2id PHC), `role`, `status`, `session_generation >= 1`, `failed_login_count` |
| `account_sessions` | `session_id PK`, `account_id FK`, `token_hash UNIQUE`, `session_generation`, `expires_at`, `revoked_at` |
| `character_progression` | `character_id PK FK`, `level >= 1`, `xp >= 0`, `active_mount_id`, `respawn_region_id`, `updated_at` |
| `character_mounts` | `(character_id, mount_id) PK`, `species_id`, `evolution_stage`, `unlocked_at` |
| `item_definitions` | `item_id PK`, `category`, `stackable`, `max_stack >= 1`, `max_durability`, `catalog_revision` |
| `item_instances` | `instance_id PK`, `item_id FK`, `owner_character_id`, `location_kind`, `location_ref`, `durability >= 0`, `upgrade_level >= 0`, `bound` |
| `inventory_slots` | `(character_id, slot_index) PK`, `item_id`, `quantity >= 1`, `instance_id UNIQUE NULL`, `reserved_qty >= 0`, `CHECK (reserved_qty <= quantity)` |
| `equipment_slots` | `(character_id, equip_slot) PK`, `instance_id UNIQUE NOT NULL FK` |
| `storage_slots` | `(character_id, slot_index) PK`, `item_id`, `quantity >= 1`, `instance_id UNIQUE NULL` |
| `pending_rewards` | `reward_id PK`, `character_id FK`, `source_operation_id`, `item_id`, `quantity >= 1`, `instance_id UNIQUE NULL`, `claimed_at` |
| `wallet_accounts` | `character_id PK FK`, `available >= 0`, `reserved >= 0`, `updated_at` |
| `wallet_transactions` | `tx_id PK`, `operation_id UNIQUE`, `kind`, `created_at` |
| `wallet_entries` | `entry_id PK`, `tx_id FK`, `account_kind`, `account_ref`, `delta_amount != 0` (balanced sum per `tx_id` = 0) |
| `item_transactions` | `tx_id PK`, `operation_id`, `character_id`, `item_id`, `instance_id`, `delta_qty`, `reason`, `created_at` |
| `resource_reservations` | `reservation_id PK`, `character_id`, `kind`, `amount >= 0`, `instance_id`, `state`, `expires_at` |
| `operation_receipts` | `operation_id PK`, `actor_id`, `operation_kind`, `payload_sha256`, `status`, `response_json`, `created_at` |
| `outbox_events` | `event_id PK`, `operation_id`, `topic`, `payload_json`, `status`, `attempts`, `next_attempt_at`, `processed_at` |

Migration `0005-be-commerce-social-ops.sql` (Shops, Trade, Marketplace,
Crafting, Quests, World Events, Social, Mail, Territories, Fencing, Checkpoints,
Deploy Journal, Content Revisions, Admin Audit):

| Table | Key Columns & Invariants |
| --- | --- |
| `npc_shop_stock` | `(shop_id, item_id) PK`, `remaining_stock` (`NULL` = unlimited, else `>= 0`), `price_revision` |
| `trade_sessions` | `trade_id PK`, `char_a`, `char_b`, `region_id`, `state`, `offer_revision >= 1`, `expires_at`, `CHECK (char_a <> char_b)` |
| `trade_offers` | `(trade_id, character_id) PK`, `offered_tokens >= 0`, `offered_items_json` |
| `market_listings` | `listing_id PK`, `seller_id`, `item_id`, `quantity >= 1`, `instance_id UNIQUE NULL`, `unit_price >= 1`, `status`, `expires_at` |
| `market_escrow` | `listing_id PK FK`, `item_id`, `quantity >= 1`, `instance_id UNIQUE NULL`, `state` |
| `market_transactions` | `market_tx_id PK`, `listing_id FK`, `buyer_id`, `seller_id`, `gross_price`, `fee_amount`, `net_seller_amount`, `operation_id UNIQUE` |
| `crafting_receipts` | `receipt_id PK`, `operation_id UNIQUE`, `character_id`, `recipe_id`, `output_item_id`, `output_qty`, `fee_paid` |
| `quest_progress` | `(character_id, quest_id) PK`, `status`, `progress_json`, `completed_at`, `reward_claimed_at` |
| `world_event_occurrences` | `(event_id, occurrence_id) PK`, `state`, `starts_at`, `ends_at`, `participants_json` |
| `world_event_claims` | `(event_id, occurrence_id, character_id) PK`, `operation_id UNIQUE`, `claimed_at` |
| `friends` | `(account_a, account_b) PK`, `status`, `CHECK (account_a < account_b)` |
| `blocked_accounts` | `(blocker_id, blocked_id) PK`, `CHECK (blocker_id <> blocked_id)` |
| `parties` | `party_id PK`, `leader_id`, `member_ids_json`, `max_size <= 5` |
| `guilds` / `guild_members` | `guild_id PK`, `name UNIQUE`, `leader_id`; `(guild_id, character_id) PK`, `role` |
| `mail_messages` | `mail_id PK`, `sender_id`, `recipient_id`, `subject`, `body`, `attached_tokens >= 0`, `attached_instance_id`, `attached_item_id`, `attached_qty >= 0`, `claimed_at`, `expires_at` |
| `territories` / `territory_history` | `territory_id PK`, `owner_guild_id`, `pvp_enabled BOOLEAN DEFAULT FALSE`; immutable transition log |
| `region_ownership` | `region_id PK`, `owner_worker_id`, `owner_generation >= 1`, `lease_expires_at`, `state` |
| `world_checkpoints` | `checkpoint_id PK`, `region_id`, `owner_generation`, `schema_version`, `snapshot_sha256`, `payload_bytes` |
| `deployment_journal` | `deployment_id PK`, `from_slot`, `to_slot`, `phase`, `regions_json`, `started_at`, `updated_at`, `completed_at` |
| `content_revisions` | `revision PK`, `bundle_sha256`, `status`, `activated_at`, `actor_id` |
| `admin_audit_logs` | `audit_id PK`, `actor_id`, `actor_role`, `action`, `target_ref`, `reason`, `operation_id`, `before_json`, `after_json`, `created_at` |

## 3. Canonical Lock Order (Deadlock Prevention)

All multi-entity PostgreSQL transactions acquire row locks (`SELECT ... FOR
UPDATE`) in strictly ascending order:

1. `region_ownership` (by `region_id` if region-fenced)
2. `trade_sessions` / `market_listings` / `npc_shop_stock` (by resource UUID/key)
3. `wallet_accounts` sorted by ascending `character_id`
4. `inventory_slots` / `storage_slots` / `item_instances` sorted by ascending
   `(character_id, slot_index)` or `instance_id`
5. `operation_receipts` (inserted/verified under `operation_id` primary key)
