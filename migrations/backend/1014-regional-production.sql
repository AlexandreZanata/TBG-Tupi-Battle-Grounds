-- ECO07: Regional production. A productive establishment is an ECO02 merchant whose stock rows
-- refill (or drain) with elapsed time, computed on demand under the row lock, plus limited
-- supply orders paid from its treasury and its shelf. Applied once by `tbg-world-server
-- migrate`; the catalog binds rates and orders in Rust after it.

-- The region an establishment stands in, recorded at bind for the operator report.
ALTER TABLE tbg_origins.merchants
    ADD COLUMN region_id text COLLATE "C" CHECK (region_id IS NULL OR region_id ~ '^[a-z][a-z0-9-]{0,63}$');

-- Production state lives on the existing stock row. `production_per_hour` > 0 produces up to
-- `production_capacity`, < 0 consumes down to zero, 0 is a plain stock. The fractional balance
-- is kept in unit-milliseconds (one unit = 3,600,000), so integer arithmetic never drifts.
-- `produced_total` is the net quantity production ever moved, for the stock reconciliation.
ALTER TABLE tbg_origins.npc_shop_stock
    ADD COLUMN production_per_hour integer NOT NULL DEFAULT 0
        CHECK (production_per_hour BETWEEN -10000 AND 10000),
    ADD COLUMN production_capacity integer NOT NULL DEFAULT 0 CHECK (production_capacity >= 0),
    ADD COLUMN production_enabled boolean NOT NULL DEFAULT false,
    ADD COLUMN produced_at timestamptz,
    ADD COLUMN production_remainder bigint NOT NULL DEFAULT 0
        CHECK (production_remainder >= 0 AND production_remainder < 3600000),
    ADD COLUMN produced_total bigint NOT NULL DEFAULT 0,
    ADD CONSTRAINT npc_shop_stock_production_capacity CHECK (
        production_per_hour <= 0
        OR (maximum_stock IS NOT NULL AND production_capacity BETWEEN 1 AND maximum_stock)),
    ADD CONSTRAINT npc_shop_stock_production_clock
        CHECK (production_per_hour = 0 OR produced_at IS NOT NULL);
GRANT UPDATE (produced_at, production_remainder, produced_total)
    ON tbg_origins.npc_shop_stock TO tbg_origins_runtime;

-- Lots delivered to one supply order in one cycle, shared by every player. Locked after the
-- merchant's stock rows and before the wallet, so the commerce lock order still holds.
CREATE TABLE tbg_origins.merchant_order_cycles (
    world_id bigint NOT NULL,
    merchant_id text COLLATE "C" NOT NULL,
    order_id text COLLATE "C" NOT NULL CHECK (order_id ~ '^[a-z][a-z0-9_]{0,63}$'),
    cycle bigint NOT NULL CHECK (cycle >= 0),
    delivered_lots integer NOT NULL DEFAULT 0 CHECK (delivered_lots >= 0),
    PRIMARY KEY (world_id, merchant_id, order_id, cycle),
    FOREIGN KEY (world_id, merchant_id) REFERENCES tbg_origins.merchants (world_id, merchant_id)
);
GRANT SELECT, INSERT ON tbg_origins.merchant_order_cycles TO tbg_origins_runtime;
GRANT UPDATE (delivered_lots) ON tbg_origins.merchant_order_cycles TO tbg_origins_runtime;

-- An order delivery is one more receipt kind; `quantity` counts lots and `unit_price` is the
-- coin reward per lot. The cycle lets the per-character limit be counted from receipts.
ALTER TABLE tbg_origins.merchant_receipts DROP CONSTRAINT merchant_receipts_kind_check;
ALTER TABLE tbg_origins.merchant_receipts
    ADD CONSTRAINT merchant_receipts_kind_check
        CHECK (kind IN ('buy', 'sell', 'barter', 'order')),
    ADD COLUMN order_cycle bigint,
    ADD CONSTRAINT merchant_receipts_order_cycle
        CHECK ((kind = 'order') = (order_cycle IS NOT NULL));
CREATE INDEX idx_merchant_receipts_order
    ON tbg_origins.merchant_receipts (world_id, merchant_id, offer_id, order_cycle, character_id)
    WHERE kind = 'order';
