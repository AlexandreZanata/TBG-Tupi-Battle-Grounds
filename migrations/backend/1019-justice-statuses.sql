-- ADR-0063: complete justice statuses (Citizen, Vigilante, Outsider, Fugitive, Bandit)
-- and include Fugitives alongside Bandits on the wanted board.

ALTER TABLE tbg_origins.criminal_records
    DROP CONSTRAINT IF EXISTS criminal_records_reputation_check;

ALTER TABLE tbg_origins.criminal_records
    ADD CONSTRAINT criminal_records_reputation_check
    CHECK (reputation IN ('citizen', 'vigilante', 'outsider', 'fugitive', 'bandit'));

DROP INDEX IF EXISTS tbg_origins.criminal_records_wanted;

CREATE INDEX criminal_records_wanted
    ON tbg_origins.criminal_records (
        world_id,
        (reputation = 'bandit') DESC,
        streak_kills DESC,
        remaining_s DESC,
        character_id
    )
    WHERE reputation IN ('fugitive', 'bandit');
