-- Preserve legacy event occurrences and pin preview schedules to their original content.
ALTER TABLE tbg_origins.world_event_occurrences
    DROP CONSTRAINT world_event_occurrences_state_check,
    ADD CONSTRAINT world_event_occurrences_state_check
        CHECK (state IN ('Scheduled', 'Preparing', 'Active', 'Closing',
                         'Completed', 'Cancelled', 'Ended')),
    ADD COLUMN content_revision integer,
    ADD COLUMN seasonal_definition jsonb,
    ADD COLUMN boss_definition jsonb,
    ADD COLUMN prepares_at timestamptz,
    ADD CONSTRAINT seasonal_event_pin
        CHECK ((content_revision IS NULL AND seasonal_definition IS NULL AND prepares_at IS NULL)
               OR (content_revision > 0 AND seasonal_definition IS NOT NULL
                   AND prepares_at <= starts_at));

CREATE INDEX seasonal_occurrences_status
    ON tbg_origins.world_event_occurrences (world_id, state, starts_at)
    WHERE content_revision IS NOT NULL;

GRANT UPDATE (ends_at, prepares_at, content_revision, seasonal_definition, boss_definition)
    ON tbg_origins.world_event_occurrences TO tbg_origins_runtime;
