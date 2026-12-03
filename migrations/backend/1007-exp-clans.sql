-- Extend the existing clan records and membership authority for the Origins preview.
CREATE TABLE tbg_origins.guild_rules (
    world_id bigint PRIMARY KEY REFERENCES tbg_origins.worlds,
    min_name_length smallint NOT NULL DEFAULT 3,
    max_name_length smallint NOT NULL DEFAULT 32,
    min_tag_length smallint NOT NULL DEFAULT 2,
    max_tag_length smallint NOT NULL DEFAULT 5,
    member_limit smallint NOT NULL DEFAULT 30 CHECK (member_limit BETWEEN 1 AND 100),
    creation_fee bigint NOT NULL DEFAULT 0 CHECK (creation_fee >= 0),
    ticket_lifetime_seconds integer NOT NULL DEFAULT 259200 CHECK (ticket_lifetime_seconds BETWEEN 60 AND 604800),
    CHECK (1 <= min_name_length AND min_name_length <= max_name_length AND max_name_length <= 32),
    CHECK (1 <= min_tag_length AND min_tag_length <= max_tag_length AND max_tag_length <= 5)
);
INSERT INTO tbg_origins.guild_rules (world_id)
SELECT world_id FROM tbg_origins.worlds;

ALTER TABLE tbg_origins.guilds DROP CONSTRAINT guilds_name_check;
ALTER TABLE tbg_origins.guilds
    ADD CHECK (length(name) BETWEEN 1 AND 32),
    ADD COLUMN tag text COLLATE "C" CHECK (tag ~ '^[A-Z0-9]{1,5}$'),
    ADD COLUMN description text NOT NULL DEFAULT '' CHECK (octet_length(description) <= 140),
    ADD COLUMN emblem text COLLATE "C" NOT NULL DEFAULT 'default' CHECK (emblem ~ '^[a-z][a-z0-9_-]{0,15}$'),
    ADD COLUMN founder_id bigint,
    ADD COLUMN member_limit smallint NOT NULL DEFAULT 30 CHECK (member_limit BETWEEN 1 AND 100),
    ADD COLUMN applications_open boolean NOT NULL DEFAULT false,
    ADD COLUMN state text NOT NULL DEFAULT 'Active' CHECK (state IN ('Active', 'Dissolved')),
    ADD COLUMN score bigint NOT NULL DEFAULT 0 CHECK (score >= 0),
    ADD COLUMN experience bigint NOT NULL DEFAULT 0 CHECK (experience >= 0),
    ADD COLUMN revision bigint NOT NULL DEFAULT 1 CHECK (revision >= 1),
    ADD FOREIGN KEY (world_id, founder_id) REFERENCES tbg_origins.characters (world_id, character_id);

-- The earlier schema only recorded the current leader.
UPDATE tbg_origins.guilds SET founder_id = leader_id;
ALTER TABLE tbg_origins.guilds ALTER COLUMN founder_id SET NOT NULL;
CREATE UNIQUE INDEX guilds_world_tag_key ON tbg_origins.guilds (world_id, tag) WHERE tag IS NOT NULL;
CREATE INDEX guilds_world_score ON tbg_origins.guilds (world_id, score DESC, guild_id) WHERE state = 'Active';

ALTER TABLE tbg_origins.guild_members DROP CONSTRAINT guild_members_role_check;
ALTER TABLE tbg_origins.guild_members ADD CHECK (role IN ('Leader', 'Officer', 'Member', 'Recruit'));
CREATE UNIQUE INDEX guild_members_one_leader ON tbg_origins.guild_members (guild_id) WHERE role = 'Leader';

CREATE TABLE tbg_origins.guild_tickets (
    ticket_id uuid PRIMARY KEY,
    world_id bigint NOT NULL,
    guild_id uuid NOT NULL,
    character_id bigint NOT NULL,
    issued_by bigint NOT NULL,
    kind text NOT NULL CHECK (kind IN ('Invitation', 'Application')),
    state text NOT NULL DEFAULT 'Pending'
        CHECK (state IN ('Pending', 'Accepted', 'Declined', 'Revoked', 'Expired')),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL CHECK (expires_at > created_at),
    FOREIGN KEY (world_id, guild_id) REFERENCES tbg_origins.guilds (world_id, guild_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters (world_id, character_id),
    FOREIGN KEY (world_id, issued_by) REFERENCES tbg_origins.characters (world_id, character_id)
);
CREATE UNIQUE INDEX guild_tickets_pending_unique ON tbg_origins.guild_tickets (guild_id, character_id, kind)
    WHERE state = 'Pending';
CREATE INDEX guild_tickets_character_pending ON tbg_origins.guild_tickets (world_id, character_id, expires_at)
    WHERE state = 'Pending';

CREATE TABLE tbg_origins.guild_history (
    history_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    world_id bigint NOT NULL,
    guild_id uuid NOT NULL,
    actor_id bigint NOT NULL,
    target_id bigint,
    action text COLLATE "C" NOT NULL CHECK (action ~ '^[a-z_]{1,24}$'),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (world_id, guild_id) REFERENCES tbg_origins.guilds (world_id, guild_id)
);
CREATE INDEX guild_history_recent ON tbg_origins.guild_history (world_id, guild_id, history_id DESC);

GRANT SELECT ON tbg_origins.guild_rules TO tbg_origins_runtime;
GRANT UPDATE (tag, description, emblem, applications_open, state, score, experience, revision)
    ON tbg_origins.guilds TO tbg_origins_runtime;
GRANT SELECT, INSERT ON tbg_origins.guild_tickets, tbg_origins.guild_history TO tbg_origins_runtime;
GRANT UPDATE (state) ON tbg_origins.guild_tickets TO tbg_origins_runtime;
