//! Durable, region-indexed ground receipts and private item projections from the economy inventory.
pub(crate) mod goods;
mod inventory;
pub(crate) mod rules;
mod setup;
use super::{StorageError, commit_failure, statement_failure};
use rules::Hunting;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use tbg_world_protocol::{GroundDrop, InventoryView};
use tokio_postgres::{Client, Transaction};

#[derive(Clone)]
pub(crate) struct Spawn {
    pub born: std::time::SystemTime,
    pub run: String,
    pub ordinal: i64,
    pub part: i16,
    pub region: i64,
    pub x: i32,
    pub z: i32,
    pub item: String,
    pub quantity: i32,
    pub rarity: i16,
    /// ADR-0067 C-O05: a guaranteed quest drop only this explorer may pick up.
    pub reserved_for: Option<i64>,
}
#[derive(Clone, Copy)]
pub(crate) struct Player {
    pub id: i64,
    pub region: i64,
    pub epoch: u64,
    pub generation: u64,
    pub x: i32,
    pub z: i32,
    pub alive: bool,
}
pub(crate) struct Round {
    pub hunting: Arc<Hunting>,
    pub spawns: Vec<Spawn>,
    pub players: Vec<Player>,
}
pub(crate) type ResultView = Vec<(Player, InventoryView, Vec<GroundDrop>)>;
/// A committed pickup: `(character, region, item, quantity)`, for quest progress (`ADR-0067`).
pub(crate) type Pickup = (i64, i64, String, u16);
/// The private views of a round and the pickups it committed.
pub(crate) struct Settled {
    pub views: ResultView,
    pub pickups: Vec<Pickup>,
}
const CELL: i32 = tbg_world_core::CELL_SIDE_CM;
const SIGHT: i32 = tbg_world_core::ENTER_RADIUS_CM;
type Cell = (i64, i32, i32);

fn neighbors(x: i32, z: i32, r: i32) -> impl Iterator<Item = (i32, i32)> {
    ((x - r).div_euclid(CELL)..=(x + r).div_euclid(CELL)).flat_map(move |cx| {
        ((z - r).div_euclid(CELL)..=(z + r).div_euclid(CELL)).map(move |cz| (cx, cz))
    })
}
async fn insert(tx: &Transaction<'_>, spawn: &Spawn, h: &Hunting) -> Result<(), StorageError> {
    // A skipped roll at the local population cap is never recreated by a delayed replay.
    tx.execute("INSERT INTO tbg_origins.ground_drops(region_id,region_run_id,spawn_ordinal,part,x_cm,z_cm,item_id,quantity,rarity,radius_cm,expires_at,reserved_for)
             SELECT $1,$2::text::uuid,$3,$4,$5,$6,$7,$8,$9,$10,
             CASE WHEN (SELECT count(*)
             FROM tbg_origins.ground_drops
             WHERE region_id=$1
             AND claimant IS NULL
             AND expires_at>clock_timestamp())<$11 THEN $13::timestamptz+make_interval(secs=>$12::int::double precision) ELSE clock_timestamp() END,
             $14
             ON CONFLICT(world_id,region_run_id,spawn_ordinal,part) DO NOTHING",
 &[&spawn.region,&spawn.run,&spawn.ordinal,&spawn.part,&spawn.x,&spawn.z,&spawn.item,&spawn.quantity,&spawn.rarity,&h.rules.pickup_radius_cm,&h.rules.max_active_per_region,&h.rules.lifetime_seconds,&spawn.born,&spawn.reserved_for]).await.map_err(statement_failure)?;
    Ok(())
}
fn distance(p: &Player, d: &GroundDrop) -> i64 {
    let x = i64::from(p.x) - i64::from(d.x_cm);
    let z = i64::from(p.z) - i64::from(d.z_cm);
    x * x + z * z
}
#[cfg(test)]
pub(crate) async fn perform(client: &mut Client, round: Round) -> Result<ResultView, StorageError> {
    Ok(perform_settled(client, round).await?.views)
}

