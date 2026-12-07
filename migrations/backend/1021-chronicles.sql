-- ADR-0067: Chronicles of the Frontier. Durable per-character quest progress, the permanent
-- claim record that blocks a second payout, the explorer's campaign/trust/contract state and the
-- guaranteed objective drop owner (C015, C016, C020). Additive and non-destructive:
-- `quest_progress` (1005) stays untouched and unused.

CREATE TABLE tbg_origins.chronicle_state (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    -- C-E01: only characters created after this migration start `pending`.
    campaign text NOT NULL DEFAULT 'optional'
        CHECK (campaign IN ('pending', 'started', 'optional')),
    tracked_quest text CHECK (tracked_quest IS NULL OR length(tracked_quest) BETWEEN 1 AND 48),
    -- NPC id -> trust percent (C-S01).
    trust jsonb NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(trust) = 'object'),
    titles text[] NOT NULL DEFAULT '{}' CHECK (cardinality(titles) <= 64),
    charts text[] NOT NULL DEFAULT '{}' CHECK (cardinality(charts) <= 64),
    -- P-04: the per-explorer contract draw seed.
    contract_seed bytea NOT NULL DEFAULT uuid_send(gen_random_uuid())
        CHECK (octet_length(contract_seed) = 16),
    daily_period integer NOT NULL DEFAULT 0 CHECK (daily_period >= 0),
    daily_paid bigint NOT NULL DEFAULT 0 CHECK (daily_paid >= 0),
    weekly_period integer NOT NULL DEFAULT 0 CHECK (weekly_period >= 0),
    weekly_paid bigint NOT NULL DEFAULT 0 CHECK (weekly_paid >= 0),
    -- The journal revision a client last saw; restored on login so it never runs backwards.
    revision bigint NOT NULL DEFAULT 0 CHECK (revision >= 0),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
GRANT SELECT, INSERT, UPDATE ON tbg_origins.chronicle_state TO tbg_origins_runtime;

-- C-E01: every character that exists now is an existing explorer whose campaign is optional.
INSERT INTO tbg_origins.chronicle_state (world_id, character_id, campaign)
SELECT world_id, character_id, 'optional' FROM tbg_origins.characters
ON CONFLICT DO NOTHING;

CREATE TABLE tbg_origins.chronicle_progress (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    quest_id text NOT NULL CHECK (length(quest_id) BETWEEN 1 AND 48),
    -- 0 for a one-time quest; the server day or ISO week for a contract (P-04).
    occurrence integer NOT NULL CHECK (occurrence >= 0),
    quest_revision integer NOT NULL CHECK (quest_revision > 0),
    status text NOT NULL CHECK (status IN ('active', 'ready', 'claimed', 'abandoned', 'expired')),
    -- Objective id -> count (P-02).
    counts jsonb NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(counts) = 'object'),
    accepted_at_ms bigint NOT NULL CHECK (accepted_at_ms >= 0),
    completed_at_ms bigint CHECK (completed_at_ms IS NULL OR completed_at_ms >= 0),
    claimed_at_ms bigint CHECK (claimed_at_ms IS NULL OR claimed_at_ms >= 0),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, quest_id, occurrence),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
CREATE INDEX chronicle_progress_open
    ON tbg_origins.chronicle_progress (world_id, character_id)
    WHERE status IN ('active', 'ready');
GRANT SELECT, INSERT, UPDATE ON tbg_origins.chronicle_progress TO tbg_origins_runtime;

-- C-R01 / P-05: the permanent payout record. A replayed or concurrent claim inserts nothing.
CREATE TABLE tbg_origins.chronicle_claims (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    quest_id text NOT NULL CHECK (length(quest_id) BETWEEN 1 AND 48),
    occurrence integer NOT NULL CHECK (occurrence >= 0),
    coins bigint NOT NULL DEFAULT 0 CHECK (coins >= 0 AND coins <= 1000),
    coins_clipped boolean NOT NULL DEFAULT false,
    items jsonb NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(items) = 'object'),
    trust jsonb NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(trust) = 'object'),
    titles text[] NOT NULL DEFAULT '{}',
    charts text[] NOT NULL DEFAULT '{}',
    catalog_revision integer NOT NULL CHECK (catalog_revision > 0),
    claimed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, quest_id, occurrence),
    UNIQUE (character_id, quest_id, occurrence),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
GRANT SELECT, INSERT ON tbg_origins.chronicle_claims TO tbg_origins_runtime;

-- C-O05: a guaranteed objective drop is picked up only by the explorer whose kill left it.
ALTER TABLE tbg_origins.ground_drops ADD COLUMN reserved_for bigint;
