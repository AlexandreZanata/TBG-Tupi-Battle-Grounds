-- ADR-0024 durable character experience. Experience only grows, so the
-- runtime writes it as a monotonic maximum outside the location revision fence.
ALTER TABLE tbg_origins.character_locations
    ADD COLUMN experience bigint NOT NULL DEFAULT 0
    CHECK (experience >= 0 AND experience <= 4294967295);
GRANT UPDATE (experience) ON tbg_origins.character_locations TO tbg_origins_runtime;
