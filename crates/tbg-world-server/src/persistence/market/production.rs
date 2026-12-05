//! ECO07 production on a merchant's stock rows: read a row with its stored rate and clock,
//! apply the elapsed-time rule under the caller's row lock, and project a level without
//! writing for a private view. The database clock is the only time source, so production
//! continues across disconnects and restarts and two servers never disagree.
use crate::persistence::{StorageError, statement_failure};
use std::time::{Duration, SystemTime};
use tbg_world_backend::production::{self, Advance, Level, Rate};
use tokio_postgres::{Row, Transaction};

/// The columns `Stock::from_row` reads, after any leading columns the caller selects.
pub(super) const COLUMNS: &str = "remaining_stock, maximum_stock, production_per_hour,
    production_capacity, production_enabled, production_remainder, produced_at,
    clock_timestamp()";

/// One stock row as stored, with the database time it was read at.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stock {
    pub level: Level,
    pub maximum: i32,
    pub rate: Rate,
    produced_at: Option<SystemTime>,
    now: SystemTime,
}

fn millis(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}

impl Stock {
    pub fn from_row(row: &Row, first: usize) -> Result<Self, StorageError> {
        let remaining: Option<i32> = row.get(first);
        let maximum: Option<i32> = row.get(first + 1);
        let (Some(remaining), Some(maximum)) = (remaining, maximum) else {
            return Err(StorageError::Incompatible);
        };
        Ok(Self {
            level: Level {
                remaining,
                remainder: row.get(first + 5),
            },
            maximum,
            rate: Rate {
                per_hour: row.get(first + 2),
                capacity: row.get(first + 3),
                enabled: row.get(first + 4),
            },
            produced_at: row.get(first + 6),
            now: row.get(first + 7),
        })
    }

    /// Elapsed time since the last materialization. A clock read before a concurrent writer
    /// committed counts as zero, never as negative, so nothing is produced twice.
    fn elapsed_ms(&self) -> i64 {
        self.produced_at
            .and_then(|at| self.now.duration_since(at).ok())
            .map_or(0, millis)
    }

    /// The level production has reached now, without writing it.
    pub fn projected(&self) -> Advance {
        production::advance(self.level, self.rate, self.elapsed_ms())
    }

    /// The clock to store with a materialized level: never earlier than the stored one.
    fn clock(&self) -> Option<SystemTime> {
        if self.rate.per_hour == 0 {
            return self.produced_at;
        }
        Some(self.produced_at.map_or(self.now, |at| at.max(self.now)))
    }
}

/// Lock one row of a merchant's stock and bring its production up to date in memory.
pub(super) async fn lock(
    tx: &Transaction<'_>,
    merchant: &str,
    item: &str,
) -> Result<Stock, StorageError> {
    let row = tx
        .query_opt(
            &format!(
                "SELECT {COLUMNS} FROM tbg_origins.npc_shop_stock
                 WHERE world_id = 1 AND shop_id = $1 AND item_id = $2 FOR UPDATE"
            ),
            &[&merchant, &item],
        )
        .await
        .map_err(statement_failure)?
        .ok_or(StorageError::Incompatible)?;
    Stock::from_row(&row, 0)
}

/// Write a locked row's new level: production up to now plus the trade's own change.
pub(super) async fn store(
    tx: &Transaction<'_>,
    merchant: &str,
    item: &str,
    stock: &Stock,
    advanced: Advance,
    remaining: i32,
) -> Result<(), StorageError> {
    tx.execute(
        "UPDATE tbg_origins.npc_shop_stock
         SET remaining_stock = $3, production_remainder = $4,
             produced_total = produced_total + $5, produced_at = $6,
             updated_at = clock_timestamp()
         WHERE world_id = 1 AND shop_id = $1 AND item_id = $2",
        &[
            &merchant,
            &item,
            &remaining,
            &advanced.level.remainder,
            &i64::from(advanced.delta),
            &stock.clock(),
        ],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}
