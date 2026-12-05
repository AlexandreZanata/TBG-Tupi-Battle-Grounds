-- ADR-0047: an explorer's permanent appearance recipe, chosen at onboarding or once by an
-- existing explorer. No row keeps the legacy baked human (preview_accounts.appearance_id).
-- Non-destructive: no existing table or column changes.
CREATE TABLE tbg_origins.character_appearance (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    -- A schema 1 CharacterAppearance; the server validates it against the shipped catalog.
    recipe bytea NOT NULL CHECK (octet_length(recipe) = 48),
    revision integer NOT NULL CHECK (revision > 0),
    origin text NOT NULL CHECK (origin IN ('onboarding', 'first_customization')),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (world_id, character_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);
-- The identity is permanent: the runtime may record it once and read it, never rewrite it.
GRANT SELECT, INSERT ON tbg_origins.character_appearance TO tbg_origins_runtime;
