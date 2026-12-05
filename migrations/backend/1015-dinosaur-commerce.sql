-- ADR-0052: dinosaur commerce. Experience moves from coats to individuals, the
-- one-individual-per-coat index goes, ranch stock is custody without an owner, and every
-- change of hands is recorded once. Applied once by `tbg-world-server migrate`; the ranch
-- policy seeds its families and first stock in Rust after it.

-- Each owned individual keeps its own experience. The value only grows.
CREATE TABLE tbg_origins.mount_instance_experience (
    instance_id bigint PRIMARY KEY REFERENCES tbg_origins.mount_instances (instance_id),
    world_id bigint NOT NULL,
    experience bigint NOT NULL CHECK (experience >= 0 AND experience <= 4294967295)
);

-- Before this migration a coat had at most one individual per owner, so the coat row is
-- exactly that individual's experience.
INSERT INTO tbg_origins.mount_instance_experience (instance_id, world_id, experience)
SELECT m.instance_id, m.world_id, e.experience
FROM tbg_origins.mount_instances m
JOIN tbg_origins.mount_experience e
  ON e.world_id = m.world_id AND e.character_id = m.owner_character_id
 AND e.mount_content_id = m.mount_content_id
WHERE m.owner_character_id IS NOT NULL AND e.experience > 0;

-- The starter line also lives in character_locations (preview databases) and
-- character_progression (backend databases); its individual keeps the largest value.
INSERT INTO tbg_origins.mount_instance_experience (instance_id, world_id, experience)
SELECT m.instance_id, m.world_id, LEAST(GREATEST(l.experience, COALESCE(p.xp, 0)), 4294967295)
FROM tbg_origins.mount_instances m
JOIN tbg_origins.characters c
  ON c.world_id = m.world_id AND c.character_id = m.owner_character_id
 AND c.mount_content_id = m.mount_content_id
JOIN tbg_origins.character_locations l
  ON l.world_id = m.world_id AND l.character_id = m.owner_character_id
LEFT JOIN tbg_origins.character_progression p
  ON p.world_id = m.world_id AND p.character_id = m.owner_character_id
WHERE GREATEST(l.experience, COALESCE(p.xp, 0)) > 0
ON CONFLICT (instance_id) DO UPDATE
    SET experience = GREATEST(tbg_origins.mount_instance_experience.experience,
                              EXCLUDED.experience);

GRANT SELECT, INSERT ON tbg_origins.mount_instance_experience TO tbg_origins_runtime;
GRANT UPDATE (experience) ON tbg_origins.mount_instance_experience TO tbg_origins_runtime;

-- Ranch stock is an individual in the ranch's custody: no owner until a purchase.
ALTER TABLE tbg_origins.mount_instances DROP CONSTRAINT mount_instances_origin_check;
ALTER TABLE tbg_origins.mount_instances DROP CONSTRAINT mount_instances_ownership_check;
ALTER TABLE tbg_origins.mount_instances DROP CONSTRAINT mount_instances_check;
ALTER TABLE tbg_origins.mount_instances
    ADD CONSTRAINT mount_instances_origin_check
        CHECK (origin IN ('starter', 'legacy', 'grant', 'ranch')),
    ADD CONSTRAINT mount_instances_ownership_check
        CHECK (ownership IN ('owned', 'stabled', 'escrowed', 'transferred', 'stocked')),
    ADD CONSTRAINT mount_instances_custody_check
        CHECK ((owner_character_id IS NULL) = (ownership IN ('escrowed', 'transferred', 'stocked')));

-- Experience is per individual now, so a character may own several of one coat.
DROP INDEX tbg_origins.mount_instances_one_per_coat;
CREATE INDEX mount_instances_owner
    ON tbg_origins.mount_instances (world_id, owner_character_id)
    WHERE owner_character_id IS NOT NULL;
-- Custody may change; genes, seed and origin stay immutable for the runtime.
GRANT UPDATE (owner_character_id, ownership) ON tbg_origins.mount_instances
    TO tbg_origins_runtime;

-- Every change of hands, append-only. Sequence 1 is how the individual entered the world.
CREATE TABLE tbg_origins.mount_ownership_history (
    instance_id bigint NOT NULL REFERENCES tbg_origins.mount_instances (instance_id),
    sequence integer NOT NULL CHECK (sequence > 0),
    world_id bigint NOT NULL,
    from_character_id bigint,
    to_character_id bigint,
    custody text NOT NULL CHECK (custody IN ('owned', 'stabled', 'stocked', 'escrowed', 'transferred')),
    cause text NOT NULL
        CHECK (cause IN ('starter', 'legacy', 'grant', 'ranch_stock', 'ranch_purchase')),
    operation_id uuid,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (instance_id, sequence)
);
INSERT INTO tbg_origins.mount_ownership_history
    (instance_id, sequence, world_id, from_character_id, to_character_id, custody, cause,
     recorded_at)
