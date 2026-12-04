-- ADR-0036: Tupi Coins (TC, internal key reward_token) have one monetary authority:
-- wallet_accounts and the double-entry ledger. This migration adds the explicit authority
-- state, world scope, the character bank account, the issuance record, issuance budgets and
-- the divergence log. The cutover itself runs in `tbg-world-server migrate` after the
-- wallet backfill and a clean reconciliation; it never runs from this SQL.

CREATE TABLE tbg_origins.monetary_authority (
    singleton boolean PRIMARY KEY CHECK (singleton),
    currency_key text NOT NULL CHECK (currency_key = 'reward_token'),
    state text NOT NULL CHECK (state IN ('legacy', 'ledger')),
    cutover_at timestamptz,
    -- Totals before and after the cutover, kept as evidence.
    before_report jsonb,
    after_report jsonb,
    CHECK ((state = 'ledger') = (cutover_at IS NOT NULL))
);
INSERT INTO tbg_origins.monetary_authority (singleton, currency_key, state)
VALUES (true, 'reward_token', 'legacy');
GRANT SELECT ON tbg_origins.monetary_authority TO tbg_origins_runtime;

-- Every transaction belongs to one world; all history so far is world 1, the only world.
ALTER TABLE tbg_origins.wallet_transactions
    ADD COLUMN world_id bigint NOT NULL DEFAULT 1 CHECK (world_id > 0);
CREATE INDEX idx_wallet_transactions_world_time
    ON tbg_origins.wallet_transactions (world_id, created_at);

-- The Explorer Bank (outpost vault coins) is the owner's own account, not escrow.
ALTER TABLE tbg_origins.wallet_entries DROP CONSTRAINT wallet_entries_account_kind_check;
ALTER TABLE tbg_origins.wallet_entries ADD CONSTRAINT wallet_entries_account_kind_check
    CHECK (account_kind IN (
        'Character', 'CharacterBank', 'SystemMint', 'SystemBurn', 'SystemFeeSink', 'EscrowPool'
    ));

-- Every new coin names where it came from and why. One beneficiary is paid once per event.
CREATE TABLE tbg_origins.monetary_issuance (
    tx_id uuid PRIMARY KEY REFERENCES tbg_origins.wallet_transactions (tx_id),
    world_id bigint NOT NULL CHECK (world_id > 0),
    source text COLLATE "C" NOT NULL CHECK (source ~ '^[a-z][a-z0-9_]{0,63}$'),
    beneficiary_character_id bigint NOT NULL,
    amount bigint NOT NULL CHECK (amount > 0),
    event_key text COLLATE "C" NOT NULL CHECK (length(event_key) BETWEEN 1 AND 160),
    content_revision bigint NOT NULL CHECK (content_revision >= 0),
    reason text NOT NULL CHECK (length(reason) BETWEEN 1 AND 200),
    budget_key text COLLATE "C",
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (source, event_key, beneficiary_character_id)
);
CREATE INDEX idx_monetary_issuance_world_time
    ON tbg_origins.monetary_issuance (world_id, created_at);
GRANT SELECT, INSERT ON tbg_origins.monetary_issuance TO tbg_origins_runtime;

-- A fixed pool authorized before any payout (an encounter, an event, a merchant).
CREATE TABLE tbg_origins.issuance_budgets (
    budget_key text COLLATE "C" PRIMARY KEY CHECK (length(budget_key) BETWEEN 1 AND 160),
    world_id bigint NOT NULL CHECK (world_id > 0),
    source text COLLATE "C" NOT NULL CHECK (source ~ '^[a-z][a-z0-9_]{0,63}$'),
    authorized bigint NOT NULL CHECK (authorized > 0),
    issued bigint NOT NULL DEFAULT 0 CHECK (issued >= 0 AND issued <= authorized),
    state text NOT NULL DEFAULT 'Open' CHECK (state IN ('Open', 'Closed')),
    opened_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz
);
GRANT SELECT, INSERT ON tbg_origins.issuance_budgets TO tbg_origins_runtime;
GRANT UPDATE (issued, state) ON tbg_origins.issuance_budgets TO tbg_origins_runtime;

-- Reconciliation never mints to fix a gap; it records the gap here for investigation.
CREATE TABLE tbg_origins.monetary_divergences (
    divergence_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    world_id bigint NOT NULL,
    detected_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    kind text COLLATE "C" NOT NULL CHECK (kind ~ '^[a-z][a-z0-9_]{0,63}$'),
    account_ref text NOT NULL,
    expected bigint NOT NULL,
    actual bigint NOT NULL
);
GRANT SELECT, INSERT ON tbg_origins.monetary_divergences TO tbg_origins_runtime;

-- A reservation names the operation it holds coins for.
ALTER TABLE tbg_origins.resource_reservations ADD COLUMN operation_id uuid;
