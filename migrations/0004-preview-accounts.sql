-- Preview accounts attach to one authoritative character in the persistent world.
CREATE TABLE tbg_origins.preview_accounts (
    world_id bigint NOT NULL DEFAULT 1 CHECK (world_id = 1),
    character_id bigint PRIMARY KEY,
    email text COLLATE "C" UNIQUE CHECK (octet_length(email) BETWEEN 3 AND 254),
    password_phc text CHECK (octet_length(password_phc) BETWEEN 40 AND 256),
    key_digest bytea UNIQUE CHECK (octet_length(key_digest) = 32),
    key_revoked boolean NOT NULL DEFAULT false,
    appearance_id text NOT NULL DEFAULT 'human_base' CHECK (appearance_id ~ '^[a-z][a-z0-9_]{0,63}$'),
    session_digest bytea UNIQUE CHECK (octet_length(session_digest) = 32),
    session_expires timestamptz,
    reset_digest bytea UNIQUE CHECK (octet_length(reset_digest) = 32),
    reset_expires timestamptz,
    CHECK ((email IS NULL) = (password_phc IS NULL)),
    CHECK ((email IS NULL) = (key_digest IS NOT NULL OR key_revoked)),
    CHECK (NOT key_revoked OR key_digest IS NULL),
    CHECK ((session_digest IS NULL) = (session_expires IS NULL)),
    CHECK ((reset_digest IS NULL) = (reset_expires IS NULL)),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
-- Retired client keys cannot enroll a second identity or be reactivated by rotation.
CREATE TABLE tbg_origins.preview_key_history (
    key_digest bytea PRIMARY KEY CHECK (octet_length(key_digest) = 32),
    character_id bigint NOT NULL REFERENCES tbg_origins.preview_accounts
);
GRANT SELECT, INSERT ON tbg_origins.preview_key_history TO tbg_origins_runtime;
CREATE TABLE tbg_origins.preview_pending (
    email text COLLATE "C" PRIMARY KEY CHECK (octet_length(email) BETWEEN 3 AND 254),
    password_phc text NOT NULL CHECK (octet_length(password_phc) BETWEEN 40 AND 256),
    token_digest bytea NOT NULL UNIQUE CHECK (octet_length(token_digest) = 32),
    expires_at timestamptz NOT NULL
);
CREATE INDEX preview_pending_expiry ON tbg_origins.preview_pending (expires_at);
GRANT SELECT, INSERT, DELETE, UPDATE ON tbg_origins.preview_pending TO tbg_origins_runtime;
GRANT SELECT, INSERT ON tbg_origins.preview_accounts TO tbg_origins_runtime;
GRANT UPDATE (password_phc, key_digest, key_revoked, session_digest, session_expires,
              reset_digest, reset_expires, appearance_id)
    ON tbg_origins.preview_accounts TO tbg_origins_runtime;
