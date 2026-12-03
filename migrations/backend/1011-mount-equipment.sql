-- ECO05: mount gear is individual equipment installed on one dinosaur. A saddle or armor
-- piece is an item_instances row whose single location is `Equipment` on a mount instance
-- (`mount:<instance>:<slot>`), never a virtual right on the animal. A one-time, idempotent
-- conversion (persistence/mount_gear/legacy.sql) turns `mount_instances.saddle_item_id`
-- into installed, bound saddle instances once the catalog is seeded.

CREATE TABLE tbg_origins.mount_equipment (
    world_id bigint NOT NULL,
    mount_instance_id bigint NOT NULL REFERENCES tbg_origins.mount_instances (instance_id),
    slot text NOT NULL CHECK (slot IN ('saddle', 'head', 'body', 'legs', 'accessory')),
    instance_id uuid NOT NULL UNIQUE REFERENCES tbg_origins.item_instances (instance_id),
    installed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (mount_instance_id, slot)
);
GRANT SELECT, INSERT, DELETE ON tbg_origins.mount_equipment TO tbg_origins_runtime;

-- One immutable receipt per character gear revision: the identity of an equip or unequip.
CREATE TABLE tbg_origins.mount_gear_receipts (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    revision bigint NOT NULL CHECK (revision > 0),
    action text NOT NULL CHECK (action IN ('equip', 'unequip')),
    mount_instance_id bigint NOT NULL REFERENCES tbg_origins.mount_instances (instance_id),
    slot text NOT NULL CHECK (slot IN ('saddle', 'head', 'body', 'legs', 'accessory')),
    -- The piece installed by an equip, or removed by an unequip.
    instance_id uuid NOT NULL REFERENCES tbg_origins.item_instances (instance_id),
    -- The piece an equip returned to the bag.
    replaced_id uuid REFERENCES tbg_origins.item_instances (instance_id),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, revision),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters,
    CHECK (action = 'equip' OR replaced_id IS NULL)
);
GRANT SELECT, INSERT ON tbg_origins.mount_gear_receipts TO tbg_origins_runtime;
