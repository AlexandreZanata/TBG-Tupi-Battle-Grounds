-- Backend runtime wiring extensions (BE25 / BE24 §3.5 Option A):
--   * operation_watermarks: durable per-actor 24 h idempotency watermark (BE012-I04)
--   * account_recovery_tokens: single-use SHA-256 hashed password recovery tokens
--   * account_mutes: durable chat mute expiration and audit reason
--   * item_definitions.bind_policy: declarative bind rule mirrored from items.json
-- All additions are additive on top of 1004-1005. content_revisions and
-- item_definitions remain migrator-only for writes.

CREATE TABLE tbg_origins.operation_watermarks (
    actor_id text PRIMARY KEY,
    watermark_op_id uuid NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE tbg_origins.account_recovery_tokens (
    token_hash bytea PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    account_id bigint NOT NULL REFERENCES tbg_origins.accounts (account_id),
    expires_at timestamptz NOT NULL,
    used_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK (expires_at > created_at)
);
CREATE INDEX idx_account_recovery_tokens_account
    ON tbg_origins.account_recovery_tokens (account_id);
CREATE INDEX idx_account_recovery_tokens_expiry
    ON tbg_origins.account_recovery_tokens (expires_at)
    WHERE used_at IS NULL;

CREATE TABLE tbg_origins.account_mutes (
    account_id bigint PRIMARY KEY REFERENCES tbg_origins.accounts (account_id),
    muted_until timestamptz NOT NULL,
    reason text NOT NULL DEFAULT '' CHECK (length(reason) <= 500),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

ALTER TABLE tbg_origins.item_definitions
    ADD COLUMN bind_policy text NOT NULL DEFAULT 'None'
    CHECK (bind_policy IN ('None', 'BindOnPickup', 'BindOnEquip'));

CREATE INDEX idx_operation_receipts_actor_created
    ON tbg_origins.operation_receipts (actor_id, created_at);

-- Least privilege for the runtime role (matching 0001-0003 and 1004-1005).
-- Nothing is granted to PUBLIC; item_definitions and content_revisions remain
-- SELECT-only for tbg_origins_runtime.
GRANT SELECT, INSERT ON tbg_origins.operation_watermarks,
    tbg_origins.account_recovery_tokens,
    tbg_origins.account_mutes TO tbg_origins_runtime;

GRANT UPDATE (watermark_op_id, updated_at)
    ON tbg_origins.operation_watermarks TO tbg_origins_runtime;

GRANT UPDATE (used_at), DELETE
    ON tbg_origins.account_recovery_tokens TO tbg_origins_runtime;

GRANT UPDATE (muted_until, reason, updated_at), DELETE
    ON tbg_origins.account_mutes TO tbg_origins_runtime;
