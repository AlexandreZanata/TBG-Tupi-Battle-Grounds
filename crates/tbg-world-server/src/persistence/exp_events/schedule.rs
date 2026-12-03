//! Materialize stable UTC occurrence IDs from local calendar rules using PostgreSQL tzdata.

use tbg_world_backend::world_events::seasonal::{SeasonalDefinition, SeasonalSchedule};
use tokio_postgres::Transaction;

use crate::persistence::{StorageError, statement_failure};

pub(super) async fn materialize(
    tx: &Transaction<'_>,
    definition: &SeasonalDefinition,
    revision: i32,
    boss: Option<String>,
) -> Result<(), StorageError> {
    let encoded = serde_json::to_string(definition).map_err(|_| StorageError::Incompatible)?;
    let prepare =
        i32::try_from(definition.preparation_seconds).map_err(|_| StorageError::Incompatible)?;
    match &definition.schedule {
        SeasonalSchedule::Manual => {}
        SeasonalSchedule::Fixed {
            starts_at,
            duration_days,
        } => {
            tx.execute(
                FIXED,
                &[
                    &definition.id,
                    &revision,
                    &encoded,
                    &prepare,
                    starts_at,
                    &i32::from(*duration_days),
                    &boss,
                ],
            )
            .await
            .map_err(statement_failure)?;
        }
        schedule => {
            let (tz, frequency, step, weekday, month, day, duration, horizon) = match schedule {
                SeasonalSchedule::Weekly {
                    timezone,
                    weekday,
                    duration_days,
                } => (
                    timezone,
                    "week",
                    "7 days",
                    i32::from(*weekday),
                    1,
                    1,
                    *duration_days,
                    "2 weeks",
                ),
                SeasonalSchedule::Monthly {
                    timezone,
                    day,
                    duration_days,
                } => (
                    timezone,
                    "month",
                    "1 month",
                    1,
                    1,
                    i32::from(*day),
                    *duration_days,
                    "3 months",
                ),
                SeasonalSchedule::Annual {
                    timezone,
                    month,
                    day,
                    duration_days,
                } => (
                    timezone,
                    "year",
                    "1 year",
                    1,
                    i32::from(*month),
                    i32::from(*day),
                    *duration_days,
                    "8 years",
                ),
                _ => return Err(StorageError::Incompatible),
            };
            tx.execute(
                RECURRING,
                &[
                    &definition.id,
                    &revision,
                    &encoded,
                    &prepare,
                    tz,
                    &frequency,
                    &step,
                    &weekday,
                    &month,
                    &day,
                    &i32::from(duration),
                    &horizon,
                    &boss,
                ],
            )
            .await
            .map_err(statement_failure)?;
        }
    }
    Ok(())
}

// C020: missing civil dates are skipped. The duration spans local calendar
// days, so both UTC boundaries reflect the offset that applies to that day.
const RECURRING: &str = "
WITH rule AS MATERIALIZED (
    SELECT name AS tz FROM pg_timezone_names WHERE name = $5::text
), anchors AS (
    SELECT tz, i AS p
    FROM rule
    CROSS JOIN LATERAL generate_series(
        date_trunc($6::text, (now() AT TIME ZONE tz) - interval '35 days'),
        date_trunc($6::text, now() AT TIME ZONE tz) + $12::text::interval,
        $7::text::interval
    ) AS input(i)
), candidate AS (
    SELECT tz, p + CASE $6::text
        WHEN 'week' THEN make_interval(days => $8::integer - 1)
        WHEN 'month' THEN make_interval(days => $10::integer - 1)
        ELSE make_interval(months => $9::integer - 1, days => $10::integer - 1)
    END AS local_start
    FROM anchors
), slots AS (
    SELECT DISTINCT local_start AT TIME ZONE tz AS start_time,
        (local_start + make_interval(days => $11::integer)) AT TIME ZONE tz AS end_time
    FROM candidate
    WHERE $6::text = 'week' OR
        (extract(day FROM local_start) = $10::integer
            AND ($6::text = 'month' OR extract(month FROM local_start) = $9::integer))
), near AS (
    SELECT * FROM slots WHERE end_time > now() - interval '1 day' AND start_time <= now()
    UNION ALL
    (SELECT * FROM slots WHERE start_time > now() ORDER BY start_time LIMIT 1)
)
INSERT INTO tbg_origins.world_event_occurrences
    (world_id,event_id,occurrence_id,state,starts_at,ends_at,prepares_at,content_revision,seasonal_definition,boss_definition)
SELECT 1,$1,extract(epoch FROM start_time)::bigint,'Scheduled',start_time,end_time,
    start_time - make_interval(secs=>$4::integer),$2,$3::text::jsonb,$13::text::jsonb
FROM near WHERE start_time >= timestamptz '1970-01-01 00:00Z' + interval '1 second'
ON CONFLICT (world_id,event_id,occurrence_id) DO UPDATE
SET content_revision=excluded.content_revision,
    seasonal_definition=excluded.seasonal_definition,boss_definition=excluded.boss_definition,
    ends_at=excluded.ends_at,prepares_at=excluded.prepares_at
WHERE world_event_occurrences.state IN ('Scheduled','Preparing')
    AND world_event_occurrences.content_revision <> excluded.content_revision";

const FIXED: &str = "
WITH input AS (
    SELECT CASE WHEN pg_input_is_valid($5::text,'timestamp with time zone')
        THEN $5::text::timestamptz END AS start_time
)
INSERT INTO tbg_origins.world_event_occurrences
    (world_id,event_id,occurrence_id,state,starts_at,ends_at,prepares_at,content_revision,seasonal_definition,boss_definition)
SELECT 1,$1,extract(epoch FROM start_time)::bigint,'Scheduled',start_time,
    start_time + make_interval(secs => $6::integer * 86400),
    start_time - make_interval(secs => $4::integer),$2,$3::text::jsonb,$7::text::jsonb
FROM input WHERE start_time >= timestamptz '1970-01-01 00:00Z' + interval '1 second'
ON CONFLICT (world_id,event_id,occurrence_id) DO UPDATE
SET content_revision=excluded.content_revision,
    seasonal_definition=excluded.seasonal_definition,boss_definition=excluded.boss_definition,
    ends_at=excluded.ends_at,prepares_at=excluded.prepares_at
WHERE world_event_occurrences.state IN ('Scheduled','Preparing')
    AND world_event_occurrences.content_revision <> excluded.content_revision";
