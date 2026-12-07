-- ADR-0057: Lawless Frontier Stage 1 — performance indexes, risk-tiered physical PvP loot bags,
-- disputable world events, mount commercial cargo and transport contracts, clans/alliances/parties,
-- and scoped chat moderation. Strictly additive and non-destructive.

-- 1. Performance indexes identified in the baseline audit (Section 19.6).
CREATE INDEX IF NOT EXISTS death_loot_winner_escrow
    ON tbg_origins.death_loot (world_id, winner_id)
    WHERE state = 'escrow';
CREATE INDEX IF NOT EXISTS idx_account_sessions_active
    ON tbg_origins.account_sessions (account_id)
    WHERE revoked_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_operation_receipts_created
    ON tbg_origins.operation_receipts (created_at);
CREATE INDEX IF NOT EXISTS idx_item_transactions_char_time
    ON tbg_origins.item_transactions (world_id, character_id, created_at);

-- 2. Risk-tiered physical PvP loot bags (extending existing ECO06 death_loot escrow).
ALTER TABLE tbg_origins.death_loot
    ADD COLUMN IF NOT EXISTS risk_tier text NOT NULL DEFAULT 'yellow'
        CHECK (risk_tier IN ('green', 'yellow', 'red')),
    ADD COLUMN IF NOT EXISTS region_id bigint NOT NULL DEFAULT 1,
    ADD COLUMN IF NOT EXISTS pos_x_cm integer NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS pos_z_cm integer NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS winner_priority_until timestamptz,
    ADD COLUMN IF NOT EXISTS expiry_policy text NOT NULL DEFAULT 'return_to_victim'
        CHECK (expiry_policy IN ('return_to_victim', 'destroy_on_expiry'));

ALTER TABLE tbg_origins.death_loot
    DROP CONSTRAINT IF EXISTS death_loot_state_check;
ALTER TABLE tbg_origins.death_loot
    ADD CONSTRAINT death_loot_state_check
    CHECK (state IN ('escrow', 'claimed', 'returned', 'destroyed'));

CREATE INDEX IF NOT EXISTS death_loot_region_escrow
    ON tbg_origins.death_loot (world_id, region_id, expires_at)
    WHERE state = 'escrow';

GRANT UPDATE, DELETE ON tbg_origins.death_loot_goods TO tbg_origins_runtime;

-- Common non-bound equipment instances held inside a Red Zone physical loot bag escrow.
CREATE TABLE IF NOT EXISTS tbg_origins.death_loot_instances (
    bag_entry_id bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    loot_id bigint NOT NULL REFERENCES tbg_origins.death_loot (loot_id),
    instance_id uuid PRIMARY KEY REFERENCES tbg_origins.item_instances (instance_id),
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions (item_id),
    durability integer NOT NULL CHECK (durability >= 0),
    max_durability integer NOT NULL CHECK (max_durability > 0),
    upgrade_level smallint NOT NULL DEFAULT 0 CHECK (upgrade_level >= 0)
);
CREATE INDEX IF NOT EXISTS idx_death_loot_instances_loot
    ON tbg_origins.death_loot_instances (loot_id);
GRANT SELECT, INSERT, DELETE ON tbg_origins.death_loot_instances TO tbg_origins_runtime;

-- 3. Authoritative disputable world events (extending existing 1005 world_event_* tables).
ALTER TABLE tbg_origins.world_event_occurrences
    ADD COLUMN IF NOT EXISTS event_kind text NOT NULL DEFAULT 'ancestral_treasure'
        CHECK (event_kind IN ('ancestral_treasure', 'ancestral_vein', 'world_boss')),
    ADD COLUMN IF NOT EXISTS region_id bigint NOT NULL DEFAULT 2,
    ADD COLUMN IF NOT EXISTS risk_tier text NOT NULL DEFAULT 'yellow'
        CHECK (risk_tier IN ('green', 'yellow', 'red')),
    ADD COLUMN IF NOT EXISTS pos_x_cm integer NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS pos_z_cm integer NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS remaining_stock integer NOT NULL DEFAULT 1
        CHECK (remaining_stock >= 0),
    ADD COLUMN IF NOT EXISTS max_stock integer NOT NULL DEFAULT 1
        CHECK (max_stock >= 1),
    ADD COLUMN IF NOT EXISTS budget_coins bigint NOT NULL DEFAULT 0
        CHECK (budget_coins >= 0),
    ADD COLUMN IF NOT EXISTS distributed_coins bigint NOT NULL DEFAULT 0
        CHECK (distributed_coins >= 0),
    ADD COLUMN IF NOT EXISTS winner_character_id bigint,
    ADD COLUMN IF NOT EXISTS state_version bigint NOT NULL DEFAULT 1;

ALTER TABLE tbg_origins.world_event_occurrences
    DROP CONSTRAINT IF EXISTS world_event_budget_cap_check;
ALTER TABLE tbg_origins.world_event_occurrences
    ADD CONSTRAINT world_event_budget_cap_check
    CHECK (distributed_coins <= budget_coins);

