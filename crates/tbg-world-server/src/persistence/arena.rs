//! PostgreSQL persistence for Ancestral Arena statistics (`ADR-0070`, `C015`): a finished
//! bout is written once by its deterministic key, and only a first write moves the fighters'
//! win, loss, draw and knockout counts. Nothing here pays, wears or loots.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};
use tbg_world_protocol::ArenaRecord;
use tokio_postgres::{Client, GenericClient};

use crate::persistence::{StorageError, commit_failure, statement_failure, uuid_text};

/// One finished bout, as the authority reported it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BoutSettle {
    pub region_id: i64,
    /// The region run, the bout id and its start tick: unique for one bout in one world.
    pub run: u128,
    pub bout: u32,
    pub started_tick: u64,
    pub group: bool,
    pub sides: [Vec<i64>; 2],
    pub winner: Option<u8>,
    /// `(knocked, by)` in the order they fell.
    pub knockouts: Vec<(i64, Option<i64>)>,
    pub duration_ticks: u64,
}

impl BoutSettle {
    fn key(&self) -> String {
        let mut hash = Sha256::new();
        hash.update(format!(
            "TBG-ARENA-BOUT:{}:{:032x}:{}:{}",
            self.region_id, self.run, self.bout, self.started_tick
        ));
        let digest = hash.finalize();
        let mut raw = [0u8; 16];
        raw.copy_from_slice(&digest[..16]);
        raw[6] = (raw[6] & 0x0f) | 0x50;
        raw[8] = (raw[8] & 0x3f) | 0x80;
        uuid_text(u128::from_be_bytes(raw))
    }

    /// Per fighter: (wins, losses, draws, knockouts dealt).
    fn deltas(&self) -> BTreeMap<i64, [i32; 4]> {
        let mut deltas = BTreeMap::new();
        for (side, members) in self.sides.iter().enumerate() {
            let slot = match self.winner {
                None => 2,
                Some(w) if usize::from(w) == side => 0,
                Some(_) => 1,
            };
            for &who in members {
                deltas.entry(who).or_insert([0; 4])[slot] += 1;
            }
        }
        for &(_, by) in &self.knockouts {
            if let Some(by) = by
                && let Some(entry) = deltas.get_mut(&by)
            {
                entry[3] += 1;
            }
        }
        deltas
    }
}

async fn enabled(db: &impl GenericClient) -> Result<bool, StorageError> {
    Ok(db
        .query_one(
            "SELECT to_regclass('tbg_origins.arena_records') IS NOT NULL",
            &[],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

/// The explorer's record; `None` when migration 1022 is not installed.
pub(crate) async fn load(
    db: &impl GenericClient,
    who: i64,
) -> Result<Option<ArenaRecord>, StorageError> {
    if !enabled(db).await? {
        return Ok(None);
    }
    let row = db
        .query_opt(
            "SELECT wins, losses, draws, knockouts FROM tbg_origins.arena_records
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    let count =
        |row: &tokio_postgres::Row, i: usize| u32::try_from(row.get::<_, i32>(i)).unwrap_or(0);
    Ok(Some(row.map_or_else(ArenaRecord::default, |row| {
        ArenaRecord {
            wins: count(&row, 0),
            losses: count(&row, 1),
            draws: count(&row, 2),
            knockouts: count(&row, 3),
        }
    })))
}

/// Write one finished bout and, the first time only, move its fighters' records. Returns
/// whether this call wrote it (a replay after an unknown outcome returns `false`).
pub(crate) async fn settle(client: &mut Client, bout: BoutSettle) -> Result<bool, StorageError> {
    if !enabled(client).await? {
        return Ok(false);
    }
    let tx = client.transaction().await.map_err(statement_failure)?;
    let kind = if bout.group { "group" } else { "duel" };
    let winner = bout.winner.map(i16::from);
    let knockouts = i16::try_from(bout.knockouts.len()).unwrap_or(i16::MAX);
    let duration = i64::try_from(bout.duration_ticks).unwrap_or(i64::MAX);
    let written = tx
        .execute(
            "INSERT INTO tbg_origins.arena_bouts
                 (world_id, bout_key, region_id, kind, side_a, side_b, winner, knockouts,
                  duration_ticks)
             VALUES (1, $1::text::uuid, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (world_id, bout_key) DO NOTHING",
            &[
                &bout.key(),
                &bout.region_id,
                &kind,
                &bout.sides[0],
                &bout.sides[1],
                &winner,
                &knockouts,
                &duration,
            ],
        )
        .await
        .map_err(statement_failure)?;
    if written == 1 {
        for (who, [wins, losses, draws, dealt]) in bout.deltas() {
            tx.execute(
                "INSERT INTO tbg_origins.arena_records
                     (world_id, character_id, wins, losses, draws, knockouts)
                 VALUES (1, $1, $2, $3, $4, $5)
                 ON CONFLICT (world_id, character_id) DO UPDATE
                 SET wins = arena_records.wins + excluded.wins,
                     losses = arena_records.losses + excluded.losses,
                     draws = arena_records.draws + excluded.draws,
                     knockouts = arena_records.knockouts + excluded.knockouts,
                     updated_at = clock_timestamp()",
                &[&who, &wins, &losses, &draws, &dealt],
            )
            .await
            .map_err(statement_failure)?;
        }
    }
    tx.commit().await.map_err(commit_failure)?;
    Ok(written == 1)
}

#[cfg(test)]
mod tests {
    //! ADR-0070: the bout key is stable and per-fighter deltas follow the result.

    use super::BoutSettle;

    fn bout(winner: Option<u8>) -> BoutSettle {
        BoutSettle {
            region_id: 15,
            run: 7,
            bout: 3,
            started_tick: 1200,
            group: true,
            sides: [vec![1, 2], vec![3]],
            winner,
            knockouts: vec![(3, Some(2)), (1, Some(3))],
            duration_ticks: 900,
        }
    }

    #[test]
    fn arena_bout_key_is_stable_and_distinct() {
        assert_eq!(bout(Some(0)).key(), bout(None).key());
        let mut other = bout(Some(0));
        other.started_tick += 1;
        assert_ne!(other.key(), bout(Some(0)).key());
    }

    #[test]
    fn arena_deltas_follow_the_result() {
        let won = bout(Some(0)).deltas();
        assert_eq!(won[&1], [1, 0, 0, 0]);
        assert_eq!(won[&2], [1, 0, 0, 1]);
        assert_eq!(won[&3], [0, 1, 0, 1]);
        let drawn = bout(None).deltas();
        assert_eq!(drawn[&3], [0, 0, 1, 1]);
    }
}
