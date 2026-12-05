-- A world keeps its climate identity and the origin of its weather field when its clock is retimed.
CREATE TABLE tbg_origins.world_climate (
    world_id bigint PRIMARY KEY REFERENCES tbg_origins.worlds,
    climate_seed bytea NOT NULL CHECK (octet_length(climate_seed) = 8),
    world_epoch_utc_ms bigint NOT NULL CHECK (world_epoch_utc_ms >= 0),
    clock_epoch_utc_ms bigint NOT NULL CHECK (clock_epoch_utc_ms >= world_epoch_utc_ms),
    clock_phase_virtual_ms bigint NOT NULL CHECK (clock_phase_virtual_ms >= 0),
    day_duration_ms integer NOT NULL CHECK (day_duration_ms BETWEEN 60000 AND 604800000),
    algorithm_version integer NOT NULL CHECK (algorithm_version BETWEEN 1 AND 65535),
    config_revision bigint NOT NULL CHECK (config_revision BETWEEN 1 AND 4294967295)
);

GRANT SELECT ON tbg_origins.world_climate TO tbg_origins_runtime;