CREATE INDEX IF NOT EXISTS idx_world_event_occ_active
    ON tbg_origins.world_event_occurrences (world_id, state, ends_at);

GRANT SELECT, INSERT, UPDATE ON tbg_origins.world_event_occurrences TO tbg_origins_runtime;
GRANT SELECT, INSERT ON tbg_origins.world_event_claims TO tbg_origins_runtime;

-- 4. Commercial caravans: per-mount cargo storage and regional transport contracts.
CREATE TABLE IF NOT EXISTS tbg_origins.transport_contracts (
    contract_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    world_id bigint NOT NULL REFERENCES tbg_origins.worlds (world_id),
    carrier_character_id bigint NOT NULL,
    mount_instance_id bigint NOT NULL REFERENCES tbg_origins.mount_instances (instance_id),
    origin_service_id text COLLATE "C" NOT NULL,
    origin_region_id bigint NOT NULL,
    destination_service_id text COLLATE "C" NOT NULL,
    destination_region_id bigint NOT NULL,
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions (item_id),
    quantity integer NOT NULL CHECK (quantity > 0),
    reward_coins bigint NOT NULL CHECK (reward_coins >= 0),
    treasury_merchant_id text COLLATE "C" NOT NULL,
    risk_tier text NOT NULL DEFAULT 'yellow' CHECK (risk_tier IN ('green', 'yellow', 'red')),
    state text NOT NULL DEFAULT 'active'
        CHECK (state IN ('active', 'delivered', 'failed_stolen', 'expired', 'cancelled')),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    deadline_at timestamptz NOT NULL,
    settled_at timestamptz,
    receipt_tx_id uuid,
    FOREIGN KEY (world_id, carrier_character_id)
        REFERENCES tbg_origins.characters (world_id, character_id),
    CHECK ((state = 'active') = (settled_at IS NULL))
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_transport_contracts_one_active
    ON tbg_origins.transport_contracts (world_id, carrier_character_id)
    WHERE state = 'active';
CREATE INDEX IF NOT EXISTS idx_transport_contracts_deadline
    ON tbg_origins.transport_contracts (world_id, deadline_at)
    WHERE state = 'active';
GRANT SELECT, INSERT, UPDATE ON tbg_origins.transport_contracts TO tbg_origins_runtime;

CREATE TABLE IF NOT EXISTS tbg_origins.mount_cargo_items (
    world_id bigint NOT NULL REFERENCES tbg_origins.worlds (world_id),
    mount_instance_id bigint NOT NULL REFERENCES tbg_origins.mount_instances (instance_id),
    owner_character_id bigint NOT NULL,
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions (item_id),
    quantity integer NOT NULL CHECK (quantity > 0),
    origin_region_id bigint NOT NULL DEFAULT 1,
    risk_tier text NOT NULL DEFAULT 'green' CHECK (risk_tier IN ('green', 'yellow', 'red')),
    contract_id bigint REFERENCES tbg_origins.transport_contracts (contract_id),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, mount_instance_id, item_id),
    FOREIGN KEY (world_id, owner_character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);
CREATE INDEX IF NOT EXISTS idx_mount_cargo_owner
    ON tbg_origins.mount_cargo_items (world_id, owner_character_id);
GRANT SELECT, INSERT, UPDATE, DELETE ON tbg_origins.mount_cargo_items TO tbg_origins_runtime;

-- 5. Clans, invites, bilateral alliances, activity log, parties, and chat moderation.
ALTER TABLE tbg_origins.guilds
    ADD COLUMN IF NOT EXISTS numeric_id bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    ADD COLUMN IF NOT EXISTS tag text COLLATE "C" NOT NULL DEFAULT ''
        CHECK (length(tag) <= 5),
    ADD COLUMN IF NOT EXISTS emblem_id smallint NOT NULL DEFAULT 0
        CHECK (emblem_id >= 0),
    ADD COLUMN IF NOT EXISTS description text NOT NULL DEFAULT ''
        CHECK (length(description) <= 160),
    ADD COLUMN IF NOT EXISTS state text NOT NULL DEFAULT 'active'
        CHECK (state IN ('active', 'disbanded')),
    ADD COLUMN IF NOT EXISTS revision bigint NOT NULL DEFAULT 1;

CREATE UNIQUE INDEX IF NOT EXISTS guilds_world_tag_lower_key
    ON tbg_origins.guilds (world_id, lower(tag))
    WHERE tag <> '' AND state = 'active';

ALTER TABLE tbg_origins.guild_members
    DROP CONSTRAINT IF EXISTS guild_members_role_check;
ALTER TABLE tbg_origins.guild_members
    ADD CONSTRAINT guild_members_role_check
    CHECK (role IN ('Leader', 'Officer', 'Member', 'Recruit'));

CREATE TABLE IF NOT EXISTS tbg_origins.guild_invites (
    invite_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    world_id bigint NOT NULL REFERENCES tbg_origins.worlds (world_id),
    guild_id uuid NOT NULL,
    target_character_id bigint NOT NULL,
    inviter_character_id bigint NOT NULL,
    status text NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'accepted', 'declined', 'expired')),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL,
    FOREIGN KEY (world_id, guild_id) REFERENCES tbg_origins.guilds (world_id, guild_id),
    FOREIGN KEY (world_id, target_character_id)
        REFERENCES tbg_origins.characters (world_id, character_id),
    FOREIGN KEY (world_id, inviter_character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);
