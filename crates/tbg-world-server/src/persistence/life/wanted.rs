//! ECO06 wanted board: the bandits by notoriety and remaining time, ten per page, with the
//! region they were last seen in. Never a position.
use tbg_world_protocol::MAX_WANTED_ROWS;
use tokio_postgres::GenericClient;

use crate::persistence::{StorageError, statement_failure};

/// One bandit as stored; the authority adds notoriety and whether they are online.
pub(crate) struct Bandit {
    pub character: u64,
    pub name: String,
    pub streak_kills: u16,
    pub remaining_s: u32,
    pub region: i64,
    pub illegal_kills: u32,
}

/// One page of the board and the number of pages.
pub(crate) async fn page(
    db: &impl GenericClient,
    page: u8,
) -> Result<(u8, Vec<Bandit>), StorageError> {
    let per_page = MAX_WANTED_ROWS as i64;
    let rows = db
        .query(
            "SELECT r.character_id,
                COALESCE(a.display_name, 'Explorador ' || r.character_id),
                r.streak_kills, r.remaining_s, COALESCE(r.last_region_id, 0), r.illegal_kills,
                count(*) OVER ()
             FROM tbg_origins.criminal_records r
             LEFT JOIN tbg_origins.account_characters a
               ON a.world_id = r.world_id AND a.character_id = r.character_id
             WHERE r.world_id = 1 AND r.reputation = 'bandit' AND r.remaining_s > 0
             ORDER BY r.streak_kills DESC, r.remaining_s DESC, r.character_id
             LIMIT $1 OFFSET $2",
            &[&per_page, &(i64::from(page) * per_page)],
        )
        .await
        .map_err(statement_failure)?;
    let total = rows.first().map_or(0, |r| r.get::<_, i64>(6));
    let pages = u8::try_from((total + per_page - 1) / per_page).unwrap_or(u8::MAX);
    let bandits = rows
        .into_iter()
        .filter_map(|r| {
            Some(Bandit {
                character: u64::try_from(r.get::<_, i64>(0)).ok()?,
                name: r.get(1),
                streak_kills: u16::try_from(r.get::<_, i32>(2)).unwrap_or(u16::MAX),
                remaining_s: u32::try_from(r.get::<_, i32>(3)).unwrap_or(0),
                region: r.get(4),
                illegal_kills: u32::try_from(r.get::<_, i64>(5)).unwrap_or(u32::MAX),
            })
        })
        .collect();
    Ok((pages, bandits))
}
