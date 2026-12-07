//! Physical PvP death loot bags in PostgreSQL: regional marker snapshots, detail inspection,
//! and atomic concurrent-safe looting with winner priority and open free-for-all fallback.

use std::collections::BTreeMap;

use tbg_world_protocol::{
    LootBagAction, LootBagDetail, LootBagInstance, LootBagMarker, LootBagResult, MAX_LOOT_BAGS,
};
use tokio_postgres::{Client, Transaction};

use super::loot::{additions, goods_of};
use crate::persistence::{StorageError, commit_failure, ground::goods, statement_failure};

/// Authoritative reach for inspecting or taking from a physical loot bag (4.5 m).
pub(crate) const LOOT_BAG_REACH_CM: i64 = 450;

/// Compact cached marker row owned by the runtime to stamp `priority_for_self` per viewer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ActiveBag {
    pub loot_id: u64,
    pub region_id: i64,
    pub winner_id: i64,
    pub x_cm: i32,
    pub z_cm: i32,
    pub risk_tier: u8,
    pub priority_left_s: u16,
    pub expires_in_s: u16,
    pub item_count: u16,
}

impl ActiveBag {
    pub(crate) fn for_viewer(&self, viewer: i64) -> LootBagMarker {
        LootBagMarker {
            loot_id: self.loot_id,
            x_cm: self.x_cm,
            z_cm: self.z_cm,
            risk_tier: self.risk_tier,
            priority_for_self: self.priority_left_s > 0 && self.winner_id == viewer,
            open_to_all: self.priority_left_s == 0,
            expires_in_s: self.expires_in_s,
            item_count: self.item_count,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct BagRequest {
    pub epoch: u64,
    pub who: i64,
    pub region_id: i64,
    pub pos_x_cm: i32,
    pub pos_z_cm: i32,
    pub action: LootBagAction,
}

#[derive(Clone, Debug)]
pub(crate) struct BagOutcome {
    pub detail: LootBagDetail,
    pub changed: bool,
    pub _region_id: i64,
}

fn risk_code(label: &str) -> u8 {
    match label {
        "red" => 2,
        "yellow" => 1,
        _ => 0,
    }
}

/// Single batched query returning all active physical bags across all regions (zero N+1).
pub(crate) async fn list_active(
    client: &mut Client,
) -> Result<BTreeMap<i64, Vec<ActiveBag>>, StorageError> {
    let rows = client
        .query(
            "SELECT d.loot_id, d.region_id, d.winner_id, d.pos_x_cm, d.pos_z_cm, d.risk_tier,
                    GREATEST(0, COALESCE(EXTRACT(EPOCH FROM d.winner_priority_until - clock_timestamp()), 0))::float8,
                    GREATEST(0, EXTRACT(EPOCH FROM d.expires_at - clock_timestamp()))::float8,
                    (COALESCE((SELECT sum(g.quantity) FROM tbg_origins.death_loot_goods g WHERE g.loot_id = d.loot_id), 0)
                     + COALESCE((SELECT count(*) FROM tbg_origins.death_loot_instances i WHERE i.loot_id = d.loot_id), 0))::bigint
             FROM tbg_origins.death_loot d
             WHERE d.world_id = 1 AND d.state = 'escrow' AND d.expires_at > clock_timestamp()
             ORDER BY d.region_id, d.loot_id",
            &[],
        )
        .await
        .map_err(statement_failure)?;
    let mut by_region: BTreeMap<i64, Vec<ActiveBag>> = BTreeMap::new();
    for row in rows {
        let count: i64 = row.get(8);
        if count <= 0 {
            continue;
        }
        let region_id: i64 = row.get(1);
        let list = by_region.entry(region_id).or_default();
        if list.len() >= MAX_LOOT_BAGS {
            continue;
        }
        list.push(ActiveBag {
            loot_id: u64::try_from(row.get::<_, i64>(0)).unwrap_or(0),
            region_id,
            winner_id: row.get(2),
            x_cm: row.get(3),
            z_cm: row.get(4),
            risk_tier: risk_code(row.get(5)),
            priority_left_s: row.get::<_, f64>(6).ceil().clamp(0.0, 65535.0) as u16,
            expires_in_s: row.get::<_, f64>(7).ceil().clamp(0.0, 65535.0) as u16,
            item_count: count.clamp(0, i64::from(u16::MAX)) as u16,
        });
    }
    Ok(by_region)
}

async fn instances_of(
    tx: &Transaction<'_>,
    loot_id: i64,
) -> Result<Vec<(i64, String, LootBagInstance)>, StorageError> {
    let rows = tx
        .query(
            "SELECT d.bag_entry_id, d.instance_id::text, d.item_id, d.upgrade_level,
                    d.durability, d.max_durability
             FROM tbg_origins.death_loot_instances d
             WHERE d.loot_id = $1
             ORDER BY d.bag_entry_id",
            &[&loot_id],
        )
        .await
        .map_err(statement_failure)?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let entry_id: i64 = r.get(0);
            let uuid: String = r.get(1);
            let item_id: String = r.get(2);
            let inst = LootBagInstance {
                instance_id: u64::try_from(entry_id).unwrap_or(1),
                name: item_id.replace('_', " "),
                item_id,
                upgrade_level: u8::try_from(r.get::<_, i16>(3)).unwrap_or(0),
                durability: u16::try_from(r.get::<_, i32>(4)).unwrap_or(0),
                max_durability: u16::try_from(r.get::<_, i32>(5)).unwrap_or(1),
            };
            (entry_id, uuid, inst)
        })
        .collect())
}

