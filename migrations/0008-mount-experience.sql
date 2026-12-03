-- ADR-0031 each mount of a character keeps its own experience. A value only
-- grows, so the runtime writes it as a monotonic maximum per (character, mount).
CREATE TABLE tbg_origins.mount_experience (
    world_id bigint NOT NULL,
    character_id bigint NOT NULL,
    mount_content_id text COLLATE "C" NOT NULL
        CHECK (mount_content_id ~ '^[a-z][a-z0-9_-]{0,63}$'),
    experience bigint NOT NULL
        CHECK (experience >= 0 AND experience <= 4294967295),
    PRIMARY KEY (world_id, character_id, mount_content_id),
    FOREIGN KEY (world_id, character_id) REFERENCES tbg_origins.characters
);

-- Everything earned before this rule was earned on the starter mount, which is
-- the mount content each character row records.
INSERT INTO tbg_origins.mount_experience (world_id, character_id, mount_content_id, experience)
SELECT c.world_id, c.character_id, c.mount_content_id, l.experience
FROM tbg_origins.characters c
JOIN tbg_origins.character_locations l USING (world_id, character_id)
WHERE l.experience > 0;

-- Databases with the backend schema record the same starter value in
-- character_progression.xp and leave character_locations.experience frozen.
DO $$
BEGIN
    IF to_regclass('tbg_origins.character_progression') IS NOT NULL THEN
        EXECUTE $backfill$
            INSERT INTO tbg_origins.mount_experience
                (world_id, character_id, mount_content_id, experience)
            SELECT c.world_id, c.character_id, c.mount_content_id, LEAST(p.xp, 4294967295)
            FROM tbg_origins.characters c
            JOIN tbg_origins.character_progression p USING (world_id, character_id)
            WHERE p.xp > 0
            ON CONFLICT (world_id, character_id, mount_content_id) DO UPDATE
                SET experience = GREATEST(tbg_origins.mount_experience.experience,
                                          EXCLUDED.experience)
        $backfill$;
    END IF;
END
$$;

GRANT SELECT, INSERT ON tbg_origins.mount_experience TO tbg_origins_runtime;
GRANT UPDATE (experience) ON tbg_origins.mount_experience TO tbg_origins_runtime;