SELECT instance_id, 1, world_id, NULL, owner_character_id, ownership, origin, created_at
FROM tbg_origins.mount_instances;
GRANT SELECT, INSERT ON tbg_origins.mount_ownership_history TO tbg_origins_runtime;

-- One row per ranch family: the restock clock and the stock revision clients compare.
CREATE TABLE tbg_origins.ranch_families (
    world_id bigint NOT NULL,
    ranch_id text COLLATE "C" NOT NULL CHECK (ranch_id ~ '^[a-z][a-z0-9_]{0,63}$'),
    family text COLLATE "C" NOT NULL CHECK (family ~ '^[a-z][a-z0-9_]{0,63}$'),
    next_restock_at timestamptz NOT NULL,
    generated bigint NOT NULL DEFAULT 0 CHECK (generated >= 0),
    revision bigint NOT NULL DEFAULT 1 CHECK (revision >= 1),
    PRIMARY KEY (world_id, ranch_id, family)
);
GRANT SELECT, INSERT ON tbg_origins.ranch_families TO tbg_origins_runtime;
GRANT UPDATE (next_restock_at, generated, revision) ON tbg_origins.ranch_families
    TO tbg_origins_runtime;

-- A listed individual stands in an exhibit slot or waits in the paddock (no slot).
CREATE TABLE tbg_origins.ranch_stock (
    instance_id bigint PRIMARY KEY REFERENCES tbg_origins.mount_instances (instance_id),
    world_id bigint NOT NULL,
    ranch_id text COLLATE "C" NOT NULL,
    family text COLLATE "C" NOT NULL,
    slot_id text COLLATE "C" CHECK (slot_id ~ '^[a-z][a-z0-9-]{0,63}$'),
    state text NOT NULL CHECK (state IN ('listed', 'sold')),
    listed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    sold_at timestamptz,
    buyer_character_id bigint,
    CHECK ((state = 'sold') = (sold_at IS NOT NULL AND buyer_character_id IS NOT NULL)),
    CHECK (state = 'listed' OR slot_id IS NULL),
    FOREIGN KEY (world_id, ranch_id, family) REFERENCES tbg_origins.ranch_families,
    FOREIGN KEY (world_id, buyer_character_id) REFERENCES tbg_origins.characters
);
CREATE UNIQUE INDEX ranch_stock_one_per_slot
    ON tbg_origins.ranch_stock (world_id, ranch_id, slot_id)
    WHERE state = 'listed' AND slot_id IS NOT NULL;
CREATE INDEX ranch_stock_listed
    ON tbg_origins.ranch_stock (world_id, ranch_id, family, instance_id)
    WHERE state = 'listed';
GRANT SELECT, INSERT ON tbg_origins.ranch_stock TO tbg_origins_runtime;
GRANT UPDATE (slot_id, state, sold_at, buyer_character_id) ON tbg_origins.ranch_stock
    TO tbg_origins_runtime;

-- One immutable receipt per character ranch revision: the exact request and what it cost.
-- The ledger operation is derived from (character, revision), so a retry never pays twice.
CREATE TABLE tbg_origins.ranch_receipts (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    revision bigint NOT NULL CHECK (revision > 0),
    ranch_id text COLLATE "C" NOT NULL,
    instance_id bigint NOT NULL UNIQUE REFERENCES tbg_origins.mount_instances (instance_id),
    payment text NOT NULL CHECK (payment IN ('coins', 'materials', 'mixed')),
    price bigint NOT NULL CHECK (price > 0),
    coins bigint NOT NULL CHECK (coins >= 0),
    -- Bundle units paid, and the materials they were: consumed as feed and bedding, never
    -- stock of any merchant.
    units integer NOT NULL CHECK (units >= 0),
    items text[] NOT NULL,
    item_counts integer[] NOT NULL,
    tx_id uuid REFERENCES tbg_origins.wallet_transactions (tx_id),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id, revision),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters,
    CHECK ((coins = 0) = (tx_id IS NULL)),
    CHECK (cardinality(items) = cardinality(item_counts) AND cardinality(items) <= 6),
    CHECK ((payment = 'coins') = (units = 0)),
    CHECK ((units = 0) = (cardinality(items) = 0))
);
GRANT SELECT, INSERT ON tbg_origins.ranch_receipts TO tbg_origins_runtime;