async fn place_instance_in_bag(
    tx: &Transaction<'_>,
    who: i64,
    instance_uuid: &str,
    item_id: &str,
) -> Result<bool, StorageError> {
    let capacity = goods::lock(tx, who).await?;
    let used: Vec<i16> = tx
        .query(
            "SELECT slot_index FROM tbg_origins.inventory_slots
             WHERE world_id = 1 AND character_id = $1 ORDER BY slot_index",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .into_iter()
        .map(|r| r.get(0))
        .collect();
    let Some(free_slot) = (0..capacity).find(|slot| used.binary_search(slot).is_err()) else {
        return Ok(false);
    };
    let loc_ref = format!("bag:{who}");
    tx.execute(
        "UPDATE tbg_origins.item_instances
         SET owner_character_id = $2, location_kind = 'Inventory', location_ref = $3
         WHERE instance_id = $1::text::uuid",
        &[&instance_uuid, &who, &loc_ref],
    )
    .await
    .map_err(statement_failure)?;
    tx.execute(
        "INSERT INTO tbg_origins.inventory_slots (
             world_id, character_id, slot_index, item_id, quantity, instance_id
         )
         VALUES (1, $1, $2, $3, 1, $4::text::uuid)",
        &[&who, &free_slot, &item_id, &instance_uuid],
    )
    .await
    .map_err(statement_failure)?;
    Ok(true)
}

