-- Per-mount presentation and item-instance slots for the preview's existing stable roster.
-- Uncustomized mounts and existing characters need no backfill.
CREATE TABLE tbg_origins.mount_customizations (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    mount_content_id text COLLATE "C" NOT NULL CHECK (mount_content_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    revision bigint NOT NULL DEFAULT 1 CHECK (revision >= 1),
    skin_id text COLLATE "C" CHECK (skin_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    saddle_skin_id text COLLATE "C" CHECK (saddle_skin_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    PRIMARY KEY (world_id, character_id, mount_content_id),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

CREATE TABLE tbg_origins.mount_unlocked_skins (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    skin_id text COLLATE "C" NOT NULL CHECK (skin_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    unlocked_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (world_id, character_id, skin_id),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

ALTER TABLE tbg_origins.mount_customizations
    ADD FOREIGN KEY (world_id, character_id, skin_id)
        REFERENCES tbg_origins.mount_unlocked_skins (world_id, character_id, skin_id),
    ADD FOREIGN KEY (world_id, character_id, saddle_skin_id)
        REFERENCES tbg_origins.mount_unlocked_skins (world_id, character_id, skin_id);

-- The existing item storage retains ownership, bind state and durability.
-- The composite foreign key guarantees the mounted item has the same owner.
CREATE UNIQUE INDEX mount_item_instance_owner_key
    ON tbg_origins.item_instances (instance_id, world_id, owner_character_id);
CREATE TABLE tbg_origins.mount_equipment_slots (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    mount_content_id text COLLATE "C" NOT NULL,
    slot smallint NOT NULL CHECK (slot BETWEEN 0 AND 5),
    instance_id uuid NOT NULL UNIQUE,
    PRIMARY KEY (world_id, character_id, mount_content_id, slot),
    FOREIGN KEY (world_id, character_id, mount_content_id)
        REFERENCES tbg_origins.mount_customizations (world_id, character_id, mount_content_id),
    FOREIGN KEY (instance_id, world_id, character_id)
        REFERENCES tbg_origins.item_instances (instance_id, world_id, owner_character_id)
);

GRANT SELECT, INSERT ON tbg_origins.mount_customizations,
    tbg_origins.mount_unlocked_skins TO tbg_origins_runtime;
GRANT UPDATE (revision, skin_id, saddle_skin_id)
    ON tbg_origins.mount_customizations TO tbg_origins_runtime;
GRANT SELECT, INSERT, DELETE ON tbg_origins.mount_equipment_slots TO tbg_origins_runtime;
