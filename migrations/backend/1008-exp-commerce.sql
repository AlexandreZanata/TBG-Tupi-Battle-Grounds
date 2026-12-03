-- Durable stock, per-character limits, and pinned timed crafting for EXP commerce.
-- Catalog-legacy single-item NPC offers still use npc_shop_stock.
CREATE TABLE tbg_origins.npc_exchange_stock (
    world_id bigint NOT NULL REFERENCES tbg_origins.worlds (world_id),
    shop_id text COLLATE "C" NOT NULL,
    offer_id text COLLATE "C" NOT NULL,
    remaining integer NOT NULL CHECK (remaining >= 0),
    restocked_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (world_id, shop_id, offer_id)
);

CREATE TABLE tbg_origins.npc_exchange_limits (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    shop_id text COLLATE "C" NOT NULL,
    offer_id text COLLATE "C" NOT NULL,
    lifetime_count bigint NOT NULL DEFAULT 0 CHECK (lifetime_count >= 0),
    utc_day date NOT NULL,
    day_count bigint NOT NULL DEFAULT 0 CHECK (day_count >= 0),
    PRIMARY KEY (world_id, character_id, shop_id, offer_id),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

CREATE TABLE tbg_origins.crafting_recipe_unlocks (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    recipe_id text COLLATE "C" NOT NULL,
    unlocked_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (world_id, character_id, recipe_id),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

CREATE TABLE tbg_origins.crafting_jobs (
    operation_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    recipe_id text COLLATE "C" NOT NULL,
    recipe_revision bigint NOT NULL CHECK (recipe_revision > 0),
    output_json jsonb NOT NULL,
    fee_paid bigint NOT NULL CHECK (fee_paid >= 0),
    started_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    available_at timestamptz NOT NULL,
    completed_at timestamptz,
    delivered_at timestamptz,
    CHECK (available_at > started_at),
    CHECK (completed_at IS NULL OR completed_at >= available_at),
    CHECK (delivered_at IS NULL OR (completed_at IS NOT NULL AND delivered_at >= completed_at)),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

CREATE UNIQUE INDEX crafting_one_open_job_per_character
    ON tbg_origins.crafting_jobs (world_id, character_id)
    WHERE delivered_at IS NULL;
CREATE INDEX crafting_jobs_character_history
    ON tbg_origins.crafting_jobs (world_id, character_id, started_at);

GRANT SELECT, INSERT ON tbg_origins.npc_exchange_stock,
    tbg_origins.npc_exchange_limits, tbg_origins.crafting_jobs TO tbg_origins_runtime;
GRANT SELECT ON tbg_origins.crafting_recipe_unlocks TO tbg_origins_runtime;
GRANT UPDATE (remaining, restocked_at) ON tbg_origins.npc_exchange_stock TO tbg_origins_runtime;
GRANT UPDATE (lifetime_count, utc_day, day_count)
    ON tbg_origins.npc_exchange_limits TO tbg_origins_runtime;
GRANT UPDATE (completed_at, delivered_at) ON tbg_origins.crafting_jobs TO tbg_origins_runtime;
