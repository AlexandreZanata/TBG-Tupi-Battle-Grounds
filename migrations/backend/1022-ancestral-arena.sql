-- ADR-0070: Ancestral Arena bout results and per-explorer records (C015). Statistics only:
-- nothing here pays, wears, loots or feeds an economy. A bout is written once by its key.

CREATE TABLE tbg_origins.arena_bouts (
    world_id bigint NOT NULL,
    bout_key uuid NOT NULL,
    region_id bigint NOT NULL,
    kind text NOT NULL CHECK (kind IN ('duel', 'group')),
    side_a bigint[] NOT NULL CHECK (cardinality(side_a) BETWEEN 1 AND 8),
    side_b bigint[] NOT NULL CHECK (cardinality(side_b) BETWEEN 1 AND 8),
    winner smallint CHECK (winner IN (0, 1)),
    knockouts smallint NOT NULL CHECK (knockouts BETWEEN 0 AND 16),
    duration_ticks bigint NOT NULL CHECK (duration_ticks >= 0),
    ended_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, bout_key)
);
CREATE INDEX arena_bouts_recent ON tbg_origins.arena_bouts (world_id, ended_at DESC);
GRANT SELECT, INSERT ON tbg_origins.arena_bouts TO tbg_origins_runtime;

CREATE TABLE tbg_origins.arena_records (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    wins integer NOT NULL DEFAULT 0 CHECK (wins >= 0),
    losses integer NOT NULL DEFAULT 0 CHECK (losses >= 0),
    draws integer NOT NULL DEFAULT 0 CHECK (draws >= 0),
    knockouts integer NOT NULL DEFAULT 0 CHECK (knockouts >= 0),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
GRANT SELECT, INSERT, UPDATE ON tbg_origins.arena_records TO tbg_origins_runtime;
