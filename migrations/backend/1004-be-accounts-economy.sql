-- Backend schema 1004 (BE02-BE07): accounts, sessions, progression, mounts,
-- items, inventory, equipment, storage, pending rewards, double-entry wallet
-- ledger, reservations, idempotent operation receipts and transactional outbox.
--
-- Requires the tbg-world-server schema at versions 1..3
-- (tbg_origins.schema_migrations, migrations/0001-0003). Backend versions
-- start at 1004 so they can never be confused with server versions; they are
-- recorded only in tbg_origins.backend_schema_migrations, and no 0001-0003
-- object or checksum changes. The backend migrator applies this file once,
-- in one transaction, and compares its checksum on every later run, so every
-- statement is a plain CREATE.

CREATE TABLE tbg_origins.backend_schema_migrations (
    version integer PRIMARY KEY CHECK (version >= 1004),
    checksum bytea NOT NULL CHECK (octet_length(checksum) = 32),
    applied_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE tbg_origins.accounts (
    account_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY CHECK (account_id > 0),
    username text COLLATE "C" NOT NULL CHECK (username ~ '^[a-zA-Z0-9_.-]{3,32}$'),
    email text COLLATE "C" CHECK (length(email) <= 254),
    password_hash text NOT NULL CHECK (password_hash LIKE '$argon2id$%'),
    -- Values are the Rust `AccountRole` / `AccountStatus` variant names.
    role text NOT NULL DEFAULT 'Player' CHECK (role IN ('Player', 'Moderator', 'Admin')),
    status text NOT NULL DEFAULT 'Active' CHECK (status IN ('Active', 'Suspended')),
    suspension_reason text,
    session_generation bigint NOT NULL DEFAULT 1 CHECK (session_generation >= 1),
    failed_login_count integer NOT NULL DEFAULT 0 CHECK (failed_login_count >= 0),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
-- Registration and login treat usernames and emails case-insensitively.
CREATE UNIQUE INDEX accounts_username_lower_key
    ON tbg_origins.accounts (lower(username));
CREATE UNIQUE INDEX accounts_email_lower_key
    ON tbg_origins.accounts (lower(email));

CREATE TABLE tbg_origins.account_sessions (
    session_id uuid PRIMARY KEY,
    account_id bigint NOT NULL REFERENCES tbg_origins.accounts (account_id),
    token_hash bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    refresh_token_hash bytea NOT NULL UNIQUE CHECK (octet_length(refresh_token_hash) = 32),
    session_generation bigint NOT NULL CHECK (session_generation >= 1),
    -- Refresh rotation keeps the chain start, bounding a chain's total lifetime.
    chain_started_at timestamptz NOT NULL,
    issued_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    CHECK (expires_at > issued_at),
    CHECK (revoked_at IS NULL OR revoked_at >= issued_at)
);
CREATE INDEX idx_account_sessions_account
    ON tbg_origins.account_sessions (account_id);
CREATE INDEX idx_account_sessions_expires
    ON tbg_origins.account_sessions (expires_at);

CREATE TABLE tbg_origins.account_characters (
    account_id bigint NOT NULL REFERENCES tbg_origins.accounts (account_id),
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    display_name text COLLATE "C" NOT NULL CHECK (display_name ~ '^[a-zA-Z0-9 _-]{3,24}$'),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);
CREATE INDEX idx_account_characters_account
    ON tbg_origins.account_characters (account_id);

-- Regions are addressed by their content key everywhere in the backend
-- (Rust stores `respawn_region_id: String`), so the FK targets the
-- UNIQUE (world_id, region_content_id) from 0001, not the numeric region_id.
CREATE TABLE tbg_origins.character_progression (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    level integer NOT NULL DEFAULT 1 CHECK (level >= 1 AND level <= 100),
    xp bigint NOT NULL DEFAULT 0 CHECK (xp >= 0),
    active_mount_id text COLLATE "C" NOT NULL,
    respawn_region_content_id text COLLATE "C" NOT NULL,
    inventory_capacity smallint NOT NULL DEFAULT 30 CHECK (inventory_capacity BETWEEN 10 AND 60),
    storage_capacity smallint NOT NULL DEFAULT 60 CHECK (storage_capacity BETWEEN 20 AND 120),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id),
    FOREIGN KEY (world_id, respawn_region_content_id)
        REFERENCES tbg_origins.regions (world_id, region_content_id)
);

CREATE TABLE tbg_origins.character_mounts (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    mount_id text COLLATE "C" NOT NULL CHECK (mount_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    species_id text COLLATE "C" NOT NULL CHECK (species_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    evolution_stage smallint NOT NULL DEFAULT 0 CHECK (evolution_stage BETWEEN 0 AND 5),
    mount_xp bigint NOT NULL DEFAULT 0 CHECK (mount_xp >= 0),
    unlocked_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, mount_id),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

CREATE TABLE tbg_origins.item_definitions (
    item_id text COLLATE "C" PRIMARY KEY CHECK (item_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    category text COLLATE "C" NOT NULL CHECK (category IN (
        'Resource', 'Consumable', 'Equipment', 'Weapon',
        'MountGear', 'QuestItem', 'CurrencyItem', 'RareCollectible'
    )),
    stackable boolean NOT NULL,
    max_stack integer NOT NULL CHECK (max_stack >= 1),
    max_durability integer NOT NULL DEFAULT 0 CHECK (max_durability >= 0),
    catalog_revision integer NOT NULL CHECK (catalog_revision >= 1),
    -- Lets market_listings keep its denormalized category consistent by FK.
    UNIQUE (item_id, category),
    CHECK ((stackable AND max_stack >= 1) OR (NOT stackable AND max_stack = 1))
);

CREATE TABLE tbg_origins.item_instances (
    instance_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions (item_id),
    owner_character_id bigint,
    location_kind text NOT NULL CHECK (location_kind IN (
        'Inventory', 'Equipment', 'Storage', 'TradeEscrow',
        'MarketEscrow', 'MailEscrow', 'PendingReward', 'Destroyed'
    )),
    location_ref text NOT NULL,
    durability integer NOT NULL DEFAULT 0 CHECK (durability >= 0),
    max_durability integer NOT NULL DEFAULT 0 CHECK (max_durability >= 0 AND durability <= max_durability),
    upgrade_level smallint NOT NULL DEFAULT 0 CHECK (upgrade_level BETWEEN 0 AND 15),
    bound boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (world_id, owner_character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);
CREATE INDEX idx_item_instances_owner
    ON tbg_origins.item_instances (world_id, owner_character_id, location_kind);

-- Slot rows exist only while an instance occupies the slot, so a plain
-- UNIQUE instance_id is the live-state invariant for these three tables.
CREATE TABLE tbg_origins.inventory_slots (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    slot_index smallint NOT NULL CHECK (slot_index >= 0 AND slot_index < 60),
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions (item_id),
    quantity integer NOT NULL CHECK (quantity >= 1),
    reserved_qty integer NOT NULL DEFAULT 0 CHECK (reserved_qty >= 0 AND reserved_qty <= quantity),
    instance_id uuid UNIQUE REFERENCES tbg_origins.item_instances (instance_id),
    PRIMARY KEY (world_id, character_id, slot_index),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id),
    CHECK (instance_id IS NULL OR quantity = 1)
);

CREATE TABLE tbg_origins.equipment_slots (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    equip_slot text NOT NULL CHECK (equip_slot IN (
        'Weapon', 'Head', 'Chest', 'Legs', 'Hands',
        'Feet', 'Accessory1', 'Accessory2', 'MountSaddle', 'MountArmor'
    )),
    instance_id uuid NOT NULL UNIQUE REFERENCES tbg_origins.item_instances (instance_id),
    PRIMARY KEY (world_id, character_id, equip_slot),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

CREATE TABLE tbg_origins.storage_slots (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    slot_index smallint NOT NULL CHECK (slot_index >= 0 AND slot_index < 120),
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions (item_id),
    quantity integer NOT NULL CHECK (quantity >= 1),
    instance_id uuid UNIQUE REFERENCES tbg_origins.item_instances (instance_id),
    PRIMARY KEY (world_id, character_id, slot_index),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id),
    CHECK (instance_id IS NULL OR quantity = 1)
);

CREATE TABLE tbg_origins.pending_rewards (
    reward_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    source_operation_id uuid NOT NULL,
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions (item_id),
    quantity integer NOT NULL CHECK (quantity >= 1),
    instance_id uuid REFERENCES tbg_origins.item_instances (instance_id),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    claimed_at timestamptz,
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id),
    CHECK (instance_id IS NULL OR quantity = 1)
);
CREATE INDEX idx_pending_rewards_unclaimed
    ON tbg_origins.pending_rewards (world_id, character_id)
    WHERE claimed_at IS NULL;
-- Claimed rows keep their history; only an unclaimed reward holds the instance.
CREATE UNIQUE INDEX pending_rewards_unclaimed_instance_key
    ON tbg_origins.pending_rewards (instance_id)
    WHERE claimed_at IS NULL;

CREATE TABLE tbg_origins.wallet_accounts (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    currency_key text NOT NULL DEFAULT 'reward_token' CHECK (currency_key = 'reward_token'),
    available bigint NOT NULL DEFAULT 0 CHECK (available >= 0),
    reserved bigint NOT NULL DEFAULT 0 CHECK (reserved >= 0),
    economy_revision bigint NOT NULL DEFAULT 1 CHECK (economy_revision >= 1),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, currency_key),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

-- One operation may post several balanced transactions of different kinds:
-- a two-sided trade commit posts `trade_commit_a_to_b` and
-- `trade_commit_b_to_a` under one operation_id (src/ledger.rs, src/engine.rs).
-- UNIQUE (operation_id, kind) still rejects a replayed posting of either side.
CREATE TABLE tbg_origins.wallet_transactions (
    tx_id uuid PRIMARY KEY,
    operation_id uuid NOT NULL,
    kind text COLLATE "C" NOT NULL CHECK (kind ~ '^[a-z][a-z0-9_]{0,63}$'),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (operation_id, kind)
);

CREATE TABLE tbg_origins.wallet_entries (
    entry_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    tx_id uuid NOT NULL REFERENCES tbg_origins.wallet_transactions (tx_id),
    account_kind text NOT NULL CHECK (account_kind IN (
        'Character', 'SystemMint', 'SystemBurn', 'SystemFeeSink', 'EscrowPool'
    )),
    account_ref text NOT NULL,
    delta_amount bigint NOT NULL CHECK (delta_amount <> 0)
);
CREATE INDEX idx_wallet_entries_tx ON tbg_origins.wallet_entries (tx_id);
CREATE INDEX idx_wallet_entries_account ON tbg_origins.wallet_entries (account_kind, account_ref);

CREATE TABLE tbg_origins.item_transactions (
    tx_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    operation_id uuid NOT NULL,
    world_id bigint NOT NULL,
    character_id bigint,
    item_id text COLLATE "C" NOT NULL,
    instance_id uuid,
    delta_qty integer NOT NULL CHECK (delta_qty <> 0),
    reason text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX idx_item_transactions_op ON tbg_origins.item_transactions (operation_id);

CREATE TABLE tbg_origins.resource_reservations (
    reservation_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    kind text NOT NULL CHECK (kind IN ('Trade', 'Market', 'Mail', 'Craft', 'Consumable')),
    reserved_tokens bigint NOT NULL DEFAULT 0 CHECK (reserved_tokens >= 0),
    instance_id uuid REFERENCES tbg_origins.item_instances (instance_id),
    state text NOT NULL CHECK (state IN ('Active', 'Captured', 'Released', 'Expired')),
    expires_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);
-- An instance can back at most one live reservation; settled rows are history.
CREATE UNIQUE INDEX resource_reservations_active_instance_key
    ON tbg_origins.resource_reservations (instance_id)
    WHERE state = 'Active' AND instance_id IS NOT NULL;
CREATE INDEX idx_resource_reservations_instance
    ON tbg_origins.resource_reservations (instance_id)
    WHERE instance_id IS NOT NULL;
CREATE INDEX idx_resource_reservations_character_active
    ON tbg_origins.resource_reservations (world_id, character_id)
    WHERE state = 'Active';
CREATE INDEX idx_resource_reservations_expiry
    ON tbg_origins.resource_reservations (expires_at)
    WHERE state = 'Active';

CREATE TABLE tbg_origins.operation_receipts (
    operation_id uuid PRIMARY KEY,
    actor_id text NOT NULL,
    operation_kind text NOT NULL,
    payload_sha256 bytea NOT NULL CHECK (octet_length(payload_sha256) = 32),
    status text NOT NULL CHECK (status IN ('Committed', 'Rejected')),
    response_json jsonb NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE tbg_origins.outbox_events (
    event_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    operation_id uuid NOT NULL,
    topic text NOT NULL,
    payload_json jsonb NOT NULL,
    status text NOT NULL DEFAULT 'Pending' CHECK (status IN ('Pending', 'Processed', 'DeadLetter')),
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    next_attempt_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    processed_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX idx_outbox_events_pending
    ON tbg_origins.outbox_events (next_attempt_at)
    WHERE status = 'Pending';

-- Least privilege for the runtime role, in the style of 0001-0003. Identity
-- columns need no sequence privilege, so no sequence is granted. Nothing is
-- granted to PUBLIC. Role changes, catalog rows and the migration ledger are
-- written only by the migrator role.
GRANT SELECT ON tbg_origins.backend_schema_migrations, tbg_origins.item_definitions
    TO tbg_origins_runtime;

GRANT SELECT ON tbg_origins.accounts TO tbg_origins_runtime;
GRANT INSERT (username, email, password_hash) ON tbg_origins.accounts TO tbg_origins_runtime;
GRANT UPDATE (
    email, password_hash, status, suspension_reason, session_generation,
    failed_login_count, updated_at
) ON tbg_origins.accounts TO tbg_origins_runtime;

GRANT SELECT, INSERT, DELETE ON tbg_origins.account_sessions TO tbg_origins_runtime;
GRANT UPDATE (revoked_at) ON tbg_origins.account_sessions TO tbg_origins_runtime;

GRANT SELECT, INSERT ON tbg_origins.account_characters, tbg_origins.character_progression,
    tbg_origins.character_mounts, tbg_origins.item_instances, tbg_origins.pending_rewards,
    tbg_origins.wallet_accounts, tbg_origins.resource_reservations
    TO tbg_origins_runtime;
GRANT UPDATE (
    level, xp, active_mount_id, respawn_region_content_id,
    inventory_capacity, storage_capacity, updated_at
) ON tbg_origins.character_progression TO tbg_origins_runtime;
GRANT UPDATE (evolution_stage, mount_xp) ON tbg_origins.character_mounts TO tbg_origins_runtime;
GRANT UPDATE (
    owner_character_id, location_kind, location_ref, durability,
    upgrade_level, bound, updated_at
) ON tbg_origins.item_instances TO tbg_origins_runtime;
GRANT UPDATE (claimed_at) ON tbg_origins.pending_rewards TO tbg_origins_runtime;
GRANT UPDATE (available, reserved, economy_revision, updated_at)
    ON tbg_origins.wallet_accounts TO tbg_origins_runtime;
GRANT UPDATE (state) ON tbg_origins.resource_reservations TO tbg_origins_runtime;

-- Slot rows are live placement state: they come and go with their contents.
GRANT SELECT, INSERT, UPDATE, DELETE ON tbg_origins.inventory_slots,
    tbg_origins.equipment_slots, tbg_origins.storage_slots TO tbg_origins_runtime;

-- Append-only ledgers and receipts.
GRANT SELECT, INSERT ON tbg_origins.wallet_transactions, tbg_origins.wallet_entries,
    tbg_origins.item_transactions, tbg_origins.operation_receipts TO tbg_origins_runtime;

-- The relay marks delivery and prunes processed events.
GRANT SELECT, INSERT, DELETE ON tbg_origins.outbox_events TO tbg_origins_runtime;
GRANT UPDATE (status, attempts, next_attempt_at, processed_at)
    ON tbg_origins.outbox_events TO tbg_origins_runtime;