CREATE INDEX IF NOT EXISTS idx_guild_invites_target
    ON tbg_origins.guild_invites (world_id, target_character_id)
    WHERE status = 'pending';

CREATE TABLE IF NOT EXISTS tbg_origins.guild_alliances (
    alliance_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    world_id bigint NOT NULL REFERENCES tbg_origins.worlds (world_id),
    guild_a_id uuid NOT NULL,
    guild_b_id uuid NOT NULL,
    proposed_by_guild_id uuid NOT NULL,
    state text NOT NULL DEFAULT 'pending'
        CHECK (state IN ('pending', 'active', 'broken')),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK (guild_a_id < guild_b_id),
    CHECK (proposed_by_guild_id IN (guild_a_id, guild_b_id)),
    FOREIGN KEY (world_id, guild_a_id) REFERENCES tbg_origins.guilds (world_id, guild_id),
    FOREIGN KEY (world_id, guild_b_id) REFERENCES tbg_origins.guilds (world_id, guild_id)
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_guild_alliances_pair_open
    ON tbg_origins.guild_alliances (world_id, guild_a_id, guild_b_id)
    WHERE state IN ('pending', 'active');

CREATE TABLE IF NOT EXISTS tbg_origins.guild_activity_log (
    log_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    world_id bigint NOT NULL REFERENCES tbg_origins.worlds (world_id),
    guild_id uuid NOT NULL,
    actor_character_id bigint,
    event_type text COLLATE "C" NOT NULL,
    summary text NOT NULL CHECK (length(summary) <= 160),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (world_id, guild_id) REFERENCES tbg_origins.guilds (world_id, guild_id)
);
CREATE INDEX IF NOT EXISTS idx_guild_activity_log_guild
    ON tbg_origins.guild_activity_log (world_id, guild_id, log_id DESC);

ALTER TABLE tbg_origins.parties
    ADD COLUMN IF NOT EXISTS numeric_id bigint GENERATED ALWAYS AS IDENTITY UNIQUE;

CREATE TABLE IF NOT EXISTS tbg_origins.party_invites (
    invite_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    world_id bigint NOT NULL REFERENCES tbg_origins.worlds (world_id),
    party_id uuid NOT NULL REFERENCES tbg_origins.parties (party_id) ON DELETE CASCADE,
    target_character_id bigint NOT NULL,
    inviter_character_id bigint NOT NULL,
    status text NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'accepted', 'declined', 'expired')),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL,
    FOREIGN KEY (world_id, target_character_id)
        REFERENCES tbg_origins.characters (world_id, character_id),
    FOREIGN KEY (world_id, inviter_character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);
CREATE INDEX IF NOT EXISTS idx_party_invites_target
    ON tbg_origins.party_invites (world_id, target_character_id)
    WHERE status = 'pending';

CREATE TABLE IF NOT EXISTS tbg_origins.chat_reports (
    report_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    world_id bigint NOT NULL REFERENCES tbg_origins.worlds (world_id),
    reporter_character_id bigint NOT NULL,
    target_character_id bigint NOT NULL,
    channel text COLLATE "C" NOT NULL CHECK (channel IN ('local', 'clan', 'party')),
    message_excerpt text NOT NULL CHECK (length(message_excerpt) <= 240),
    reason text NOT NULL CHECK (length(reason) <= 120),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (world_id, reporter_character_id)
        REFERENCES tbg_origins.characters (world_id, character_id),
    FOREIGN KEY (world_id, target_character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

GRANT SELECT, INSERT, UPDATE, DELETE ON tbg_origins.guilds TO tbg_origins_runtime;
GRANT SELECT, INSERT, UPDATE, DELETE ON tbg_origins.guild_members TO tbg_origins_runtime;
GRANT SELECT, INSERT, UPDATE, DELETE ON tbg_origins.guild_invites TO tbg_origins_runtime;
GRANT SELECT, INSERT, UPDATE, DELETE ON tbg_origins.guild_alliances TO tbg_origins_runtime;
GRANT SELECT, INSERT ON tbg_origins.guild_activity_log TO tbg_origins_runtime;
GRANT SELECT, INSERT, UPDATE, DELETE ON tbg_origins.parties TO tbg_origins_runtime;
GRANT SELECT, INSERT, UPDATE, DELETE ON tbg_origins.party_invites TO tbg_origins_runtime;
GRANT SELECT, INSERT, DELETE ON tbg_origins.blocked_accounts TO tbg_origins_runtime;
GRANT SELECT ON tbg_origins.account_mutes TO tbg_origins_runtime;
GRANT SELECT, INSERT ON tbg_origins.chat_reports TO tbg_origins_runtime;
GRANT SELECT, INSERT, UPDATE ON tbg_origins.issuance_budgets TO tbg_origins_runtime;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA tbg_origins TO tbg_origins_runtime;