/// Inspect or atomically take items from a physical world loot bag.
pub(crate) async fn perform(
    client: &mut Client,
    req: BagRequest,
) -> Result<BagOutcome, StorageError> {
    let loot_id_u64 = match &req.action {
        LootBagAction::Inspect { loot_id }
        | LootBagAction::TakeAll { loot_id }
        | LootBagAction::TakeItem { loot_id, .. }
        | LootBagAction::TakeInstance { loot_id, .. } => *loot_id,
    };
    let loot_id = i64::try_from(loot_id_u64).map_err(|_| StorageError::RejectedOperation)?;
    let tx = client.transaction().await.map_err(statement_failure)?;
    let Some(row) = tx
        .query_opt(
            "SELECT d.victim_id, d.winner_id, d.region_id, d.pos_x_cm, d.pos_z_cm,
                    d.risk_tier, d.state,
                    GREATEST(0, COALESCE(EXTRACT(EPOCH FROM d.winner_priority_until - clock_timestamp()), 0))::float8,
                    GREATEST(0, EXTRACT(EPOCH FROM d.expires_at - clock_timestamp()))::float8,
                    COALESCE(a.display_name, 'Explorador ' || d.victim_id)
             FROM tbg_origins.death_loot d
             LEFT JOIN tbg_origins.account_characters a
               ON a.world_id = 1 AND a.character_id = d.victim_id
             WHERE d.world_id = 1 AND d.loot_id = $1
             FOR UPDATE OF d",
            &[&loot_id],
        )
        .await
        .map_err(statement_failure)?
    else {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(BagOutcome {
            detail: empty_detail(req.epoch, loot_id_u64, LootBagResult::NotFound),
            changed: false,
            _region_id: req.region_id,
        });
    };

    let (victim, winner, bag_region, bx, bz, risk_str, state, prio_f, exp_f, victim_name): (
        i64,
        i64,
        i64,
        i32,
        i32,
        String,
        String,
        f64,
        f64,
        String,
    ) = (
        row.get(0),
        row.get(1),
        row.get(2),
        row.get(3),
        row.get(4),
        row.get(5),
        row.get(6),
        row.get(7),
        row.get(8),
        row.get(9),
    );
    let risk_tier = risk_code(&risk_str);
    let priority_s = prio_f.ceil().clamp(0.0, 65535.0) as u16;
    let expires_in_s = exp_f.ceil().clamp(0.0, 65535.0) as u16;
    let open_to_all = priority_s == 0;
    let can_take = state == "escrow" && expires_in_s > 0 && (open_to_all || winner == req.who);

    if state != "escrow" || expires_in_s == 0 {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(BagOutcome {
            detail: empty_detail(req.epoch, loot_id_u64, LootBagResult::Expired),
            changed: false,
            _region_id: bag_region,
        });
    }

    let dx = i64::from(req.pos_x_cm) - i64::from(bx);
    let dz = i64::from(req.pos_z_cm) - i64::from(bz);
    let in_reach = bag_region == req.region_id && dx * dx + dz * dz <= LOOT_BAG_REACH_CM.pow(2);
    if !in_reach {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(BagOutcome {
            detail: empty_detail(req.epoch, loot_id_u64, LootBagResult::OutOfRange),
            changed: false,
            _region_id: bag_region,
        });
    }

    let mut bag_goods = goods_of(&tx, loot_id).await?;
    let mut bag_instances = instances_of(&tx, loot_id).await?;
    let mut result = LootBagResult::Ready;
    let mut changed = false;

    match &req.action {
        LootBagAction::Inspect { .. } => {}
        LootBagAction::TakeAll { .. } => {
            if !can_take {
                result = LootBagResult::ProtectedPriority;
            } else if bag_goods.is_empty() && bag_instances.is_empty() {
                result = LootBagResult::Empty;
            } else {
                let mut any_taken = false;
                let mut full = false;
                if !bag_goods.is_empty() {
                    if goods::apply(&tx, req.who, &additions(&bag_goods)).await? {
                        tx.execute(
                            "DELETE FROM tbg_origins.death_loot_goods WHERE loot_id = $1",
                            &[&loot_id],
                        )
                        .await
                        .map_err(statement_failure)?;
                        bag_goods.clear();
                        any_taken = true;
                    } else {
                        full = true;
                    }
                }
                let mut remaining_inst = Vec::new();
                for (entry_id, uuid, inst) in bag_instances {
                    if place_instance_in_bag(&tx, req.who, &uuid, &inst.item_id).await? {
                        tx.execute(
                            "DELETE FROM tbg_origins.death_loot_instances WHERE bag_entry_id = $1",
                            &[&entry_id],
                        )
                        .await
                        .map_err(statement_failure)?;
                        any_taken = true;
                    } else {
                        full = true;
                        remaining_inst.push((entry_id, uuid, inst));
                    }
                }
                bag_instances = remaining_inst;
                changed = any_taken;
                result = if any_taken {
                    LootBagResult::Taken
                } else if full {
                    LootBagResult::InventoryFull
                } else {
                    LootBagResult::Empty
                };
            }
        }
        LootBagAction::TakeItem { item_id, .. } => {
            if !can_take {
                result = LootBagResult::ProtectedPriority;
            } else if let Some(pos) = bag_goods.iter().position(|g| &g.item_id == item_id) {
                let good = bag_goods[pos].clone();
                if goods::apply(
                    &tx,
                    req.who,
                    &[(good.item_id.as_str(), i32::from(good.qty))],
                )
                .await?
                {
                    tx.execute(
                        "DELETE FROM tbg_origins.death_loot_goods
                         WHERE loot_id = $1 AND item_id = $2",
                        &[&loot_id, &good.item_id],
                    )
                    .await
                    .map_err(statement_failure)?;
                    bag_goods.remove(pos);
                    changed = true;
                    result = LootBagResult::Taken;
                } else {
                    result = LootBagResult::InventoryFull;
                }
            } else {
                result = LootBagResult::Empty;
            }
        }
        LootBagAction::TakeInstance { instance_id, .. } => {
            if !can_take {
                result = LootBagResult::ProtectedPriority;
            } else if let Some(pos) = bag_instances
                .iter()
                .position(|(_, _, inst)| inst.instance_id == *instance_id)
            {
                let (entry_id, uuid, inst) = bag_instances[pos].clone();
                if place_instance_in_bag(&tx, req.who, &uuid, &inst.item_id).await? {
                    tx.execute(
                        "DELETE FROM tbg_origins.death_loot_instances WHERE bag_entry_id = $1",
                        &[&entry_id],
                    )
                    .await
                    .map_err(statement_failure)?;
                    bag_instances.remove(pos);
                    changed = true;
                    result = LootBagResult::Taken;
                } else {
                    result = LootBagResult::InventoryFull;
                }
            } else {
                result = LootBagResult::Empty;
            }
        }
    }

    if changed && bag_goods.is_empty() && bag_instances.is_empty() {
        let final_state = if req.who == victim {
            "returned"
        } else {
            "claimed"
        };
        tx.execute(
            "UPDATE tbg_origins.death_loot SET state = $2, settled_at = clock_timestamp()
             WHERE loot_id = $1",
            &[&loot_id, &final_state],
        )
        .await
        .map_err(statement_failure)?;
    }

    tx.commit().await.map_err(commit_failure)?;
    Ok(BagOutcome {
        detail: LootBagDetail {
            epoch: req.epoch,
            loot_id: loot_id_u64,
            result,
            risk_tier,
            victim_name,
            priority_s,
            expires_in_s,
            open_to_all,
            can_take,
            goods: bag_goods,
            instances: bag_instances.into_iter().map(|(_, _, i)| i).collect(),
        },
        changed,
        _region_id: bag_region,
    })
}

fn empty_detail(epoch: u64, loot_id: u64, result: LootBagResult) -> LootBagDetail {
    LootBagDetail {
        epoch,
        loot_id,
        result,
        risk_tier: 0,
        victim_name: String::new(),
        priority_s: 0,
        expires_in_s: 0,
        open_to_all: false,
        can_take: false,
        goods: Vec::new(),
        instances: Vec::new(),
    }
}
