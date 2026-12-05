-- ADR-0048: the explorer's equipment. A worn piece is an item_instances row whose single
-- location is `Equipment` on the explorer (`char:<id>:wear:<slot>`), with one row here per
-- occupied primary slot. A piece that also covers further slots occupies them through its
-- catalog definition, never through extra rows. The dye is the piece's, in that slot.

CREATE TABLE tbg_origins.explorer_outfit (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    slot text NOT NULL CHECK (slot IN (
        'head', 'chest', 'shoulders', 'arms', 'hands', 'legs', 'feet', 'waist', 'back',
        'backpack', 'amulet', 'ring_left', 'ring_right', 'utility'
    )),
    instance_id uuid NOT NULL UNIQUE REFERENCES tbg_origins.item_instances (instance_id),
    dye smallint NOT NULL DEFAULT 0 CHECK (dye BETWEEN 0 AND 63),
    -- Bag slots this piece added to `inventory_capacity` when it was worn.
    bag smallint NOT NULL DEFAULT 0 CHECK (bag BETWEEN 0 AND 12),
    worn_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, slot),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
GRANT SELECT, INSERT, UPDATE, DELETE ON tbg_origins.explorer_outfit TO tbg_origins_runtime;

-- One immutable receipt per character outfit revision: the identity of a wear, removal or
-- dye. The revision is also the public attire revision others see.
CREATE TABLE tbg_origins.explorer_outfit_receipts (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    revision bigint NOT NULL CHECK (revision > 0),
    action text NOT NULL CHECK (action IN ('wear', 'remove', 'dye')),
    slot text NOT NULL,
    instance_id uuid NOT NULL REFERENCES tbg_origins.item_instances (instance_id),
    dye smallint NOT NULL DEFAULT 0 CHECK (dye BETWEEN 0 AND 63),
    -- Pieces a wear returned to the bag because their slots overlapped.
    replaced_ids uuid[] NOT NULL DEFAULT '{}',
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, revision),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters,
    CHECK (action = 'wear' OR cardinality(replaced_ids) = 0)
);
GRANT SELECT, INSERT ON tbg_origins.explorer_outfit_receipts TO tbg_origins_runtime;

-- Worn backpacks, belts and bedrolls add up to 12 bag slots over the 60 the bag may have.
ALTER TABLE tbg_origins.character_progression
    DROP CONSTRAINT character_progression_inventory_capacity_check,
    ADD CONSTRAINT character_progression_inventory_capacity_check
        CHECK (inventory_capacity BETWEEN 10 AND 72);
ALTER TABLE tbg_origins.inventory_slots
    DROP CONSTRAINT inventory_slots_slot_index_check,
    ADD CONSTRAINT inventory_slots_slot_index_check
        CHECK (slot_index >= 0 AND slot_index < 72);
GRANT UPDATE (inventory_capacity) ON tbg_origins.character_progression TO tbg_origins_runtime;
