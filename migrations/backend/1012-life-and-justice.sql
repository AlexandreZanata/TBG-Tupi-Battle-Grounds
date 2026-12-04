-- ECO06 (ADR-0041): the explorer's own health and each dinosaur's live apart from locations;
-- healing cooldowns, the life counter and the criminal record persist; recoveries,
-- consumption and loot claims leave one immutable receipt per character life revision; the
-- goods of a PvP death wait in escrow for the winner.

CREATE TABLE tbg_origins.character_life (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    human_hp integer NOT NULL CHECK (human_hp >= 0),
    life_counter bigint NOT NULL DEFAULT 0 CHECK (life_counter >= 0),
    -- The last recovery, consumption or claim applied (life receipts' revision).
    revision bigint NOT NULL DEFAULT 0 CHECK (revision >= 0),
    human_ready_at timestamptz,
    mount_ready_at timestamptz,
    -- A recent PvP death keeps the victim's goods from further loot until then.
    loot_protected_until timestamptz,
    last_death_life bigint,
    last_death_by bigint,
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
GRANT SELECT, INSERT, UPDATE ON tbg_origins.character_life TO tbg_origins_runtime;

-- A dinosaur's health; a fallen one has none and the time it fell (the stable waits 120 s).
CREATE TABLE tbg_origins.mount_health (
    mount_instance_id bigint PRIMARY KEY REFERENCES tbg_origins.mount_instances (instance_id),
    world_id bigint NOT NULL,
    hp integer NOT NULL CHECK (hp >= 0),
    incapacitated_at timestamptz,
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK (incapacitated_at IS NULL OR hp = 0)
);
GRANT SELECT, INSERT, UPDATE ON tbg_origins.mount_health TO tbg_origins_runtime;

CREATE TABLE tbg_origins.criminal_records (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    reputation text NOT NULL CHECK (reputation IN ('citizen', 'outsider', 'bandit')),
    remaining_s integer NOT NULL CHECK (remaining_s >= 0),
    streak_kills integer NOT NULL DEFAULT 0 CHECK (streak_kills >= 0),
    illegal_kills bigint NOT NULL DEFAULT 0 CHECK (illegal_kills >= 0),
    justice_kills bigint NOT NULL DEFAULT 0 CHECK (justice_kills >= 0),
    pvp_deaths bigint NOT NULL DEFAULT 0 CHECK (pvp_deaths >= 0),
    -- The region the explorer was last seen in; never a position.
    last_region_id bigint,
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters,
    CHECK ((reputation = 'citizen') = (remaining_s = 0))
);
CREATE INDEX criminal_records_wanted
    ON tbg_origins.criminal_records (world_id, streak_kills DESC, remaining_s DESC, character_id)
    WHERE reputation = 'bandit';
GRANT SELECT, INSERT, UPDATE ON tbg_origins.criminal_records TO tbg_origins_runtime;

CREATE TABLE tbg_origins.life_receipts (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    revision bigint NOT NULL CHECK (revision > 0),
    action text NOT NULL CHECK (action IN ('consume', 'recover', 'claim')),
    mount_instance_id bigint REFERENCES tbg_origins.mount_instances (instance_id),
    item_id text COLLATE "C" REFERENCES tbg_origins.item_definitions (item_id),
    loot_id bigint,
    hp_before integer,
    hp_after integer,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, revision),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
GRANT SELECT, INSERT ON tbg_origins.life_receipts TO tbg_origins_runtime;

-- One escrow per death (the victim's life it ended); goods move victim -> escrow -> winner,
-- or back to the victim.
CREATE TABLE tbg_origins.death_loot (
    loot_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    world_id bigint NOT NULL,
    victim_id bigint NOT NULL,
    winner_id bigint NOT NULL,
    victim_life bigint NOT NULL,
    state text NOT NULL DEFAULT 'escrow' CHECK (state IN ('escrow', 'claimed', 'returned')),
    expires_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    settled_at timestamptz,
    UNIQUE (world_id, victim_id, victim_life),
    FOREIGN KEY (world_id, victim_id) REFERENCES tbg_origins.characters,
    FOREIGN KEY (world_id, winner_id) REFERENCES tbg_origins.characters,
    CHECK ((state = 'escrow') = (settled_at IS NULL))
);
CREATE INDEX death_loot_open ON tbg_origins.death_loot (world_id, expires_at) WHERE state = 'escrow';
GRANT SELECT, INSERT, UPDATE ON tbg_origins.death_loot TO tbg_origins_runtime;

CREATE TABLE tbg_origins.death_loot_goods (
    loot_id bigint NOT NULL REFERENCES tbg_origins.death_loot (loot_id),
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions (item_id),
    quantity integer NOT NULL CHECK (quantity > 0),
    PRIMARY KEY (loot_id, item_id)
);
GRANT SELECT, INSERT ON tbg_origins.death_loot_goods TO tbg_origins_runtime;
