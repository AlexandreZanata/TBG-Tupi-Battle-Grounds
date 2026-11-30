-- The migrator installs this marker only in an explicitly selected empty database.
CREATE SCHEMA tbg_origins;

CREATE TABLE tbg_origins.application (
    singleton boolean PRIMARY KEY CHECK (singleton),
    application_id text NOT NULL CHECK (application_id = 'TBG-ORIGINS')
);

CREATE TABLE tbg_origins.schema_migrations (
    version integer PRIMARY KEY CHECK (version > 0),
    checksum bytea NOT NULL CHECK (octet_length(checksum) = 32)
);

-- C015 and C016 define independent location and economy revision domains.
CREATE TABLE tbg_origins.worlds (
    world_id bigint PRIMARY KEY CHECK (world_id > 0),
    catalog_digest bytea NOT NULL CHECK (octet_length(catalog_digest) = 32)
);

CREATE TABLE tbg_origins.regions (
    world_id bigint REFERENCES tbg_origins.worlds NOT NULL,
    region_id bigint CHECK (region_id > 0),
    region_content_id text COLLATE "C" NOT NULL CHECK (region_content_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    PRIMARY KEY (world_id, region_id),
    UNIQUE (world_id, region_content_id)
);

CREATE TABLE tbg_origins.characters (
    world_id bigint REFERENCES tbg_origins.worlds NOT NULL,
    character_id bigint GENERATED ALWAYS AS IDENTITY CHECK (character_id > 0),
    mount_content_id text COLLATE "C" NOT NULL CHECK (mount_content_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    PRIMARY KEY (world_id, character_id)
);

CREATE TABLE tbg_origins.character_locations (
    world_id bigint,
    character_id bigint,
    region_id bigint NOT NULL,
    x_cm integer NOT NULL,
    z_cm integer NOT NULL,
    character_revision bigint NOT NULL CHECK (character_revision > 0),
    checkpoint_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters,
    FOREIGN KEY (world_id, region_id) REFERENCES tbg_origins.regions
);

CREATE TABLE tbg_origins.dev_credentials (
    token_digest bytea PRIMARY KEY CHECK (octet_length(token_digest) = 32),
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    issued_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    CHECK (expires_at > issued_at AND expires_at <= issued_at + interval '24 hours'),
    CHECK (revoked_at IS NULL OR revoked_at >= issued_at),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);

CREATE TABLE tbg_origins.character_balances (
    world_id bigint,
    character_id bigint,
    currency_key text CHECK (currency_key = 'reward_token'),
    balance bigint NOT NULL CHECK (balance >= 0),
    economy_revision bigint NOT NULL CHECK (economy_revision > 0),
    PRIMARY KEY (world_id, character_id, currency_key),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);

CREATE TABLE tbg_origins.transfer_receipts (
    world_id bigint,
    character_id bigint,
    transfer_id uuid,
    source_region_id bigint NOT NULL,
    destination_region_id bigint NOT NULL,
    destination_x_cm integer NOT NULL,
    destination_z_cm integer NOT NULL,
    expected_revision bigint NOT NULL CHECK (expected_revision > 0),
    request_digest bytea NOT NULL CHECK (octet_length(request_digest) = 32),
    disposition text NOT NULL CHECK (disposition IN ('committed', 'aborted')),
    result_region_id bigint NOT NULL,
    result_x_cm integer NOT NULL,
    result_z_cm integer NOT NULL,
    result_revision bigint NOT NULL CHECK (result_revision > 0),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, transfer_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters,
    FOREIGN KEY (world_id, source_region_id) REFERENCES tbg_origins.regions,
    FOREIGN KEY (world_id, destination_region_id) REFERENCES tbg_origins.regions,
    FOREIGN KEY (world_id, result_region_id) REFERENCES tbg_origins.regions,
    CHECK (source_region_id <> destination_region_id),
    CHECK (result_revision::numeric = expected_revision::numeric + 1),
    CHECK (
        (disposition = 'committed' AND result_region_id = destination_region_id
            AND result_x_cm = destination_x_cm AND result_z_cm = destination_z_cm)
        OR (disposition = 'aborted' AND result_region_id = source_region_id)
    )
);

CREATE TABLE tbg_origins.reward_receipts (
    world_id bigint,
    region_run_id uuid CHECK (region_run_id <> '00000000-0000-0000-0000-000000000000'),
    spawn_ordinal bigint CHECK (spawn_ordinal > 0),
    format_version smallint NOT NULL CHECK (format_version = 1),
    origin_region_id bigint NOT NULL,
    catalog_digest bytea NOT NULL CHECK (octet_length(catalog_digest) = 32),
    character_id bigint NOT NULL,
    reward_content_id text COLLATE "C" NOT NULL CHECK (reward_content_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    currency_key text NOT NULL CHECK (currency_key = 'reward_token'),
    delta bigint NOT NULL CHECK (delta > 0),
    request_digest bytea NOT NULL CHECK (octet_length(request_digest) = 32),
    previous_balance bigint NOT NULL CHECK (previous_balance >= 0),
    result_balance bigint NOT NULL CHECK (result_balance >= 0),
    previous_revision bigint NOT NULL CHECK (previous_revision > 0),
    result_revision bigint NOT NULL CHECK (result_revision > 0),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, region_run_id, spawn_ordinal),
    FOREIGN KEY (world_id, character_id, currency_key) REFERENCES tbg_origins.character_balances,
    FOREIGN KEY (world_id, origin_region_id) REFERENCES tbg_origins.regions,
    CHECK (result_balance::numeric = previous_balance::numeric + delta::numeric),
    CHECK (result_revision::numeric = previous_revision::numeric + 1)
);

GRANT USAGE ON SCHEMA tbg_origins TO tbg_origins_runtime;
GRANT SELECT ON tbg_origins.application, tbg_origins.schema_migrations, tbg_origins.worlds,
    tbg_origins.regions, tbg_origins.characters, tbg_origins.character_locations,
    tbg_origins.dev_credentials TO tbg_origins_runtime;
GRANT INSERT (world_id, mount_content_id) ON tbg_origins.characters TO tbg_origins_runtime;
GRANT INSERT ON tbg_origins.character_locations, tbg_origins.dev_credentials,
    tbg_origins.character_balances TO tbg_origins_runtime;
GRANT UPDATE (x_cm, z_cm, character_revision, checkpoint_at) ON tbg_origins.character_locations
    TO tbg_origins_runtime;
GRANT UPDATE (revoked_at) ON tbg_origins.dev_credentials TO tbg_origins_runtime;