/// One ground round: admit spawns, auto-pick drops in reach, and report what each explorer
/// picked up beside the private views.
pub(crate) async fn perform_settled(
    client: &mut Client,
    round: Round,
) -> Result<Settled, StorageError> {
    let mut pickups = Vec::new();
    let tx = client.transaction().await.map_err(statement_failure)?;
    for spawn in &round.spawns {
        insert(&tx, spawn, &round.hunting).await?;
    }
    let mut cells = BTreeSet::new();
    let mut positions: BTreeMap<Cell, Vec<Player>> = BTreeMap::new();
    for p in &round.players {
        cells.extend(neighbors(p.x, p.z, SIGHT).map(|(x, z)| (p.region, x, z)));
        positions
            .entry((p.region, p.x.div_euclid(CELL), p.z.div_euclid(CELL)))
            .or_default()
            .push(*p);
    }
    let mut remaining: BTreeMap<Cell, Vec<GroundDrop>> = BTreeMap::new();
    let mut regions = Vec::new();
    let mut xs = Vec::new();
    let mut zs = Vec::new();
    for (r, x, z) in cells {
        regions.push(r);
        xs.push(x);
        zs.push(z);
    }
    let rows = tx
        .query(
            "SELECT d.id,d.region_id,d.x_cm,d.z_cm,d.item_id,d.quantity,d.rarity,d.radius_cm,d.reserved_for
             FROM tbg_origins.ground_drops d
             JOIN unnest($1::bigint[],$2::int[],$3::int[]) AS c(region,x,z)
             ON (d.region_id,floor(d.x_cm/3200.0)::int,floor(d.z_cm/3200.0)::int)=(c.region,c.x,c.z)
             WHERE d.claimant IS NULL
             AND d.expires_at>clock_timestamp()
             ORDER BY d.id
             FOR UPDATE OF d",
            &[&regions, &xs, &zs],
        )
        .await
        .map_err(statement_failure)?;
    for row in rows {
        let region: i64 = row.get(1);
        let radius: i32 = row.get(7);
        let reserved: Option<i64> = row.get(8);
        let drop = GroundDrop {
            id: row.get::<_, i64>(0) as u64,
            x_cm: row.get(2),
            z_cm: row.get(3),
            item_id: row.get(4),
            quantity: row.get::<_, i32>(5) as u16,
            rarity: row.get::<_, i16>(6) as u8,
        };
        let mut candidates: Vec<_> = neighbors(drop.x_cm, drop.z_cm, radius)
            .filter_map(|(x, z)| positions.get(&(region, x, z)))
            .flatten()
            .filter(|p| p.alive && reserved.is_none_or(|owner| owner == p.id))
            .map(|p| (distance(p, &drop), p.id))
            .filter(|(d, _)| *d <= i64::from(radius).pow(2))
            .collect();
        candidates.sort_unstable();
        let mut claimed = false;
        for (_, id) in candidates {
            if inventory::claim(&tx, &round.hunting, id, &drop).await? {
                pickups.push((id, region, drop.item_id.clone(), drop.quantity));
                claimed = true;
                break;
            }
        }
        if !claimed {
            remaining
                .entry((
                    region,
                    drop.x_cm.div_euclid(CELL),
                    drop.z_cm.div_euclid(CELL),
                ))
                .or_default()
                .push(drop);
        }
    }
    let ids: Vec<_> = round.players.iter().map(|p| p.id).collect();
    let mut inventories = inventory::views(
        &tx,
        &ids,
        round.hunting.catalog.progression.default_inventory_slots as u16,
    )
    .await?;
    let mut result = Vec::with_capacity(ids.len());
    for p in round.players {
        let mut seen: Vec<_> = neighbors(p.x, p.z, SIGHT)
            .filter_map(|(x, z)| remaining.get(&(p.region, x, z)))
            .flatten()
            .filter(|d| distance(&p, d) <= i64::from(SIGHT).pow(2))
            .collect();
        seen.sort_unstable_by_key(|d| (distance(&p, d), d.id));
        seen.truncate(tbg_world_protocol::MAX_VISIBLE_DROPS);
        seen.sort_unstable_by_key(|d| d.id);
        let inventory = inventories
            .remove(&p.id)
            .ok_or(StorageError::Incompatible)?;
        result.push((p, inventory, seen.into_iter().cloned().collect()));
    }
    tx.commit().await.map_err(commit_failure)?;
    Ok(Settled {
        views: result,
        pickups,
    })
}

#[cfg(test)]
mod pg_test;
