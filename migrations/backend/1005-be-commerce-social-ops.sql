-- Backend schema 1005 (BE08-BE22): NPC shop stock, direct player trading,
-- global marketplace and escrow, crafting receipts, quests, scheduled world
-- events, social (friends, blocks, parties, guilds, escrow mail),
-- experimental territories, region ownership fencing, world checkpoints,
-- rolling deployment journal, content revisions and admin audit logs.
--
-- Requires backend schema 1004 and, through it, server schema versions 1..3.
-- Regions are addressed by their content key (`region_content_id`), the
-- identity the Rust domain uses, and every region-scoped table references
-- the UNIQUE (world_id, region_content_id) of tbg_origins.regions (0001).
-- Applied once in one transaction and checksum-verified afterwards, so every
-- statement is a plain CREATE.

-- Limited stock is per world because each world runs its own engine.
CREATE TABLE tbg_origins.npc_shop_stock (
    world_id bigint NOT NULL REFERENCES tbg_origins.worlds (world_id),
    shop_id text COLLATE "C" NOT NULL,
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions (item_id),
    remaining_stock integer CHECK (remaining_stock IS NULL OR remaining_stock >= 0),
    price_revision integer NOT NULL DEFAULT 1 CHECK (price_revision >= 1),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, shop_id, item_id)
);

-- Trade tokens stay in wallet_accounts.reserved until commit; no pool rows.
CREATE TABLE tbg_origins.trade_sessions (
    trade_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    region_content_id text COLLATE "C" NOT NULL,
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
    UNIQUE (world_id, trade_id),
    FOREIGN KEY (world_id, region_content_id)
        REFERENCES tbg_origins.regions (world_id, region_content_id),
    FOREIGN KEY (world_id, char_a) REFERENCES tbg_origins.characters (world_id, character_id),
    FOREIGN KEY (world_id, char_b) REFERENCES tbg_origins.characters (world_id, character_id),
    CHECK (char_a <> char_b)
);
CREATE INDEX idx_trade_sessions_char_a_live
    ON tbg_origins.trade_sessions (world_id, char_a)
    WHERE state NOT IN ('Completed', 'Cancelled', 'Expired');
CREATE INDEX idx_trade_sessions_char_b_live
    ON tbg_origins.trade_sessions (world_id, char_b)
    WHERE state NOT IN ('Completed', 'Cancelled', 'Expired');
CREATE INDEX idx_trade_sessions_expiry
    ON tbg_origins.trade_sessions (expires_at)
    WHERE state NOT IN ('Completed', 'Cancelled', 'Expired');

