-- ECO04: weapons are individual equipment. Every owned weapon is one item_instances row in
-- exactly one location; the outpost_vaults masks stop granting ownership. A one-time,
-- idempotent conversion (persistence/armory/legacy.sql) turns historical entitlements into
-- bound instances once the catalog is seeded.

ALTER TABLE tbg_origins.item_instances
    -- How the instance came to exist, recorded by the server.
    ADD COLUMN origin text NOT NULL DEFAULT 'unknown'
        CHECK (origin IN ('unknown', 'legacy', 'starter', 'crafted', 'loot', 'reward')),
    -- The crafting character and the name it had when it made the weapon. The id is the
    -- historical identity; the name is what the weapon was signed with.
    ADD COLUMN crafted_by bigint,
    ADD COLUMN crafted_by_name text CHECK (char_length(crafted_by_name) BETWEEN 1 AND 32),
    -- Bumped by every repair: wear measured before a repair can never overwrite it.
    ADD COLUMN maintenance integer NOT NULL DEFAULT 0 CHECK (maintenance >= 0),
    ADD CONSTRAINT item_instances_maker CHECK (
        (origin = 'crafted') = (crafted_by IS NOT NULL)
        AND (crafted_by IS NULL) = (crafted_by_name IS NULL));
GRANT UPDATE (maintenance) ON tbg_origins.item_instances TO tbg_origins_runtime;

-- Masks no longer grant weapons to new rows.
ALTER TABLE tbg_origins.outpost_vaults
    ALTER COLUMN carried SET DEFAULT 0,
    ALTER COLUMN entitled SET DEFAULT 0;

-- Weapon crafts, upgrades and repairs share the workshop receipts. A weapon craft names the
-- instance it made; a service names the instance it changed and its state afterwards.
ALTER TABLE tbg_origins.crafting_receipts
    ADD COLUMN operation text NOT NULL DEFAULT 'craft'
        CHECK (operation IN ('craft', 'upgrade', 'repair')),
    ADD COLUMN instance_id uuid REFERENCES tbg_origins.item_instances (instance_id),
    ADD COLUMN upgrade_level smallint CHECK (upgrade_level BETWEEN 0 AND 15),
    ADD COLUMN durability integer CHECK (durability >= 0),
    DROP CONSTRAINT crafting_receipts_workshop_shape,
    ADD CONSTRAINT crafting_receipts_workshop_shape CHECK (
        revision IS NULL OR (
            station_id IS NOT NULL AND recipe_index IS NOT NULL AND batch IS NOT NULL
            AND catalog_revision IS NOT NULL AND items IS NOT NULL AND item_deltas IS NOT NULL
            AND cardinality(items) <= 8
            AND cardinality(items) = cardinality(item_deltas)
            AND array_position(item_deltas, 0) IS NULL
            AND (fee_paid = 0) = (tx_id IS NULL)
            AND (fee_paid = 0) = (cost_sink IS NULL)
            AND CASE operation
                WHEN 'craft' THEN cardinality(items) >= 2
                    AND (instance_id IS NULL OR batch = 1)
                ELSE instance_id IS NOT NULL AND batch = 1
                    AND upgrade_level IS NOT NULL AND durability IS NOT NULL
            END));
CREATE INDEX idx_crafting_receipts_instance
    ON tbg_origins.crafting_receipts (instance_id) WHERE instance_id IS NOT NULL;
