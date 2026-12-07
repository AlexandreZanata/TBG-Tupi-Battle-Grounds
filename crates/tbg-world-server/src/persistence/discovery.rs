//! PostgreSQL persistence for map discovery bitsets and regional survey chart purchases
//! (`ADR-0064`, `C015`, `C016`): batched async flushes for walked cells and single-transaction
//! savepoint-guarded purchases payable in resources (`wood` + `plant_fiber`) or Tupi Coins
//! (`monetary::fee`) with per-character monotonic revisions and immutable receipts.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};
use tbg_world_backend::{
    error::BackendError,
    ids::Uuid128,
    pg_store::monetary::{self, Coins},
};
use tbg_world_core::ChartCost;
use tbg_world_protocol::{ChartPayment, DiscoveryResult};
use tokio_postgres::{Client, GenericClient, Transaction};

use crate::persistence::{
    StorageError, Wallet, commit_failure, ground::goods, statement_failure, uuid_text,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StoredRegion {
    pub cols: u16,
    pub rows: u16,
    pub visited_bits: Vec<u8>,
    pub charted: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct StoredDiscovery {
    pub revision: u64,
    pub regions: BTreeMap<u16, StoredRegion>,
}

#[derive(Clone, Debug)]
pub(crate) struct FlushBatch {
    pub character: i64,
    pub regions: Vec<(u16, u16, u16, Vec<u8>)>,
}

#[derive(Clone, Debug)]
pub(crate) struct BuyChartRequest {
    pub character: i64,
    pub revision: u64,
    pub region_id: u16,
    pub cols: u16,
    pub rows: u16,
    pub visited_bits: Vec<u8>,
    pub payment: ChartPayment,
    pub cost: ChartCost,
}

#[derive(Clone, Debug)]
pub(crate) struct BuyChartOutcome {
    pub result: DiscoveryResult,
    pub revision: u64,
    pub region_id: u16,
    pub charted: bool,
    pub wallet: Option<Wallet>,
    pub resources_spent: bool,
}

async fn enabled(db: &impl GenericClient) -> Result<bool, StorageError> {
    Ok(db
        .query_one(
            "SELECT to_regclass('tbg_origins.map_discovery') IS NOT NULL",
            &[],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

fn payment_key(payment: ChartPayment) -> &'static str {
    match payment {
        ChartPayment::Resources => "resources",
        ChartPayment::Coins => "coins",
    }
}

fn operation_id(who: i64, revision: i64) -> Result<Uuid128, StorageError> {
    let mut hash = Sha256::new();
    hash.update(format!("TBG-MAP-CHART:{who}:{revision}"));
    let digest = hash.finalize();
    let mut raw = [0u8; 16];
    raw.copy_from_slice(&digest[..16]);
    raw[6] = (raw[6] & 0x0f) | 0x50;
    raw[8] = (raw[8] & 0x3f) | 0x80;
    Uuid128::parse_hyphenated(&uuid_text(u128::from_be_bytes(raw)))
        .map_err(|_| StorageError::Incompatible)
}

/// Load a character's persisted discovery bitsets, chart flags, and purchase revision.
pub(crate) async fn load(
    db: &impl GenericClient,
    who: i64,
) -> Result<StoredDiscovery, StorageError> {
    if !enabled(db).await? {
        return Ok(StoredDiscovery::default());
    }
    let revision = db
        .query_opt(
            "SELECT revision FROM tbg_origins.map_chart_revisions
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .and_then(|r| u64::try_from(r.get::<_, i64>(0)).ok())
        .unwrap_or(0);
    let rows = db
        .query(
            "SELECT region_id, cols, rows, visited_bits, charted
             FROM tbg_origins.map_discovery
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    let mut regions = BTreeMap::new();
    for row in rows {
        let Ok(region_id) = u16::try_from(row.get::<_, i64>(0)) else {
            continue;
        };
        let Ok(cols) = u16::try_from(row.get::<_, i32>(1)) else {
            continue;
        };
        let Ok(rows_n) = u16::try_from(row.get::<_, i32>(2)) else {
            continue;
        };
        let visited_bits: Vec<u8> = row.get(3);
        let charted: bool = row.get(4);
        regions.insert(
            region_id,
            StoredRegion {
                cols,
                rows: rows_n,
                visited_bits,
                charted,
            },
        );
    }
    Ok(StoredDiscovery { revision, regions })
}

/// Persist newly uncovered walked-cell bitsets without disturbing `charted`.
pub(crate) async fn flush(client: &mut Client, batch: FlushBatch) -> Result<(), StorageError> {
    if batch.regions.is_empty() || !enabled(client).await? {
        return Ok(());
    }
    let tx = client.transaction().await.map_err(statement_failure)?;
    for (region_id, cols, rows, bits) in batch.regions {
        tx.execute(
            "INSERT INTO tbg_origins.map_discovery
                 (world_id, character_id, region_id, cols, rows, visited_bits, charted)
             VALUES (1, $1, $2, $3, $4, $5, false)
             ON CONFLICT (world_id, character_id, region_id) DO UPDATE
             SET cols = excluded.cols,
                 rows = excluded.rows,
                 visited_bits = excluded.visited_bits,
                 updated_at = clock_timestamp()",
            &[
                &batch.character,
                &i64::from(region_id),
                &i32::from(cols),
                &i32::from(rows),
                &bits,
            ],
        )
        .await
        .map_err(statement_failure)?;
    }
    tx.commit().await.map_err(commit_failure)
}

async fn replay(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
    region_id: i64,
    payment: &str,
) -> Result<DiscoveryResult, StorageError> {
    let row = tx
        .query_opt(
            "SELECT region_id, payment FROM tbg_origins.map_chart_receipts
             WHERE world_id = 1 AND character_id = $1 AND revision = $2",
            &[&who, &revision],
        )
        .await
        .map_err(statement_failure)?;
    Ok(match row {
        Some(r) if r.get::<_, i64>(0) == region_id && r.get::<_, &str>(1) == payment => {
            DiscoveryResult::Applied
        }
        _ => DiscoveryResult::Conflict,
    })
}

/// Buy one regional survey chart atomically (`C016-I01`, `C016-I02`).
pub(crate) async fn buy_chart(
    client: &mut Client,
    req: BuyChartRequest,
) -> Result<BuyChartOutcome, StorageError> {
    if !enabled(client).await? {
        return Ok(BuyChartOutcome {
            result: DiscoveryResult::Unavailable,
            revision: 0,
            region_id: req.region_id,
            charted: false,
            wallet: None,
            resources_spent: false,
        });
    }
    let mut tx = client.transaction().await.map_err(statement_failure)?;
    tx.execute(
        "INSERT INTO tbg_origins.map_chart_revisions (world_id, character_id, revision)
         VALUES (1, $1, 0) ON CONFLICT (world_id, character_id) DO NOTHING",
        &[&req.character],
    )
    .await
    .map_err(statement_failure)?;
    let stored: i64 = tx
        .query_one(
            "SELECT revision FROM tbg_origins.map_chart_revisions
             WHERE world_id = 1 AND character_id = $1 FOR UPDATE",
            &[&req.character],
        )
        .await
        .map_err(statement_failure)?
        .get(0);
    let stored_u64 = u64::try_from(stored).unwrap_or(0);
    let region_i64 = i64::from(req.region_id);
    let pay_key = payment_key(req.payment);
    let requested = i64::try_from(req.revision).map_err(|_| StorageError::RejectedOperation)?;

    if requested <= stored {
        let result = replay(&tx, req.character, requested, region_i64, pay_key).await?;
        let charted = tx
            .query_opt(
                "SELECT charted FROM tbg_origins.map_discovery
                 WHERE world_id = 1 AND character_id = $1 AND region_id = $2",
                &[&req.character, &region_i64],
            )
            .await
            .map_err(statement_failure)?
            .is_some_and(|r| r.get::<_, bool>(0));
        tx.commit().await.map_err(commit_failure)?;
        return Ok(BuyChartOutcome {
            result,
            revision: stored_u64,
            region_id: req.region_id,
            charted,
            wallet: None,
            resources_spent: false,
        });
    }
    if requested != stored + 1 {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(BuyChartOutcome {
            result: DiscoveryResult::Stale,
            revision: stored_u64,
            region_id: req.region_id,
            charted: false,
            wallet: None,
            resources_spent: false,
        });
    }

    let already: bool = tx
        .query_opt(
            "SELECT charted FROM tbg_origins.map_discovery
             WHERE world_id = 1 AND character_id = $1 AND region_id = $2 FOR UPDATE",
            &[&req.character, &region_i64],
        )
        .await
        .map_err(statement_failure)?
        .is_some_and(|r| r.get::<_, bool>(0));
    if already {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(BuyChartOutcome {
            result: DiscoveryResult::AlreadyOwned,
            revision: stored_u64,
            region_id: req.region_id,
            charted: true,
            wallet: None,
            resources_spent: false,
        });
    }

    let sp = tx.savepoint("map_chart").await.map_err(statement_failure)?;
    let (wallet, resources_spent, tc_spent, wood_spent, fiber_spent) = match req.payment {
        ChartPayment::Coins => {
            let op = monetary::Operation {
                id: operation_id(req.character, requested)?,
                kind: "map_chart",
                world: 1,
            };
            let amount = Coins::new(i64::from(req.cost.tc_cost))
                .map_err(|_| StorageError::RejectedOperation)?;
            match monetary::fee(&sp, op, req.character, amount, "map_chart").await {
                Ok(monetary::Outcome::Applied { after, .. }) => (
                    Some(Wallet {
                        balance: u64::try_from(after.available).unwrap_or(0),
                        revision: u64::try_from(after.revision).unwrap_or(1),
                    }),
                    false,
                    i64::from(req.cost.tc_cost),
                    0i32,
                    0i32,
                ),
                Ok(monetary::Outcome::Replayed) => {
                    sp.rollback().await.map_err(statement_failure)?;
                    tx.commit().await.map_err(commit_failure)?;
                    return Ok(BuyChartOutcome {
                        result: DiscoveryResult::Conflict,
                        revision: stored_u64,
                        region_id: req.region_id,
                        charted: false,
                        wallet: None,
                        resources_spent: false,
                    });
                }
                Err(BackendError::InsufficientFunds { .. } | BackendError::NotFound(_)) => {
                    sp.rollback().await.map_err(statement_failure)?;
                    tx.commit().await.map_err(commit_failure)?;
                    return Ok(BuyChartOutcome {
                        result: DiscoveryResult::InsufficientFunds,
                        revision: stored_u64,
                        region_id: req.region_id,
                        charted: false,
                        wallet: None,
                        resources_spent: false,
                    });
                }
                Err(_) => return Err(StorageError::Conflict),
            }
        }
        ChartPayment::Resources => {
            let need = [
                ("wood", i32::from(req.cost.wood_cost)),
                ("plant_fiber", i32::from(req.cost.fiber_cost)),
            ];
            let owned = goods::owned(&sp, req.character, &["wood", "plant_fiber"]).await?;
            let short = owned
                .iter()
                .zip(need)
                .any(|(&have, (_, req_qty))| have < i64::from(req_qty));
            if short {
                sp.rollback().await.map_err(statement_failure)?;
                tx.commit().await.map_err(commit_failure)?;
                return Ok(BuyChartOutcome {
                    result: DiscoveryResult::MissingItems,
                    revision: stored_u64,
                    region_id: req.region_id,
                    charted: false,
                    wallet: None,
                    resources_spent: false,
                });
            }
            let deltas = [
                ("wood", -i32::from(req.cost.wood_cost)),
                ("plant_fiber", -i32::from(req.cost.fiber_cost)),
            ];
            if !goods::apply(&sp, req.character, &deltas).await? {
                sp.rollback().await.map_err(statement_failure)?;
                tx.commit().await.map_err(commit_failure)?;
                return Ok(BuyChartOutcome {
                    result: DiscoveryResult::MissingItems,
                    revision: stored_u64,
                    region_id: req.region_id,
                    charted: false,
                    wallet: None,
                    resources_spent: false,
                });
            }
            (
                None,
                true,
                0i64,
                i32::from(req.cost.wood_cost),
                i32::from(req.cost.fiber_cost),
            )
        }
    };

    sp.execute(
        "INSERT INTO tbg_origins.map_discovery
             (world_id, character_id, region_id, cols, rows, visited_bits, charted)
         VALUES (1, $1, $2, $3, $4, $5, true)
         ON CONFLICT (world_id, character_id, region_id) DO UPDATE
         SET charted = true,
             updated_at = clock_timestamp()",
        &[
            &req.character,
            &region_i64,
            &i32::from(req.cols),
            &i32::from(req.rows),
            &req.visited_bits,
        ],
    )
    .await
    .map_err(statement_failure)?;
    sp.execute(
        "UPDATE tbg_origins.map_chart_revisions
         SET revision = $2, updated_at = clock_timestamp()
         WHERE world_id = 1 AND character_id = $1",
        &[&req.character, &requested],
    )
    .await
    .map_err(statement_failure)?;
    sp.execute(
        "INSERT INTO tbg_origins.map_chart_receipts
             (world_id, character_id, revision, region_id, payment, tc_spent, wood_spent, fiber_spent)
         VALUES (1, $1, $2, $3, $4, $5, $6, $7)",
        &[
            &req.character,
            &requested,
            &region_i64,
            &pay_key,
            &tc_spent,
            &wood_spent,
            &fiber_spent,
        ],
    )
    .await
    .map_err(statement_failure)?;
    sp.commit().await.map_err(statement_failure)?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(BuyChartOutcome {
        result: DiscoveryResult::Applied,
        revision: u64::try_from(requested).unwrap_or(stored_u64 + 1),
        region_id: req.region_id,
        charted: true,
        wallet,
        resources_spent,
    })
}
