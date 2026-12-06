-- ADR-0055: per-individual cosmetic mount customization (skins and saddle finishes).
-- Functional saddles and armor remain owned exclusively by ECO05 (tbg_origins.mount_equipment).
-- Uncustomized individuals need no backfill.

CREATE TABLE tbg_origins.mount_unlocked_skins (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    skin_id text COLLATE "C" NOT NULL CHECK (skin_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    unlocked_at timestamptz NOT NULL DEFAULT transaction_timestamp(),
    PRIMARY KEY (world_id, character_id, skin_id),
    FOREIGN KEY (world_id, character_id)
        REFERENCES tbg_origins.characters (world_id, character_id)
);

CREATE TABLE tbg_origins.mount_instance_styles (
    world_id bigint NOT NULL,
    mount_instance_id bigint PRIMARY KEY REFERENCES tbg_origins.mount_instances (instance_id),
    revision bigint NOT NULL DEFAULT 1 CHECK (revision >= 1),
    skin_id text COLLATE "C" CHECK (skin_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    saddle_skin_id text COLLATE "C" CHECK (saddle_skin_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    updated_at timestamptz NOT NULL DEFAULT transaction_timestamp()
);

CREATE INDEX mount_instance_styles_world
    ON tbg_origins.mount_instance_styles (world_id, mount_instance_id);

-- ADR-0055: cosmetic styles follow the current owner's entitlements; transferring custody
-- of an individual clears its applied style so the buyer receives the animal unpainted.
CREATE FUNCTION tbg_origins.clear_mount_style_on_transfer() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog
AS $$
BEGIN
    DELETE FROM tbg_origins.mount_instance_styles
    WHERE mount_instance_id = NEW.instance_id;
    RETURN NEW;
END
$$;
REVOKE ALL ON FUNCTION tbg_origins.clear_mount_style_on_transfer() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION tbg_origins.clear_mount_style_on_transfer() TO tbg_origins_runtime;
CREATE TRIGGER mount_instances_clear_style_on_transfer
    AFTER UPDATE OF owner_character_id ON tbg_origins.mount_instances
    FOR EACH ROW
    WHEN (OLD.owner_character_id IS DISTINCT FROM NEW.owner_character_id)
    EXECUTE FUNCTION tbg_origins.clear_mount_style_on_transfer();

GRANT SELECT, INSERT ON tbg_origins.mount_unlocked_skins TO tbg_origins_runtime;
GRANT SELECT, INSERT, DELETE ON tbg_origins.mount_instance_styles TO tbg_origins_runtime;
GRANT UPDATE (revision, skin_id, saddle_skin_id, updated_at)
    ON tbg_origins.mount_instance_styles TO tbg_origins_runtime;