CREATE TABLE tbg_origins.trade_offers (
    trade_id uuid NOT NULL,
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    offered_tokens bigint NOT NULL DEFAULT 0 CHECK (offered_tokens >= 0),
    offered_items_json jsonb NOT NULL DEFAULT '[]'::jsonb,
    confirmed_revision bigint CHECK (confirmed_revision >= 1),
    PRIMARY KEY (trade_id, character_id),
    FOREIGN KEY (world_id, trade_id) REFERENCES tbg_origins.trade_sessions (world_id, trade_id),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

-- Rust stores the price of the whole listing (`MarketListing::total_price`).
-- `category` is denormalized for search and kept equal to the catalog by FK.
CREATE TABLE tbg_origins.market_listings (
    listing_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    seller_id bigint NOT NULL,
    item_id text COLLATE "C" NOT NULL,
    category text COLLATE "C" NOT NULL,
    quantity integer NOT NULL CHECK (quantity >= 1),
    instance_id uuid REFERENCES tbg_origins.item_instances (instance_id),
    total_price bigint NOT NULL CHECK (total_price >= 1),
    status text NOT NULL CHECK (status IN ('Active', 'Sold', 'Cancelled', 'Expired', 'Reclaimed')),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (world_id, listing_id),
    FOREIGN KEY (world_id, seller_id) REFERENCES tbg_origins.characters (world_id, character_id),
    FOREIGN KEY (item_id, category)
        REFERENCES tbg_origins.item_definitions (item_id, category) ON UPDATE CASCADE,
    CHECK (instance_id IS NULL OR quantity = 1)
);
-- Only an Active listing holds its instance; terminal rows are history.
CREATE UNIQUE INDEX market_listings_active_instance_key
    ON tbg_origins.market_listings (instance_id)
    WHERE status = 'Active';
-- Search: filter by item, category or nothing, then sort by price or recency.
-- listing_id is the stable tiebreaker for keyset pagination.
CREATE INDEX idx_market_listings_active_item_price
    ON tbg_origins.market_listings (world_id, item_id, total_price, created_at, listing_id)
    WHERE status = 'Active';
CREATE INDEX idx_market_listings_active_category_price
    ON tbg_origins.market_listings (world_id, category, total_price, created_at, listing_id)
    WHERE status = 'Active';
CREATE INDEX idx_market_listings_active_price
    ON tbg_origins.market_listings (world_id, total_price, created_at, listing_id)
    WHERE status = 'Active';
CREATE INDEX idx_market_listings_active_newest
    ON tbg_origins.market_listings (world_id, created_at DESC, listing_id)
    WHERE status = 'Active';
CREATE INDEX idx_market_listings_expiry
    ON tbg_origins.market_listings (expires_at)
    WHERE status = 'Active';
CREATE INDEX idx_market_listings_seller
    ON tbg_origins.market_listings (world_id, seller_id, status);

CREATE TABLE tbg_origins.market_escrow (
    listing_id uuid PRIMARY KEY REFERENCES tbg_origins.market_listings (listing_id),
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions (item_id),
    quantity integer NOT NULL CHECK (quantity >= 1),
    instance_id uuid REFERENCES tbg_origins.item_instances (instance_id),
    state text NOT NULL CHECK (state IN ('Held', 'Transferred', 'Returned')),
    CHECK (instance_id IS NULL OR quantity = 1)
);
CREATE UNIQUE INDEX market_escrow_held_instance_key
    ON tbg_origins.market_escrow (instance_id)
    WHERE state = 'Held';

CREATE TABLE tbg_origins.market_transactions (
    market_tx_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    listing_id uuid NOT NULL UNIQUE,
    buyer_id bigint NOT NULL,
    seller_id bigint NOT NULL,
    gross_price bigint NOT NULL CHECK (gross_price >= 1),
    fee_amount bigint NOT NULL CHECK (fee_amount >= 0 AND fee_amount <= gross_price),
    net_seller_amount bigint NOT NULL CHECK (net_seller_amount = gross_price - fee_amount),
    operation_id uuid NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (world_id, listing_id)
        REFERENCES tbg_origins.market_listings (world_id, listing_id),
    FOREIGN KEY (world_id, buyer_id) REFERENCES tbg_origins.characters (world_id, character_id),
    FOREIGN KEY (world_id, seller_id) REFERENCES tbg_origins.characters (world_id, character_id),
    CHECK (buyer_id <> seller_id)
);

CREATE TABLE tbg_origins.crafting_receipts (
    receipt_id uuid PRIMARY KEY,
    operation_id uuid NOT NULL UNIQUE,
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    recipe_id text COLLATE "C" NOT NULL,
    output_item_id text COLLATE "C" NOT NULL,
    output_qty integer NOT NULL CHECK (output_qty >= 1),
    fee_paid bigint NOT NULL CHECK (fee_paid >= 0),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

CREATE TABLE tbg_origins.quest_progress (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    quest_id text COLLATE "C" NOT NULL,
    status text NOT NULL CHECK (status IN ('Active', 'Completed', 'RewardClaimed')),
    progress_json jsonb NOT NULL DEFAULT '{}'::jsonb,
    accepted_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    completed_at timestamptz,
    reward_claimed_at timestamptz,
    PRIMARY KEY (world_id, character_id, quest_id),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

-- Occurrences are per world, so claims can carry world_id and FK both sides.
CREATE TABLE tbg_origins.world_event_occurrences (
    world_id bigint NOT NULL REFERENCES tbg_origins.worlds (world_id),
    event_id text COLLATE "C" NOT NULL,
    occurrence_id bigint NOT NULL CHECK (occurrence_id >= 1),
    state text NOT NULL CHECK (state IN ('Scheduled', 'Active', 'Ended')),
    starts_at timestamptz NOT NULL,
    ends_at timestamptz NOT NULL,
    participants_json jsonb NOT NULL DEFAULT '{}'::jsonb,
    PRIMARY KEY (world_id, event_id, occurrence_id),
    CHECK (ends_at > starts_at)
);

CREATE TABLE tbg_origins.world_event_claims (
    world_id bigint NOT NULL,
    event_id text COLLATE "C" NOT NULL,
    occurrence_id bigint NOT NULL,
    character_id bigint NOT NULL,
    operation_id uuid NOT NULL UNIQUE,
    claimed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, event_id, occurrence_id, character_id),
    FOREIGN KEY (world_id, event_id, occurrence_id)
        REFERENCES tbg_origins.world_event_occurrences (world_id, event_id, occurrence_id),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

CREATE TABLE tbg_origins.friends (
    account_a bigint NOT NULL REFERENCES tbg_origins.accounts (account_id),
    account_b bigint NOT NULL REFERENCES tbg_origins.accounts (account_id),
    status text NOT NULL CHECK (status IN ('Pending', 'Accepted')),
    requested_by bigint NOT NULL REFERENCES tbg_origins.accounts (account_id),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (account_a, account_b),
    CHECK (account_a < account_b),
    CHECK (requested_by IN (account_a, account_b))
);
CREATE INDEX idx_friends_account_b ON tbg_origins.friends (account_b);

CREATE TABLE tbg_origins.blocked_accounts (
    blocker_id bigint NOT NULL REFERENCES tbg_origins.accounts (account_id),
    blocked_id bigint NOT NULL REFERENCES tbg_origins.accounts (account_id),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (blocker_id, blocked_id),
    CHECK (blocker_id <> blocked_id)
);
CREATE INDEX idx_blocked_accounts_blocked ON tbg_origins.blocked_accounts (blocked_id);

CREATE TABLE tbg_origins.parties (
    party_id uuid PRIMARY KEY,
    leader_id bigint NOT NULL,
    member_ids_json jsonb NOT NULL,
    max_size smallint NOT NULL DEFAULT 5 CHECK (max_size BETWEEN 2 AND 5),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

-- Guild names are unique per world, case-insensitively, as in src/social.rs.
CREATE TABLE tbg_origins.guilds (
    guild_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    name text COLLATE "C" NOT NULL CHECK (length(name) BETWEEN 3 AND 32),
    leader_id bigint NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (world_id, guild_id),
    FOREIGN KEY (world_id, leader_id) REFERENCES tbg_origins.characters (world_id, character_id)
);
CREATE UNIQUE INDEX guilds_world_name_lower_key ON tbg_origins.guilds (world_id, lower(name));

CREATE TABLE tbg_origins.guild_members (
    guild_id uuid NOT NULL,
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    role text NOT NULL CHECK (role IN ('Leader', 'Officer', 'Member')),
    joined_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (guild_id, character_id),
    -- A character belongs to at most one guild.
    UNIQUE (world_id, character_id),
    FOREIGN KEY (world_id, guild_id) REFERENCES tbg_origins.guilds (world_id, guild_id),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

CREATE TABLE tbg_origins.mail_messages (
    mail_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    sender_id bigint NOT NULL,
    recipient_id bigint NOT NULL,
    subject text NOT NULL CHECK (length(subject) <= 80),
    body text NOT NULL CHECK (length(body) <= 1024),
    attached_tokens bigint NOT NULL DEFAULT 0 CHECK (attached_tokens >= 0),
    attached_item_id text COLLATE "C" REFERENCES tbg_origins.item_definitions (item_id),
    attached_qty integer NOT NULL DEFAULT 0 CHECK (attached_qty >= 0),
    attached_instance_id uuid REFERENCES tbg_origins.item_instances (instance_id),
    claimed_at timestamptz,
    refunded_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL,
    FOREIGN KEY (world_id, sender_id) REFERENCES tbg_origins.characters (world_id, character_id),
    FOREIGN KEY (world_id, recipient_id)
        REFERENCES tbg_origins.characters (world_id, character_id),
    CHECK (claimed_at IS NULL OR refunded_at IS NULL)
);
CREATE INDEX idx_mail_messages_recipient
    ON tbg_origins.mail_messages (world_id, recipient_id, created_at DESC);
-- Only an unsettled (neither claimed nor refunded) mail holds its instance.
CREATE UNIQUE INDEX mail_messages_unsettled_instance_key
    ON tbg_origins.mail_messages (attached_instance_id)
    WHERE claimed_at IS NULL AND refunded_at IS NULL;
CREATE INDEX idx_mail_messages_expiry
    ON tbg_origins.mail_messages (expires_at)
    WHERE claimed_at IS NULL AND refunded_at IS NULL;

CREATE TABLE tbg_origins.territories (
    world_id bigint NOT NULL,
    territory_id text COLLATE "C" NOT NULL,
    region_content_id text COLLATE "C" NOT NULL,
    owner_guild_id uuid,
    pvp_enabled boolean NOT NULL DEFAULT false,
    control_progress integer NOT NULL DEFAULT 0 CHECK (control_progress >= 0),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, territory_id),
    FOREIGN KEY (world_id, region_content_id)
        REFERENCES tbg_origins.regions (world_id, region_content_id),
    FOREIGN KEY (world_id, owner_guild_id) REFERENCES tbg_origins.guilds (world_id, guild_id)
);

-- History keeps guild ids without FKs so it outlives the guilds it names.
CREATE TABLE tbg_origins.territory_history (
    history_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    world_id bigint NOT NULL,
    territory_id text COLLATE "C" NOT NULL,
    previous_guild_id uuid,
    new_guild_id uuid,
    reason text NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (world_id, territory_id)
        REFERENCES tbg_origins.territories (world_id, territory_id)
);
CREATE INDEX idx_territory_history_territory
    ON tbg_origins.territory_history (world_id, territory_id, recorded_at);

CREATE TABLE tbg_origins.region_ownership (
    world_id bigint NOT NULL,
    region_content_id text COLLATE "C" NOT NULL,
    owner_worker_id text NOT NULL,
    owner_generation bigint NOT NULL DEFAULT 1 CHECK (owner_generation >= 1),
    state text NOT NULL CHECK (state IN ('Active', 'Draining', 'Transferring', 'Fenced')),
    lease_expires_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, region_content_id),
    FOREIGN KEY (world_id, region_content_id)
        REFERENCES tbg_origins.regions (world_id, region_content_id)
);

CREATE TABLE tbg_origins.world_checkpoints (
    checkpoint_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    region_content_id text COLLATE "C" NOT NULL,
    owner_generation bigint NOT NULL CHECK (owner_generation >= 1),
    schema_version integer NOT NULL CHECK (schema_version >= 1),
    snapshot_sha256 bytea NOT NULL CHECK (octet_length(snapshot_sha256) = 32),
    payload_bytes bytea NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    CONSTRAINT world_checkpoints_region_fkey FOREIGN KEY (world_id, region_content_id)
        REFERENCES tbg_origins.regions (world_id, region_content_id),
    -- A checkpoint exists only for a region with a fenced owner row.
    CONSTRAINT world_checkpoints_ownership_fkey FOREIGN KEY (world_id, region_content_id)
        REFERENCES tbg_origins.region_ownership (world_id, region_content_id)
);
CREATE INDEX idx_world_checkpoints_region_gen
    ON tbg_origins.world_checkpoints (world_id, region_content_id, owner_generation DESC);

CREATE TABLE tbg_origins.deployment_journal (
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
-- At most one open deployment: the indexed expression is true for every
-- open row, so a second open row is a duplicate key.
CREATE UNIQUE INDEX deployment_journal_one_open_key
    ON tbg_origins.deployment_journal ((phase IN ('Preflight', 'CandidateReady', 'HandingOff')))
    WHERE phase IN ('Preflight', 'CandidateReady', 'HandingOff');

CREATE TABLE tbg_origins.content_revisions (
    revision integer PRIMARY KEY CHECK (revision >= 1),
    bundle_sha256 bytea NOT NULL CHECK (octet_length(bundle_sha256) = 32),
    status text NOT NULL CHECK (status IN ('Staged', 'Active', 'Superseded', 'RolledBack')),
    actor_id text NOT NULL,
    activated_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
-- At most one Active revision.
CREATE UNIQUE INDEX content_revisions_one_active_key
    ON tbg_origins.content_revisions (status)
    WHERE status = 'Active';

CREATE TABLE tbg_origins.admin_audit_logs (
    audit_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    actor_id text NOT NULL,
    -- Rust `AccountRole` variant names of the roles allowed to act.
    actor_role text NOT NULL CHECK (actor_role IN ('Moderator', 'Admin')),
    action text NOT NULL,
    target_ref text NOT NULL,
    reason text NOT NULL CHECK (length(trim(reason)) >= 3),
    operation_id uuid NOT NULL UNIQUE,
    before_json jsonb NOT NULL,
    after_json jsonb NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

-- The audit log is append-only even for roles that own or could be granted
-- more than INSERT: any UPDATE, DELETE or TRUNCATE fails.
CREATE FUNCTION tbg_origins.reject_admin_audit_mutation() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog
AS $$
BEGIN
    RAISE EXCEPTION 'tbg_origins.admin_audit_logs is append-only'
        USING ERRCODE = 'insufficient_privilege';
END
$$;
REVOKE ALL ON FUNCTION tbg_origins.reject_admin_audit_mutation() FROM PUBLIC;
CREATE TRIGGER admin_audit_logs_reject_mutation
    BEFORE UPDATE OR DELETE ON tbg_origins.admin_audit_logs
    FOR EACH ROW EXECUTE FUNCTION tbg_origins.reject_admin_audit_mutation();
CREATE TRIGGER admin_audit_logs_reject_truncate
    BEFORE TRUNCATE ON tbg_origins.admin_audit_logs
    FOR EACH STATEMENT EXECUTE FUNCTION tbg_origins.reject_admin_audit_mutation();

-- Least privilege for the runtime role, in the style of 0001-0003. No
-- sequence grants (identity columns need none) and nothing to PUBLIC.
-- content_revisions is catalog state written only by the migrator role.
GRANT SELECT ON tbg_origins.content_revisions TO tbg_origins_runtime;

-- Append-only receipts, claims, history, checkpoints and audit entries.
GRANT SELECT, INSERT ON tbg_origins.market_transactions, tbg_origins.crafting_receipts,
    tbg_origins.world_event_claims, tbg_origins.territory_history,
    tbg_origins.world_checkpoints, tbg_origins.admin_audit_logs TO tbg_origins_runtime;

GRANT SELECT, INSERT ON tbg_origins.npc_shop_stock, tbg_origins.trade_sessions,
    tbg_origins.trade_offers, tbg_origins.market_listings, tbg_origins.market_escrow,
    tbg_origins.quest_progress, tbg_origins.world_event_occurrences, tbg_origins.friends,
    tbg_origins.blocked_accounts, tbg_origins.parties, tbg_origins.guilds,
    tbg_origins.guild_members, tbg_origins.mail_messages, tbg_origins.territories,
    tbg_origins.region_ownership, tbg_origins.deployment_journal TO tbg_origins_runtime;
GRANT UPDATE (remaining_stock, price_revision, updated_at)
    ON tbg_origins.npc_shop_stock TO tbg_origins_runtime;
GRANT UPDATE (state, offer_revision, updated_at)
    ON tbg_origins.trade_sessions TO tbg_origins_runtime;
GRANT UPDATE (offered_tokens, offered_items_json, confirmed_revision)
    ON tbg_origins.trade_offers TO tbg_origins_runtime;
GRANT UPDATE (status, updated_at) ON tbg_origins.market_listings TO tbg_origins_runtime;
GRANT UPDATE (state) ON tbg_origins.market_escrow TO tbg_origins_runtime;
GRANT UPDATE (status, progress_json, completed_at, reward_claimed_at)
    ON tbg_origins.quest_progress TO tbg_origins_runtime;
GRANT UPDATE (state, participants_json)
    ON tbg_origins.world_event_occurrences TO tbg_origins_runtime;
GRANT UPDATE (status, updated_at) ON tbg_origins.friends TO tbg_origins_runtime;
GRANT UPDATE (leader_id, member_ids_json, updated_at) ON tbg_origins.parties TO tbg_origins_runtime;
GRANT UPDATE (leader_id) ON tbg_origins.guilds TO tbg_origins_runtime;
GRANT UPDATE (role) ON tbg_origins.guild_members TO tbg_origins_runtime;
GRANT DELETE ON tbg_origins.guild_members TO tbg_origins_runtime;
GRANT UPDATE (claimed_at, refunded_at) ON tbg_origins.mail_messages TO tbg_origins_runtime;
GRANT UPDATE (owner_guild_id, pvp_enabled, control_progress, updated_at)
    ON tbg_origins.territories TO tbg_origins_runtime;
GRANT UPDATE (owner_worker_id, owner_generation, state, lease_expires_at, updated_at)
    ON tbg_origins.region_ownership TO tbg_origins_runtime;
GRANT UPDATE (phase, regions_json, updated_at, completed_at)
    ON tbg_origins.deployment_journal TO tbg_origins_runtime;
