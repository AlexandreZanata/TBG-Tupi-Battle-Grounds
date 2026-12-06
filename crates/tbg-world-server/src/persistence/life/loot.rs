//! ECO06 PvP death loot: a share of the victim's eligible materials moves into escrow for the
//! winner alone for 30 s, then back to the victim. A victim's goods are protected for ten
//! minutes after a looted death, and kills between characters of one account drop nothing.
//! Weapons, gear, coins and consumables are never taken.
use tbg_world_protocol::{DeathSummary, LifeResult, LootGood, LootOffer, MAX_LOOT_OFFERS};
use tokio_postgres::{Client, GenericClient, Transaction};

use crate::persistence::{StorageError, commit_failure, ground::goods, statement_failure};

/// Most units a death can cost, and the share of eligible units taken (ECO06, Proposed).
const MAX_LOOT_UNITS: i64 = 10;
const LOOT_PERCENT: i64 = 10;
const CLAIM_WINDOW_S: i32 = 30;
const PROTECTION_MIN: i32 = 10;
/// Unclaimed goods the victim's full bag could not take back stay claimable this long.
const RECLAIM_DAYS: i32 = 7;

/// A death to settle: who died (and which life ended), and who won, if another explorer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seizure {
    pub victim: i64,
    pub winner: Option<i64>,
    pub life: u32,
}

/// Record the death and move the loot into escrow; returns what was taken.
pub(crate) async fn seize(client: &mut Client, s: Seizure) -> Result<Vec<LootGood>, StorageError> {
    let tx = client.transaction().await.map_err(statement_failure)?;
    let life = i64::from(s.life);
    tx.execute(
        "INSERT INTO tbg_origins.character_life (world_id, character_id, human_hp, life_counter)
         VALUES (1, $1, 0, $2) ON CONFLICT (world_id, character_id) DO NOTHING",
        &[&s.victim, &life],
    )
    .await
    .map_err(statement_failure)?;
    let protected: bool = tx
        .query_one(
            "UPDATE tbg_origins.character_life
             SET last_death_life = $2, last_death_by = $3, updated_at = clock_timestamp()
             WHERE world_id = 1 AND character_id = $1
             RETURNING COALESCE(loot_protected_until > clock_timestamp(), false)",
            &[&s.victim, &life, &s.winner],
        )
        .await
        .map_err(statement_failure)?
        .get(0);
    let Some(winner) = s.winner.filter(|w| *w != s.victim) else {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(Vec::new());
    };
    if protected || one_account(&tx, s.victim, winner).await? {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(Vec::new());
    }
    let taken = choose(&tx, s.victim).await?;
    if taken.is_empty() {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(Vec::new());
    }
    let created = tx
        .query_opt(
            &format!(
                "INSERT INTO tbg_origins.death_loot (world_id, victim_id, winner_id, victim_life,
                     expires_at)
                 VALUES (1, $1, $2, $3, clock_timestamp() + interval '{CLAIM_WINDOW_S} seconds')
                 ON CONFLICT (world_id, victim_id, victim_life) DO NOTHING
                 RETURNING loot_id"
            ),
            &[&s.victim, &winner, &life],
        )
        .await
        .map_err(statement_failure)?;
    let Some(loot_id) = created.map(|row| row.get::<_, i64>(0)) else {
        // Settled before: a retry after an unknown outcome.
        tx.commit().await.map_err(commit_failure)?;
        return Ok(Vec::new());
    };
    let removals: Vec<(&str, i32)> = taken
        .iter()
        .map(|g| (g.item_id.as_str(), -i32::from(g.qty)))
        .collect();
    if !goods::apply(&tx, s.victim, &removals).await? {
        return Err(StorageError::Conflict);
    }
    for good in &taken {
        tx.execute(
            "INSERT INTO tbg_origins.death_loot_goods (loot_id, item_id, quantity)
             VALUES ($1, $2, $3)",
            &[&loot_id, &good.item_id, &i32::from(good.qty)],
        )
        .await
        .map_err(statement_failure)?;
    }
    tx.execute(
        &format!(
            "UPDATE tbg_origins.character_life
             SET loot_protected_until = clock_timestamp() + interval '{PROTECTION_MIN} minutes'
             WHERE world_id = 1 AND character_id = $1"
        ),
        &[&s.victim],
    )
    .await
    .map_err(statement_failure)?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(taken)
}

