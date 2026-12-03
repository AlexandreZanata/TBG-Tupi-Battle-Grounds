-- Existing catalog weapons are entitlements, not item_instances. The first two
-- stay in the bag and every other existing entitlement is in personal storage.
CREATE TABLE tbg_origins.outpost_vaults (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    carried integer NOT NULL DEFAULT 3 CHECK (carried BETWEEN 0 AND 65535 AND bit_count(carried::bit(16)) <= 2),
    stored_coins bigint NOT NULL DEFAULT 0 CHECK (stored_coins >= 0),
    revision bigint NOT NULL DEFAULT 1 CHECK (revision > 0),
    last_inventory text,
    PRIMARY KEY (world_id, character_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
INSERT INTO tbg_origins.outpost_vaults (world_id, character_id)
SELECT world_id, character_id FROM tbg_origins.characters;

CREATE TABLE tbg_origins.outpost_vault_receipts (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    expected_revision bigint NOT NULL CHECK (expected_revision > 0),
    action smallint NOT NULL CHECK (action BETWEEN 1 AND 6),
    argument bigint NOT NULL CHECK (argument >= 0),
    PRIMARY KEY (world_id, character_id, expected_revision),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.outpost_vaults
);
GRANT SELECT, INSERT ON tbg_origins.outpost_vaults, tbg_origins.outpost_vault_receipts TO tbg_origins_runtime;
GRANT UPDATE (carried, stored_coins, revision, last_inventory) ON tbg_origins.outpost_vaults TO tbg_origins_runtime;

-- A legacy backpack may coexist with completely full personal storage.
-- Migration-only slots are read and withdrawn through the same personal vault.
CREATE TABLE tbg_origins.outpost_vault_overflow (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    slot_index smallint NOT NULL CHECK(slot_index >= 120 AND slot_index < 180),
    item_id text NOT NULL,
    quantity integer NOT NULL CHECK(quantity > 0),
    instance_id uuid UNIQUE,
    PRIMARY KEY(world_id,character_id,slot_index),
    FOREIGN KEY(world_id,character_id) REFERENCES tbg_origins.characters
);
GRANT UPDATE(slot_index) ON tbg_origins.outpost_vault_overflow TO tbg_origins_runtime;
GRANT SELECT, DELETE ON tbg_origins.outpost_vault_overflow TO tbg_origins_runtime;
CREATE TABLE tbg_origins.outpost_weapon_ordinals (
    item_id text PRIMARY KEY,
    ordinal smallint NOT NULL UNIQUE CHECK(ordinal BETWEEN 0 AND 15)
);
GRANT SELECT ON tbg_origins.outpost_weapon_ordinals TO tbg_origins_runtime;
CREATE TABLE tbg_origins.outpost_vault_import (
    singleton boolean PRIMARY KEY CHECK(singleton)
);
ALTER TABLE tbg_origins.outpost_vaults
    ADD COLUMN physical integer NOT NULL DEFAULT 0 CHECK(physical BETWEEN 0 AND 65535),
    ADD COLUMN physical_count smallint NOT NULL DEFAULT 0 CHECK(physical_count BETWEEN 0 AND 2),
    ADD CONSTRAINT united_weapon_bag CHECK(bit_count(carried::bit(16)) + physical_count <= 2);
GRANT UPDATE (physical, physical_count) ON tbg_origins.outpost_vaults TO tbg_origins_runtime;
