-- BE08-BE20 Expand-and-Contract Migration 0005:
-- NPC Shop Stock, Direct Player Trading, Global Marketplace & Escrow,
-- Crafting Receipts, Quests, Scheduled World Events, Social (Friends, Blocks,
-- Parties, Guilds, Escrow Mail), Experimental Territories, Region Ownership
-- Fencing, World Checkpoints, Rolling Deployment Journal, Content Revisions,
-- and Admin Audit Logs.

CREATE TABLE IF NOT EXISTS tbg_origins.npc_shop_stock (
    shop_id text COLLATE "C" NOT NULL,
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions(item_id),
    remaining_stock integer CHECK (remaining_stock IS NULL OR remaining_stock >= 0),
    price_revision integer NOT NULL DEFAULT 1 CHECK (price_revision >= 1),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (shop_id, item_id)
);

CREATE TABLE IF NOT EXISTS tbg_origins.trade_sessions (
    trade_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    region_id bigint NOT NULL,
    char_a bigint NOT NULL,
    char_b bigint NOT NULL,
    state text NOT NULL CHECK (state IN (
        'Requested', 'Active', 'LockedA', 'LockedB', 'BothLocked',
        'Committing', 'Completed', 'Cancelled', 'Expired'
    )),
    offer_revision bigint NOT NULL DEFAULT 1 CHECK (offer_revision >= 1),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK (char_a <> char_b)
);

CREATE TABLE IF NOT EXISTS tbg_origins.trade_offers (
    trade_id uuid NOT NULL REFERENCES tbg_origins.trade_sessions(trade_id),
    character_id bigint NOT NULL,
    offered_tokens bigint NOT NULL DEFAULT 0 CHECK (offered_tokens >= 0),
    offered_items_json jsonb NOT NULL DEFAULT '[]'::jsonb,
    confirmed_revision bigint,
    PRIMARY KEY (trade_id, character_id)
);

CREATE TABLE IF NOT EXISTS tbg_origins.market_listings (
    listing_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    seller_id bigint NOT NULL,
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions(item_id),
    quantity integer NOT NULL CHECK (quantity >= 1),
    instance_id uuid UNIQUE REFERENCES tbg_origins.item_instances(instance_id),
    unit_price bigint NOT NULL CHECK (unit_price >= 1),
    status text NOT NULL CHECK (status IN ('Active', 'Sold', 'Cancelled', 'Expired')),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK (instance_id IS NULL OR quantity = 1)
);
CREATE INDEX IF NOT EXISTS idx_market_listings_active_item_price
    ON tbg_origins.market_listings (world_id, item_id, unit_price, created_at)
    WHERE status = 'Active';

CREATE TABLE IF NOT EXISTS tbg_origins.market_escrow (
    listing_id uuid PRIMARY KEY REFERENCES tbg_origins.market_listings(listing_id),
    item_id text COLLATE "C" NOT NULL,
    quantity integer NOT NULL CHECK (quantity >= 1),
    instance_id uuid UNIQUE REFERENCES tbg_origins.item_instances(instance_id),
    state text NOT NULL CHECK (state IN ('Held', 'Transferred', 'Returned'))
);

CREATE TABLE IF NOT EXISTS tbg_origins.market_transactions (
    market_tx_id uuid PRIMARY KEY,
    listing_id uuid NOT NULL UNIQUE REFERENCES tbg_origins.market_listings(listing_id),
    buyer_id bigint NOT NULL,
    seller_id bigint NOT NULL,
    gross_price bigint NOT NULL CHECK (gross_price >= 1),
    fee_amount bigint NOT NULL CHECK (fee_amount >= 0 AND fee_amount <= gross_price),
    net_seller_amount bigint NOT NULL CHECK (net_seller_amount = gross_price - fee_amount),
    operation_id uuid NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK (buyer_id <> seller_id)
);