async fn one_account(tx: &Transaction<'_>, a: i64, b: i64) -> Result<bool, StorageError> {
    Ok(tx
        .query_one(
            "SELECT count(*) = 2 AND count(DISTINCT account_id) = 1
             FROM tbg_origins.account_characters
             WHERE world_id = 1 AND character_id IN ($1, $2)",
            &[&a, &b],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

/// min(10, ⌊10 % of eligible units⌋), taken from the largest stacks first (deterministic).
async fn choose(tx: &Transaction<'_>, victim: i64) -> Result<Vec<LootGood>, StorageError> {
    let rows = tx
        .query(
            "SELECT s.item_id, sum(s.quantity - s.reserved_qty)::bigint AS free
             FROM tbg_origins.inventory_slots s
             JOIN tbg_origins.item_definitions d ON d.item_id = s.item_id
             WHERE s.world_id = 1 AND s.character_id = $1 AND s.instance_id IS NULL
               AND d.category = 'Resource'
             GROUP BY s.item_id
             HAVING sum(s.quantity - s.reserved_qty) > 0
             ORDER BY free DESC, s.item_id",
            &[&victim],
        )
        .await
        .map_err(statement_failure)?;
    let total: i64 = rows.iter().map(|r| r.get::<_, i64>(1)).sum();
    let mut left = (total * LOOT_PERCENT / 100).min(MAX_LOOT_UNITS);
    let mut taken = Vec::new();
    for row in rows {
        if left == 0 {
            break;
        }
        let take = row.get::<_, i64>(1).min(left);
        left -= take;
        taken.push(LootGood {
            item_id: row.get(0),
            qty: u16::try_from(take).unwrap_or(u16::MAX),
        });
    }
    Ok(taken)
}

async fn goods_of(db: &impl GenericClient, loot: i64) -> Result<Vec<LootGood>, StorageError> {
    Ok(db
        .query(
            "SELECT item_id, quantity FROM tbg_origins.death_loot_goods
             WHERE loot_id = $1 ORDER BY item_id",
            &[&loot],
        )
        .await
        .map_err(statement_failure)?
        .into_iter()
        .map(|row| LootGood {
            item_id: row.get(0),
            qty: u16::try_from(row.get::<_, i32>(1)).unwrap_or(u16::MAX),
        })
        .collect())
}

fn additions(goods: &[LootGood]) -> Vec<(&str, i32)> {
    goods
        .iter()
        .map(|g| (g.item_id.as_str(), i32::from(g.qty)))
        .collect()
}

/// Take an escrow the character may claim (the winner in time, or the victim afterwards).
pub(super) async fn claim(
    tx: &Transaction<'_>,
    who: i64,
    loot: i64,
) -> Result<LifeResult, StorageError> {
    let Some(row) = tx
        .query_opt(
            "SELECT victim_id, winner_id, state = 'escrow' AND expires_at > clock_timestamp()
             FROM tbg_origins.death_loot WHERE loot_id = $1 AND world_id = 1 FOR UPDATE",
            &[&loot],
        )
        .await
        .map_err(statement_failure)?
    else {
        return Ok(LifeResult::NotOwned);
    };
    let (victim, winner, open): (i64, i64, bool) = (row.get(0), row.get(1), row.get(2));
    if winner != who {
        return Ok(LifeResult::NotOwned);
    }
    if !open {
        return Ok(LifeResult::Expired);
    }
    let goods = goods_of(tx, loot).await?;
    if !goods::apply(tx, who, &additions(&goods)).await? {
        return Ok(LifeResult::InventoryFull);
    }
    let state = if who == victim { "returned" } else { "claimed" };
    tx.execute(
        "UPDATE tbg_origins.death_loot SET state = $2, settled_at = clock_timestamp()
         WHERE loot_id = $1",
        &[&loot, &state],
    )
    .await
    .map_err(statement_failure)?;
    Ok(LifeResult::Applied)
}

/// Return unclaimed loot to its victims; one a full bag cannot take stays claimable by them.
pub(crate) async fn expire(client: &mut Client) -> Result<usize, StorageError> {
    let tx = client.transaction().await.map_err(statement_failure)?;
    let due = tx
        .query(
            "SELECT loot_id, victim_id FROM tbg_origins.death_loot
             WHERE world_id = 1 AND state = 'escrow' AND winner_id <> victim_id
               AND expires_at <= clock_timestamp()
             ORDER BY loot_id LIMIT 16 FOR UPDATE SKIP LOCKED",
            &[],
        )
        .await
        .map_err(statement_failure)?;
    for row in &due {
        let (loot, victim): (i64, i64) = (row.get(0), row.get(1));
        let goods = goods_of(&tx, loot).await?;
        let statement = if goods::apply(&tx, victim, &additions(&goods)).await? {
            "UPDATE tbg_origins.death_loot SET state = 'returned', settled_at = clock_timestamp()
             WHERE loot_id = $1"
                .to_owned()
        } else {
            format!(
                "UPDATE tbg_origins.death_loot SET winner_id = victim_id,
                     expires_at = clock_timestamp() + interval '{RECLAIM_DAYS} days'
                 WHERE loot_id = $1"
            )
        };
        tx.execute(&statement, &[&loot])
            .await
            .map_err(statement_failure)?;
    }
    tx.commit().await.map_err(commit_failure)?;
    Ok(due.len())
}

/// The escrows the character may claim now (batched: 2 queries total, zero N+1).
pub(super) async fn offers(
    db: &impl GenericClient,
    who: i64,
) -> Result<Vec<LootOffer>, StorageError> {
    let rows = db
        .query(
            "SELECT loot_id, EXTRACT(EPOCH FROM expires_at - clock_timestamp())::float8
             FROM tbg_origins.death_loot
             WHERE world_id = 1 AND winner_id = $1 AND state = 'escrow'
               AND expires_at > clock_timestamp()
             ORDER BY loot_id LIMIT $2",
            &[&who, &(MAX_LOOT_OFFERS as i64)],
        )
        .await
        .map_err(statement_failure)?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<i64> = rows.iter().map(|r| r.get(0)).collect();
    let goods_rows = db
        .query(
            "SELECT loot_id, item_id, quantity FROM tbg_origins.death_loot_goods
             WHERE loot_id = ANY($1) ORDER BY loot_id, item_id",
            &[&ids],
        )
        .await
        .map_err(statement_failure)?;
    let mut by_loot: std::collections::BTreeMap<i64, Vec<LootGood>> =
        std::collections::BTreeMap::new();
    for row in goods_rows {
        let loot_id: i64 = row.get(0);
        by_loot.entry(loot_id).or_default().push(LootGood {
            item_id: row.get(1),
            qty: u16::try_from(row.get::<_, i32>(2)).unwrap_or(u16::MAX),
        });
    }
    let mut offers = Vec::with_capacity(rows.len());
    for row in rows {
        let loot: i64 = row.get(0);
        let left: f64 = row.get(1);
        offers.push(LootOffer {
            loot: u64::try_from(loot).map_err(|_| StorageError::Incompatible)?,
            expires_in_s: left.ceil().clamp(0.0, 255.0) as u8,
            goods: by_loot.remove(&loot).unwrap_or_default(),
        });
    }
    Ok(offers)
}

/// The last death's summary: its life, who won, and what it cost.
pub(super) async fn death(
    db: &impl GenericClient,
    who: i64,
) -> Result<Option<DeathSummary>, StorageError> {
    let Some(row) = db
        .query_opt(
            "SELECT l.last_death_life,
                CASE WHEN l.last_death_by IS NULL THEN ''
                     ELSE COALESCE(a.display_name, 'Explorador ' || l.last_death_by) END,
                d.loot_id
             FROM tbg_origins.character_life l
             LEFT JOIN tbg_origins.account_characters a
               ON a.world_id = 1 AND a.character_id = l.last_death_by
             LEFT JOIN tbg_origins.death_loot d
               ON d.world_id = 1 AND d.victim_id = l.character_id
              AND d.victim_life = l.last_death_life
             WHERE l.world_id = 1 AND l.character_id = $1 AND l.last_death_life IS NOT NULL",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
    else {
        return Ok(None);
    };
    let lost = match row.get::<_, Option<i64>>(2) {
        Some(loot) => goods_of(db, loot).await?,
        None => Vec::new(),
    };
    Ok(Some(DeathSummary {
        life: u32::try_from(row.get::<_, i64>(0)).unwrap_or(u32::MAX),
        by: row.get(1),
        lost,
    }))
}
