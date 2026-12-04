-- ECO03: the live workshop settles stackable recipes at city counters. The existing
-- crafting_receipts table (BE013) becomes its record: one immutable receipt per character
-- crafting revision, the exact goods moved and the ledger transaction of any coin cost.
-- Rows written by the worker prototype keep NULL in the new columns.

ALTER TABLE tbg_origins.crafting_receipts
    ADD COLUMN revision bigint CHECK (revision > 0),
    ADD COLUMN station_id text COLLATE "C",
    ADD COLUMN recipe_index smallint CHECK (recipe_index >= 0),
    ADD COLUMN batch integer CHECK (batch BETWEEN 1 AND 50),
    ADD COLUMN catalog_revision integer CHECK (catalog_revision >= 1),
    -- The player's side: inputs consumed (-) and outputs received (+).
    ADD COLUMN items text[],
    ADD COLUMN item_deltas integer[],
    ADD COLUMN cost_sink text CHECK (cost_sink IN ('system_fee', 'burn')),
    ADD COLUMN tx_id uuid REFERENCES tbg_origins.wallet_transactions (tx_id),
    ADD CONSTRAINT crafting_receipts_workshop_shape CHECK (
        revision IS NULL OR (
            station_id IS NOT NULL AND recipe_index IS NOT NULL AND batch IS NOT NULL
            AND catalog_revision IS NOT NULL AND items IS NOT NULL AND item_deltas IS NOT NULL
            AND cardinality(items) BETWEEN 2 AND 8
            AND cardinality(items) = cardinality(item_deltas)
            AND array_position(item_deltas, 0) IS NULL
            AND (fee_paid = 0) = (tx_id IS NULL)
            AND (fee_paid = 0) = (cost_sink IS NULL))),
    ADD CONSTRAINT crafting_receipts_one_per_revision UNIQUE (world_id, character_id, revision);
CREATE INDEX idx_crafting_receipts_station_time
    ON tbg_origins.crafting_receipts (world_id, station_id, created_at);
