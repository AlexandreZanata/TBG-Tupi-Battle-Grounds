-- ADR-0064: durable per-character map discovery (walked 8 m grid bitsets + bought regional
-- survey charts) and idempotent chart purchase receipts (C015, C016).

CREATE TABLE tbg_origins.map_discovery (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    region_id bigint NOT NULL,
    cols integer NOT NULL CHECK (cols > 0 AND cols <= 256),
    rows integer NOT NULL CHECK (rows > 0 AND rows <= 256),
    visited_bits bytea NOT NULL CHECK (octet_length(visited_bits) <= 512),
    charted boolean NOT NULL DEFAULT false,
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, region_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
GRANT SELECT, INSERT, UPDATE ON tbg_origins.map_discovery TO tbg_origins_runtime;

CREATE TABLE tbg_origins.map_chart_revisions (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    revision bigint NOT NULL DEFAULT 0 CHECK (revision >= 0),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
GRANT SELECT, INSERT, UPDATE ON tbg_origins.map_chart_revisions TO tbg_origins_runtime;

CREATE TABLE tbg_origins.map_chart_receipts (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    revision bigint NOT NULL CHECK (revision > 0),
    region_id bigint NOT NULL,
    payment text NOT NULL CHECK (payment IN ('resources', 'coins')),
    tc_spent bigint NOT NULL DEFAULT 0 CHECK (tc_spent >= 0),
    wood_spent integer NOT NULL DEFAULT 0 CHECK (wood_spent >= 0),
    fiber_spent integer NOT NULL DEFAULT 0 CHECK (fiber_spent >= 0),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, revision),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
GRANT SELECT, INSERT ON tbg_origins.map_chart_receipts TO tbg_origins_runtime;
