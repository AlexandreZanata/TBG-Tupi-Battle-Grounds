-- One unique namespace for pending email reservations and active public player IDs.
CREATE TABLE tbg_origins.player_identities (
    player_id text COLLATE "C" PRIMARY KEY CHECK (player_id ~ '^[a-z0-9][a-z0-9_-]{2,23}$'),
    display_name text NOT NULL CHECK (char_length(display_name) BETWEEN 2 AND 32
        AND display_name = btrim(display_name) AND display_name !~ '[[:cntrl:]]'),
    world_id bigint NOT NULL DEFAULT 1 CHECK (world_id = 1),
    character_id bigint UNIQUE,
    pending_email text COLLATE "C" UNIQUE REFERENCES tbg_origins.preview_pending (email) ON DELETE CASCADE,
    revision bigint NOT NULL DEFAULT 1 CHECK (revision > 0),
    CHECK ((character_id IS NULL) <> (pending_email IS NULL)),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters (world_id, character_id)
);

GRANT SELECT, INSERT, DELETE ON tbg_origins.player_identities TO tbg_origins_runtime;
GRANT UPDATE (player_id, display_name, character_id, pending_email, revision)
    ON tbg_origins.player_identities TO tbg_origins_runtime;
