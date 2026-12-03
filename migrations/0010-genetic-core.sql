-- ADR-0035: owned dinosaurs are individuals, character creation is a persistent
-- onboarding, and carried weapons are per-character entitlements.

-- The instance id is the permanent MountInstanceId and public registry number. It never
-- depends on the seed or the species, so one explorer may later own two Raptors.
CREATE TABLE tbg_origins.mount_instances (
    world_id bigint NOT NULL,
    instance_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    owner_character_id bigint,
    mount_content_id text COLLATE "C" NOT NULL
        CHECK (mount_content_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    origin text NOT NULL CHECK (origin IN ('starter', 'legacy', 'grant')),
    generation_version smallint NOT NULL CHECK (generation_version > 0),
    vitality smallint NOT NULL CHECK (vitality BETWEEN 0 AND 100),
    strength smallint NOT NULL CHECK (strength BETWEEN 0 AND 100),
    resistance smallint NOT NULL CHECK (resistance BETWEEN 0 AND 100),
    agility smallint NOT NULL CHECK (agility BETWEEN 0 AND 100),
    -- Private: never sent to a client.
    seed bytea NOT NULL CHECK (octet_length(seed) = 32),
    ownership text NOT NULL DEFAULT 'owned'
        CHECK (ownership IN ('owned', 'stabled', 'escrowed', 'transferred')),
    skin_id text COLLATE "C" CHECK (skin_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    saddle_item_id text COLLATE "C" CHECK (saddle_item_id ~ '^[a-z][a-z0-9_]{0,63}$'),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    -- An animal in escrow or mid-transfer has no owner; an owned or stabled one always has.
    CHECK ((owner_character_id IS NULL) = (ownership IN ('escrowed', 'transferred'))),
    FOREIGN KEY (world_id, owner_character_id) REFERENCES tbg_origins.characters
);
-- One individual per coat while the simulation still selects mounts by coat (ADR-0035).
-- Dropping this index is the schema half of owning two animals of one coat.
CREATE UNIQUE INDEX mount_instances_one_per_coat
    ON tbg_origins.mount_instances (world_id, owner_character_id, mount_content_id)
    WHERE owner_character_id IS NOT NULL;
-- The runtime may add animals and dress them; genes, seed, origin and owner stay immutable.
GRANT SELECT, INSERT ON tbg_origins.mount_instances TO tbg_origins_runtime;
GRANT UPDATE (skin_id, saddle_item_id) ON tbg_origins.mount_instances TO tbg_origins_runtime;

CREATE TABLE tbg_origins.character_onboarding (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    state text NOT NULL CHECK (state IN ('required', 'completed')),
    -- The onboarding catalog version of the receipt; 0 marks a character from before ADR-0035.
    config_version smallint NOT NULL CHECK (config_version >= 0),
    appearance_id text COLLATE "C" CHECK (appearance_id ~ '^[a-z][a-z0-9_]{0,63}$'),
    starter_mount text COLLATE "C",
    starter_instance_id bigint REFERENCES tbg_origins.mount_instances,
    starter_weapon text COLLATE "C",
    completed_at timestamptz,
    -- A character from before ADR-0035 receives its existing coats as individuals once.
    legacy_roster_at timestamptz,
    CHECK ((state = 'completed') = (completed_at IS NOT NULL)),
    PRIMARY KEY (world_id, character_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
GRANT SELECT, INSERT ON tbg_origins.character_onboarding TO tbg_origins_runtime;
GRANT UPDATE (state, config_version, appearance_id, starter_mount, starter_instance_id,
              starter_weapon, completed_at, legacy_roster_at)
    ON tbg_origins.character_onboarding TO tbg_origins_runtime;

-- Characters that exist now already chose their explorer and keep their dinosaurs.
INSERT INTO tbg_origins.character_onboarding (world_id, character_id, state, config_version, completed_at)
SELECT world_id, character_id, 'completed', 0, clock_timestamp()
FROM tbg_origins.characters;

-- Weapons a character may carry or store. Existing characters keep every catalog weapon;
-- a new explorer is entitled only to the starter weapon it chose.
ALTER TABLE tbg_origins.outpost_vaults
    ADD COLUMN entitled integer NOT NULL DEFAULT 65535 CHECK (entitled BETWEEN 0 AND 65535);
GRANT UPDATE (entitled) ON tbg_origins.outpost_vaults TO tbg_origins_runtime;
