-- EXP09-12: durable checkpoints, effective damage and immutable settlement rights.
CREATE TABLE tbg_origins.world_boss_encounters (
    encounter_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    world_id bigint NOT NULL DEFAULT 1 REFERENCES tbg_origins.worlds (world_id),
    region_id bigint NOT NULL,
    boss_key text COLLATE "C" NOT NULL CHECK (boss_key ~ '^[a-z][a-z0-9_]{0,63}$'),
    event_id text COLLATE "C",
    occurrence_id bigint,
    state text NOT NULL DEFAULT 'Requested' CHECK (state IN (
        'Requested', 'Active', 'Settling', 'Completed', 'Failed', 'Cancelled'
    )),
    cancel_requested boolean NOT NULL DEFAULT false,
    requested_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    started_at timestamptz,
    ends_at timestamptz,
    completed_at timestamptz,
    catalog_json jsonb,
    snapshot_json jsonb,
    total_damage bigint NOT NULL DEFAULT 0 CHECK (total_damage >= 0),
    eligible_damage bigint NOT NULL DEFAULT 0 CHECK (eligible_damage >= 0 AND eligible_damage <= total_damage),
    authorized_coins bigint NOT NULL DEFAULT 0 CHECK (authorized_coins >= 0),
    FOREIGN KEY (world_id, region_id) REFERENCES tbg_origins.regions,
    FOREIGN KEY (world_id, event_id, occurrence_id) REFERENCES tbg_origins.world_event_occurrences,
    UNIQUE (world_id, event_id, occurrence_id, boss_key),
    CHECK ((event_id IS NULL) = (occurrence_id IS NULL)),
    CHECK ((catalog_json IS NULL) = (snapshot_json IS NULL)),
    CHECK ((started_at IS NULL) = (ends_at IS NULL)),
    CHECK (ends_at > started_at)
);
CREATE UNIQUE INDEX world_boss_live_by_region ON tbg_origins.world_boss_encounters (world_id, region_id)
    WHERE state IN ('Requested', 'Active');
CREATE INDEX world_boss_poll ON tbg_origins.world_boss_encounters (encounter_id)
    WHERE state IN ('Requested', 'Active', 'Settling');

CREATE TABLE tbg_origins.world_boss_contributions (
    encounter_id bigint NOT NULL REFERENCES tbg_origins.world_boss_encounters,
    account_key bigint NOT NULL CHECK (account_key <> 0),
    world_id bigint NOT NULL DEFAULT 1,
    character_id bigint NOT NULL,
    clan_id uuid,
    effective_damage bigint NOT NULL CHECK (effective_damage > 0),
    valid_attacks integer NOT NULL CHECK (valid_attacks > 0),
    first_tick integer NOT NULL CHECK (first_tick > 0),
    last_tick integer NOT NULL CHECK (last_tick >= first_tick),
    eligible boolean NOT NULL,
    PRIMARY KEY (encounter_id, account_key),
    UNIQUE (encounter_id, character_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters,
    FOREIGN KEY (world_id, clan_id) REFERENCES tbg_origins.guilds (world_id, guild_id)
);

CREATE TABLE tbg_origins.world_boss_rewards (
    encounter_id bigint NOT NULL,
    character_id bigint NOT NULL,
    amount bigint NOT NULL CHECK (amount >= 0),
    damage_rank smallint NOT NULL CHECK (damage_rank > 0),
    settled_at timestamptz,
    resulting_balance bigint,
    economy_revision bigint,
    PRIMARY KEY (encounter_id, character_id),
    UNIQUE (encounter_id, damage_rank),
    FOREIGN KEY (encounter_id, character_id) REFERENCES tbg_origins.world_boss_contributions (encounter_id, character_id),
    CHECK ((settled_at IS NULL) = (resulting_balance IS NULL)),
    CHECK ((settled_at IS NULL) = (economy_revision IS NULL))
);
CREATE INDEX world_boss_payout_queue ON tbg_origins.world_boss_rewards (encounter_id, character_id)
    WHERE settled_at IS NULL;
CREATE INDEX world_boss_personal_receipt ON tbg_origins.world_boss_rewards (character_id, encounter_id DESC)
    WHERE settled_at IS NOT NULL;

ALTER TABLE tbg_origins.ground_drops ADD COLUMN boss_encounter_id bigint REFERENCES tbg_origins.world_boss_encounters;

GRANT SELECT ON tbg_origins.world_boss_encounters, tbg_origins.world_boss_contributions,
    tbg_origins.world_boss_rewards TO tbg_origins_runtime;
GRANT UPDATE (state, started_at, ends_at, completed_at, catalog_json, snapshot_json,
    total_damage, eligible_damage, authorized_coins) ON tbg_origins.world_boss_encounters TO tbg_origins_runtime;
GRANT INSERT ON tbg_origins.world_boss_contributions, tbg_origins.world_boss_rewards TO tbg_origins_runtime;
GRANT UPDATE (effective_damage, valid_attacks, last_tick, eligible)
    ON tbg_origins.world_boss_contributions TO tbg_origins_runtime;
GRANT UPDATE (settled_at, resulting_balance, economy_revision) ON tbg_origins.world_boss_rewards TO tbg_origins_runtime;
GRANT INSERT (world_id,region_id,boss_key,event_id,occurrence_id)
    ON tbg_origins.world_boss_encounters TO tbg_origins_runtime;
