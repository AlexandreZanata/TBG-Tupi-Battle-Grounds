-- ECO02: Universal NPC Commerce. A merchant is an identity bound to one city counter, with a
-- treasury in the Tupi Coins ledger (ADR-0036), one finite shared stock row per offered item,
-- private receipts per character and explicit, idempotent stock events. Applied once by
-- `tbg-world-server migrate`; the catalog seeding runs in Rust after it.

-- A merchant identity. Only system merchants exist now; the owner columns let a player or a
-- clan own a counter later without changing how trades are settled.
CREATE TABLE tbg_origins.merchants (
    world_id bigint NOT NULL REFERENCES tbg_origins.worlds (world_id),
    merchant_id text COLLATE "C" NOT NULL CHECK (merchant_id ~ '^[a-z][a-z0-9_]{0,63}$'),
    service_id text COLLATE "C" NOT NULL CHECK (service_id ~ '^[a-z][a-z0-9_]{0,63}$'),
    owner_type text NOT NULL CHECK (owner_type IN ('system', 'player', 'clan')),
    owner_id text,
    currency_key text NOT NULL CHECK (currency_key = 'reward_token'),
    pricing_mode text NOT NULL CHECK (pricing_mode IN ('catalog')),
    stock_mode text NOT NULL CHECK (stock_mode IN ('shared')),
    -- The treasury is the MerchantTreasury ledger account `merchant:<id>`, materialized here.
    treasury bigint NOT NULL DEFAULT 0 CHECK (treasury >= 0),
    treasury_revision bigint NOT NULL DEFAULT 1 CHECK (treasury_revision >= 1),
    price_revision integer NOT NULL CHECK (price_revision >= 1),
    PRIMARY KEY (world_id, merchant_id),
    UNIQUE (world_id, service_id),
    CHECK ((owner_type = 'system') = (owner_id IS NULL))
);
GRANT SELECT ON tbg_origins.merchants TO tbg_origins_runtime;
GRANT UPDATE (treasury, treasury_revision) ON tbg_origins.merchants TO tbg_origins_runtime;

-- The existing per-world stock table holds merchant stock. A merchant row is finite: it has a
-- maximum, and the remaining quantity never exceeds it.
ALTER TABLE tbg_origins.npc_shop_stock
    ADD COLUMN maximum_stock integer CHECK (maximum_stock IS NULL OR maximum_stock >= 0),
    ADD CONSTRAINT npc_shop_stock_within_maximum
        CHECK (maximum_stock IS NULL OR (remaining_stock IS NOT NULL AND remaining_stock <= maximum_stock));

-- Goods that enter or leave a stock without a player on the other side: the catalog seed, an
-- operator restock or an operator discard. One row per key and item; a repeat is a no-op.
CREATE TABLE tbg_origins.merchant_stock_events (
    world_id bigint NOT NULL,
    merchant_id text COLLATE "C" NOT NULL,
    event_key text COLLATE "C" NOT NULL CHECK (length(event_key) BETWEEN 1 AND 160),
    item_id text COLLATE "C" NOT NULL REFERENCES tbg_origins.item_definitions (item_id),
    delta integer NOT NULL CHECK (delta <> 0),
    reason text NOT NULL CHECK (length(reason) BETWEEN 1 AND 200),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, merchant_id, event_key, item_id),
    FOREIGN KEY (world_id, merchant_id) REFERENCES tbg_origins.merchants (world_id, merchant_id)
);
GRANT SELECT ON tbg_origins.merchant_stock_events TO tbg_origins_runtime;

-- One immutable receipt per character commerce revision. The revision the request named is
-- the operation identity: a retry with the same revision and terms returns this receipt.
CREATE TABLE tbg_origins.merchant_receipts (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    revision bigint NOT NULL CHECK (revision > 0),
    merchant_id text COLLATE "C" NOT NULL,
    kind text NOT NULL CHECK (kind IN ('buy', 'sell', 'barter')),
    offer_id text COLLATE "C" NOT NULL,
    -- The exact request: offer position, quantity (or barter repetitions) and quoted unit price.
    offer_index smallint NOT NULL CHECK (offer_index >= 0),
    quantity integer NOT NULL CHECK (quantity > 0),
    unit_price bigint NOT NULL CHECK (unit_price >= 0),
    price_revision integer NOT NULL CHECK (price_revision >= 1),
    -- The headline good shown in the history: the traded item or the first barter output.
    item_id text COLLATE "C" NOT NULL,
    -- The player's side: items received (+) or given (-), and coins received (+) or paid (-).
    -- The merchant's stock moved by exactly the opposite item quantities.
    items text[] NOT NULL,
    item_deltas integer[] NOT NULL,
    coins bigint NOT NULL,
    tx_id uuid REFERENCES tbg_origins.wallet_transactions (tx_id),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, revision),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters (world_id, character_id),
    FOREIGN KEY (world_id, merchant_id) REFERENCES tbg_origins.merchants (world_id, merchant_id),
    CHECK ((coins = 0) = (tx_id IS NULL)),
    CHECK (cardinality(items) BETWEEN 1 AND 6 AND cardinality(items) = cardinality(item_deltas)
           AND array_position(item_deltas, 0) IS NULL)
);
CREATE INDEX idx_merchant_receipts_merchant_time
    ON tbg_origins.merchant_receipts (world_id, merchant_id, created_at);
GRANT SELECT, INSERT ON tbg_origins.merchant_receipts TO tbg_origins_runtime;

-- Aggregate count of refused requests per merchant, day and reason; never per player.
CREATE TABLE tbg_origins.merchant_rejections (
    world_id bigint NOT NULL,
    merchant_id text COLLATE "C" NOT NULL,
    day date NOT NULL,
    reason text COLLATE "C" NOT NULL CHECK (reason ~ '^[a-z][a-z_]{0,31}$'),
    count bigint NOT NULL CHECK (count > 0),
    PRIMARY KEY (world_id, merchant_id, day, reason),
    FOREIGN KEY (world_id, merchant_id) REFERENCES tbg_origins.merchants (world_id, merchant_id)
);
GRANT SELECT, INSERT, UPDATE ON tbg_origins.merchant_rejections TO tbg_origins_runtime;

-- The merchant treasury is an owned ledger account like a wallet or a bank.
ALTER TABLE tbg_origins.wallet_entries DROP CONSTRAINT wallet_entries_account_kind_check;
ALTER TABLE tbg_origins.wallet_entries ADD CONSTRAINT wallet_entries_account_kind_check
    CHECK (account_kind IN (
        'Character', 'CharacterBank', 'MerchantTreasury',
        'SystemMint', 'SystemBurn', 'SystemFeeSink', 'EscrowPool'
    ));

-- An issuance can fund a merchant treasury as well as a character: name the ledger account.
ALTER TABLE tbg_origins.monetary_issuance ADD COLUMN beneficiary_account text COLLATE "C";
UPDATE tbg_origins.monetary_issuance
    SET beneficiary_account = 'char:' || beneficiary_character_id;
ALTER TABLE tbg_origins.monetary_issuance
    ALTER COLUMN beneficiary_account SET NOT NULL,
    ALTER COLUMN beneficiary_character_id DROP NOT NULL,
    ADD CONSTRAINT monetary_issuance_beneficiary_match CHECK (
        beneficiary_character_id IS NULL
        OR beneficiary_account = 'char:' || beneficiary_character_id),
    ADD CONSTRAINT monetary_issuance_one_payout_per_account
        UNIQUE (source, event_key, beneficiary_account);