CREATE TABLE IF NOT EXISTS tbg_origins.crafting_receipts (
    receipt_id uuid PRIMARY KEY,
    operation_id uuid NOT NULL UNIQUE,
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    recipe_id text COLLATE "C" NOT NULL,
    output_item_id text COLLATE "C" NOT NULL,
    output_qty integer NOT NULL CHECK (output_qty >= 1),
    fee_paid bigint NOT NULL CHECK (fee_paid >= 0),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE IF NOT EXISTS tbg_origins.quest_progress (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    quest_id text COLLATE "C" NOT NULL,
    status text NOT NULL CHECK (status IN ('Active', 'Completed', 'RewardClaimed')),
    progress_json jsonb NOT NULL DEFAULT '{}'::jsonb,
    accepted_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    completed_at timestamptz,
    reward_claimed_at timestamptz,
    PRIMARY KEY (world_id, character_id, quest_id)
);

CREATE TABLE IF NOT EXISTS tbg_origins.world_event_occurrences (
    event_id text COLLATE "C" NOT NULL,
    occurrence_id bigint NOT NULL CHECK (occurrence_id >= 1),
    state text NOT NULL CHECK (state IN ('Scheduled', 'Active', 'Ended')),
    starts_at timestamptz NOT NULL,
    ends_at timestamptz NOT NULL,
    participants_json jsonb NOT NULL DEFAULT '{}'::jsonb,
    PRIMARY KEY (event_id, occurrence_id),
    CHECK (ends_at > starts_at)
);

CREATE TABLE IF NOT EXISTS tbg_origins.world_event_claims (
    event_id text COLLATE "C" NOT NULL,
    occurrence_id bigint NOT NULL,
    character_id bigint NOT NULL,
    operation_id uuid NOT NULL UNIQUE,
    claimed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (event_id, occurrence_id, character_id),
    FOREIGN KEY (event_id, occurrence_id)
        REFERENCES tbg_origins.world_event_occurrences(event_id, occurrence_id)
);

CREATE TABLE IF NOT EXISTS tbg_origins.friends (
    account_a bigint NOT NULL REFERENCES tbg_origins.accounts(account_id),
    account_b bigint NOT NULL REFERENCES tbg_origins.accounts(account_id),
    status text NOT NULL CHECK (status IN ('Pending', 'Accepted')),
    requested_by bigint NOT NULL REFERENCES tbg_origins.accounts(account_id),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (account_a, account_b),
    CHECK (account_a < account_b)
);

CREATE TABLE IF NOT EXISTS tbg_origins.blocked_accounts (
    blocker_id bigint NOT NULL REFERENCES tbg_origins.accounts(account_id),
    blocked_id bigint NOT NULL REFERENCES tbg_origins.accounts(account_id),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (blocker_id, blocked_id),
    CHECK (blocker_id <> blocked_id)
);

CREATE TABLE IF NOT EXISTS tbg_origins.parties (
    party_id uuid PRIMARY KEY,
    leader_id bigint NOT NULL,
    member_ids_json jsonb NOT NULL,
    max_size smallint NOT NULL DEFAULT 5 CHECK (max_size BETWEEN 2 AND 5),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE IF NOT EXISTS tbg_origins.guilds (
    guild_id uuid PRIMARY KEY,
    name text COLLATE "C" NOT NULL UNIQUE CHECK (length(name) BETWEEN 3 AND 32),
    leader_id bigint NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE IF NOT EXISTS tbg_origins.guild_members (
    guild_id uuid NOT NULL REFERENCES tbg_origins.guilds(guild_id),
    character_id bigint NOT NULL UNIQUE,
    role text NOT NULL CHECK (role IN ('Leader', 'Officer', 'Member')),
    joined_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (guild_id, character_id)
);

CREATE TABLE IF NOT EXISTS tbg_origins.mail_messages (
    mail_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    sender_id bigint NOT NULL,
    recipient_id bigint NOT NULL,
    subject text NOT NULL CHECK (length(subject) <= 80),
    body text NOT NULL CHECK (length(body) <= 1024),
    attached_tokens bigint NOT NULL DEFAULT 0 CHECK (attached_tokens >= 0),
    attached_item_id text COLLATE "C",
    attached_qty integer NOT NULL DEFAULT 0 CHECK (attached_qty >= 0),
    attached_instance_id uuid UNIQUE REFERENCES tbg_origins.item_instances(instance_id),
    claimed_at timestamptz,
    refunded_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL,
    CHECK (claimed_at IS NULL OR refunded_at IS NULL)
);
CREATE INDEX IF NOT EXISTS idx_mail_messages_recipient
    ON tbg_origins.mail_messages (world_id, recipient_id, created_at DESC);

CREATE TABLE IF NOT EXISTS tbg_origins.territories (
    territory_id text COLLATE "C" PRIMARY KEY,
    region_id text COLLATE "C" NOT NULL,
    owner_guild_id uuid REFERENCES tbg_origins.guilds(guild_id),
    pvp_enabled boolean NOT NULL DEFAULT false,
    control_progress integer NOT NULL DEFAULT 0 CHECK (control_progress >= 0),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE IF NOT EXISTS tbg_origins.territory_history (
    history_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    territory_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.territories(territory_id),
    previous_guild_id uuid,
    new_guild_id uuid,
    reason text NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE IF NOT EXISTS tbg_origins.region_ownership (
    world_id bigint NOT NULL,
    region_id text COLLATE "C" NOT NULL,
    owner_worker_id text NOT NULL,
    owner_generation bigint NOT NULL DEFAULT 1 CHECK (owner_generation >= 1),
    state text NOT NULL CHECK (state IN ('Active', 'Draining', 'Transferring', 'Fenced')),
    lease_expires_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, region_id)
);

CREATE TABLE IF NOT EXISTS tbg_origins.world_checkpoints (
    checkpoint_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    region_id text COLLATE "C" NOT NULL,
    owner_generation bigint NOT NULL CHECK (owner_generation >= 1),
    schema_version integer NOT NULL CHECK (schema_version >= 1),
    snapshot_sha256 bytea NOT NULL CHECK (octet_length(snapshot_sha256) = 32),
    payload_bytes bytea NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX IF NOT EXISTS idx_world_checkpoints_region_gen
    ON tbg_origins.world_checkpoints (world_id, region_id, owner_generation DESC);

CREATE TABLE IF NOT EXISTS tbg_origins.deployment_journal (
    deployment_id uuid PRIMARY KEY,
    from_slot text NOT NULL CHECK (from_slot IN ('A', 'B')),
    to_slot text NOT NULL CHECK (to_slot IN ('A', 'B')),
    phase text NOT NULL CHECK (phase IN (
        'Preflight', 'CandidateReady', 'HandingOff', 'Completed', 'Aborted', 'RolledBack'
    )),
    regions_json jsonb NOT NULL,
    started_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    completed_at timestamptz,
    CHECK (from_slot <> to_slot)
);

CREATE TABLE IF NOT EXISTS tbg_origins.content_revisions (
    revision integer PRIMARY KEY CHECK (revision >= 1),
    bundle_sha256 bytea NOT NULL CHECK (octet_length(bundle_sha256) = 32),
    status text NOT NULL CHECK (status IN ('Staged', 'Active', 'Superseded', 'RolledBack')),
    actor_id text NOT NULL,
    activated_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE IF NOT EXISTS tbg_origins.admin_audit_logs (
    audit_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    actor_id text NOT NULL,
    actor_role text NOT NULL CHECK (actor_role IN ('moderator', 'admin')),
    action text NOT NULL,
    target_ref text NOT NULL,
    reason text NOT NULL CHECK (length(trim(reason)) >= 3),
    operation_id uuid NOT NULL UNIQUE,
    before_json jsonb NOT NULL,
    after_json jsonb NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

GRANT SELECT, INSERT, UPDATE, DELETE ON
    tbg_origins.npc_shop_stock,
    tbg_origins.trade_sessions,
    tbg_origins.trade_offers,
    tbg_origins.market_listings,
    tbg_origins.market_escrow,
    tbg_origins.market_transactions,
    tbg_origins.crafting_receipts,
    tbg_origins.quest_progress,
    tbg_origins.world_event_occurrences,
    tbg_origins.world_event_claims,
    tbg_origins.friends,
    tbg_origins.blocked_accounts,
    tbg_origins.parties,
    tbg_origins.guilds,
    tbg_origins.guild_members,
    tbg_origins.mail_messages,
    tbg_origins.territories,
    tbg_origins.territory_history,
    tbg_origins.region_ownership,
    tbg_origins.world_checkpoints,
    tbg_origins.deployment_journal,
    tbg_origins.content_revisions,
    tbg_origins.admin_audit_logs
TO tbg_origins_runtime;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA tbg_origins TO tbg_origins_runtime;
