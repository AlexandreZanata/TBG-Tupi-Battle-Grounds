ALTER TABLE tbg_origins.farmer_bags ADD COLUMN slots_imported boolean NOT NULL DEFAULT false;

-- Drop state is its own durable receipt. Retries never extend a lifetime or recreate claimed items.
CREATE TABLE tbg_origins.ground_drops (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    world_id bigint NOT NULL DEFAULT 1 CHECK(world_id=1),
    region_id bigint NOT NULL,
    region_run_id uuid NOT NULL,
    spawn_ordinal bigint NOT NULL CHECK(spawn_ordinal>0),
    part smallint NOT NULL CHECK(part>=0),
    x_cm integer NOT NULL, z_cm integer NOT NULL,
    item_id text NOT NULL, quantity integer NOT NULL CHECK(quantity BETWEEN 1 AND 65535),
    rarity smallint NOT NULL CHECK(rarity BETWEEN 0 AND 3),
    radius_cm integer NOT NULL CHECK(radius_cm BETWEEN 1 AND 500),
    expires_at timestamptz NOT NULL,
    claimant bigint,
    claimed_at timestamptz,
    UNIQUE(world_id,region_run_id,spawn_ordinal,part),
    FOREIGN KEY(world_id,region_id) REFERENCES tbg_origins.regions,
    FOREIGN KEY(world_id,claimant) REFERENCES tbg_origins.characters,
    CHECK((claimant IS NULL)=(claimed_at IS NULL))
);
CREATE INDEX ground_drops_nearby ON tbg_origins.ground_drops(region_id, (floor(x_cm/3200.0)::integer), (floor(z_cm/3200.0)::integer),expires_at) WHERE claimant IS NULL;
CREATE INDEX ground_drops_expiry ON tbg_origins.ground_drops(region_id,expires_at) WHERE claimant IS NULL;
GRANT SELECT,INSERT ON tbg_origins.ground_drops TO tbg_origins_runtime;
GRANT UPDATE(claimant,claimed_at) ON tbg_origins.ground_drops TO tbg_origins_runtime;
GRANT USAGE ON SEQUENCE tbg_origins.ground_drops_id_seq TO tbg_origins_runtime;
