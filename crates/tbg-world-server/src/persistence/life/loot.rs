//! ADR-0057 / ECO06 risk-tiered PvP death loot: Green Zone drops nothing; Yellow Zone drops
//! bounded Resource materials + mount cargo with winner priority and return-to-victim expiry;
//! Red Zone drops high Resource shares + full mount cargo + up to 1 non-bound Common equipment
//! piece into a physical world loot bag with short winner priority then open looting and
//! destroy-on-expiry. Starter weapons, mounts, genetics, XP, Tupi Coins, and vault are never taken.

use std::collections::BTreeMap;

use tbg_world_core::RiskTier;
use tbg_world_core::content::{ExpiryPolicy, RiskPolicy};
use tbg_world_protocol::{DeathSummary, LifeResult, LootGood, LootOffer, MAX_LOOT_OFFERS};
use tokio_postgres::{Client, GenericClient, Transaction};

use crate::persistence::{StorageError, commit_failure, ground::goods, statement_failure};

/// Anti-farm cooldown after a looted death (minutes).
const PROTECTION_MIN: i32 = 10;
/// Unclaimed Yellow Zone goods that did not fit a full bag stay reclaimable by the victim.
const RECLAIM_DAYS: i32 = 7;

/// Authoritative death context captured at the exact moment of PvP defeat.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seizure {
    pub victim: i64,
    pub winner: Option<i64>,
    pub life: u32,
    pub region: i64,
    pub pos_x_cm: i32,
    pub pos_z_cm: i32,
    pub risk: RiskTier,
    pub mount_instance: Option<i64>,
    pub policy: RiskPolicy,
    pub pvp_loot_enabled: bool,
    pub cargo_looting_enabled: bool,
}

fn risk_label(risk: RiskTier) -> &'static str {
    match risk {
        RiskTier::Green => "green",
        RiskTier::Yellow => "yellow",
        RiskTier::Red => "red",
    }
}

fn expiry_label(policy: ExpiryPolicy) -> &'static str {
    match policy {
        ExpiryPolicy::ReturnToVictim => "return_to_victim",
        ExpiryPolicy::DestroyOnExpiry => "destroy_on_expiry",
    }
}

/// Record the death and move eligible items into a physical world loot bag; returns seized stacks.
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
    if !s.pvp_loot_enabled
        || s.risk == RiskTier::Green
        || (s.policy.material_loot_pct == 0
            && s.policy.cargo_loot_pct == 0
            && s.policy.common_gear_loot_cap == 0)
        || protected
        || one_account(&tx, s.victim, winner).await?
    {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(Vec::new());
    }

    let bag_taken = choose_materials(&tx, s.victim, s.policy).await?;
    let cargo_taken = if s.cargo_looting_enabled && s.policy.cargo_loot_pct > 0 {
        choose_cargo(&tx, s.victim, s.mount_instance, s.policy.cargo_loot_pct).await?
    } else {
        Vec::new()
    };
    let equip_taken = if s.risk == RiskTier::Red && s.policy.common_gear_loot_cap > 0 {
        choose_common_equipment(&tx, s.victim, s.policy.common_gear_loot_cap).await?
    } else {
        Vec::new()
    };

    if bag_taken.is_empty() && cargo_taken.is_empty() && equip_taken.is_empty() {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(Vec::new());
    }

    let lifetime_s = i32::from(s.policy.loot_expiry_s.max(30));
    let priority_s = i32::from(s.policy.winner_priority_s);
    let created = tx
        .query_opt(
            &format!(
                "INSERT INTO tbg_origins.death_loot (
                     world_id, victim_id, winner_id, victim_life,
                     expires_at, risk_tier, region_id, pos_x_cm, pos_z_cm,
                     winner_priority_until, expiry_policy
                 )
                 VALUES (
                     1, $1, $2, $3,
                     clock_timestamp() + interval '{lifetime_s} seconds',
                     $4, $5, $6, $7,
                     clock_timestamp() + interval '{priority_s} seconds',
                     $8
                 )
                 ON CONFLICT (world_id, victim_id, victim_life) DO NOTHING
                 RETURNING loot_id"
            ),
            &[
                &s.victim,
                &winner,
                &life,
                &risk_label(s.risk),
                &s.region,
                &s.pos_x_cm,
                &s.pos_z_cm,
                &expiry_label(s.policy.expiry_policy),
            ],
        )
        .await
        .map_err(statement_failure)?;
    let Some(loot_id) = created.map(|row| row.get::<_, i64>(0)) else {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(Vec::new());
    };

    // 1. Remove bag materials atomically.
    if !bag_taken.is_empty() {
        let removals: Vec<(&str, i32)> = bag_taken
            .iter()
            .map(|g| (g.item_id.as_str(), -i32::from(g.qty)))
            .collect();
        if !goods::apply(&tx, s.victim, &removals).await? {
            return Err(StorageError::Conflict);
        }
    }

    // 2. Remove seized mount cargo & mark stolen transport contracts atomically.
    for stolen in &cargo_taken {
        if stolen.take_qty >= stolen.total_qty {
            tx.execute(
                "DELETE FROM tbg_origins.mount_cargo_items
                 WHERE world_id = 1 AND mount_instance_id = $1 AND item_id = $2",
                &[&stolen.mount_instance_id, &stolen.item_id],
            )
            .await
            .map_err(statement_failure)?;
        } else {
            tx.execute(
                "UPDATE tbg_origins.mount_cargo_items
                 SET quantity = quantity - $3, updated_at = clock_timestamp()
                 WHERE world_id = 1 AND mount_instance_id = $1 AND item_id = $2",
                &[&stolen.mount_instance_id, &stolen.item_id, &stolen.take_qty],
            )
            .await
            .map_err(statement_failure)?;
        }
        if let Some(contract_id) = stolen.contract_id {
            tx.execute(
                "UPDATE tbg_origins.transport_contracts
                 SET state = 'failed_stolen', settled_at = clock_timestamp()
                 WHERE contract_id = $1 AND state = 'active'",
                &[&contract_id],
            )
            .await
            .map_err(statement_failure)?;
        }
    }

    // 3. Merge bag + cargo stacks into unified death_loot_goods rows.
    let mut merged: BTreeMap<String, u16> = BTreeMap::new();
    for g in &bag_taken {
        *merged.entry(g.item_id.clone()).or_default() = merged
            .get(&g.item_id)
            .copied()
            .unwrap_or(0)
            .saturating_add(g.qty);
    }
    for c in &cargo_taken {
        let q = u16::try_from(c.take_qty).unwrap_or(u16::MAX);
        *merged.entry(c.item_id.clone()).or_default() = merged
            .get(&c.item_id)
            .copied()
            .unwrap_or(0)
            .saturating_add(q);
    }
    let mut taken = Vec::with_capacity(merged.len());
    for (item_id, qty) in merged {
        tx.execute(
            "INSERT INTO tbg_origins.death_loot_goods (loot_id, item_id, quantity)
             VALUES ($1, $2, $3)",
            &[&loot_id, &item_id, &i32::from(qty)],
        )
        .await
        .map_err(statement_failure)?;
        taken.push(LootGood { item_id, qty });
    }

    // 4. Move Red Zone common non-bound equipment instances into death_loot_instances.
    let escrow_ref = format!("death_loot:{loot_id}");
    for inst in &equip_taken {
        tx.execute(
            "DELETE FROM tbg_origins.inventory_slots
             WHERE world_id = 1 AND character_id = $1 AND slot_index = $2",
            &[&s.victim, &inst.slot_index],
        )
        .await
        .map_err(statement_failure)?;
        tx.execute(
            "UPDATE tbg_origins.item_instances
             SET owner_character_id = NULL, location_kind = 'TradeEscrow', location_ref = $2
             WHERE instance_id = $1::text::uuid",
            &[&inst.instance_uuid, &escrow_ref],
        )
        .await
        .map_err(statement_failure)?;
        tx.execute(
            "INSERT INTO tbg_origins.death_loot_instances (
                 loot_id, instance_id, item_id, durability, max_durability, upgrade_level
             )
             VALUES ($1, $2::text::uuid, $3, $4, $5, $6)",
            &[
                &loot_id,
                &inst.instance_uuid,
                &inst.item_id,
                &inst.durability,
                &inst.max_durability,
                &inst.upgrade_level,
            ],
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

async fn choose_materials(
    tx: &Transaction<'_>,
    victim: i64,
    policy: RiskPolicy,
) -> Result<Vec<LootGood>, StorageError> {
    if policy.material_loot_pct == 0 || policy.material_loot_cap == 0 {
        return Ok(Vec::new());
    }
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
    let mut left = (total * i64::from(policy.material_loot_pct) / 100)
        .min(i64::from(policy.material_loot_cap));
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

struct SeizedCargo {
    mount_instance_id: i64,
    item_id: String,
    total_qty: i32,
    take_qty: i32,
    contract_id: Option<i64>,
}

async fn choose_cargo(
    tx: &Transaction<'_>,
    victim: i64,
    mount_instance: Option<i64>,
    pct: u8,
) -> Result<Vec<SeizedCargo>, StorageError> {
    let rows = if let Some(mid) = mount_instance {
        tx.query(
            "SELECT mount_instance_id, item_id, quantity, contract_id
             FROM tbg_origins.mount_cargo_items
             WHERE world_id = 1 AND owner_character_id = $1 AND mount_instance_id = $2
             ORDER BY quantity DESC, item_id
             FOR UPDATE",
            &[&victim, &mid],
        )
        .await
        .map_err(statement_failure)?
    } else {
        tx.query(
            "SELECT mount_instance_id, item_id, quantity, contract_id
             FROM tbg_origins.mount_cargo_items
             WHERE world_id = 1 AND owner_character_id = $1
             ORDER BY quantity DESC, item_id
             FOR UPDATE",
            &[&victim],
        )
        .await
        .map_err(statement_failure)?
    };
    let mut out = Vec::new();
    for row in rows {
        let total_qty: i32 = row.get(2);
        let take_qty = (((i64::from(total_qty) * i64::from(pct)) + 99) / 100)
            .clamp(0, i64::from(total_qty)) as i32;
        if take_qty > 0 {
            out.push(SeizedCargo {
                mount_instance_id: row.get(0),
                item_id: row.get(1),
                total_qty,
                take_qty,
                contract_id: row.get(3),
            });
        }
    }
    Ok(out)
}

struct SeizedEquip {
    slot_index: i16,
    instance_uuid: String,
    item_id: String,
    durability: i32,
    max_durability: i32,
    upgrade_level: i16,
}

/// Red Zone only: at most `cap` non-bound common Equipment instances in bag (never weapons,
/// never starter items, never BindOnPickup/BindOnEquip, never mounts/gear/vault/coins).
async fn choose_common_equipment(
    tx: &Transaction<'_>,
    victim: i64,
    cap: u8,
) -> Result<Vec<SeizedEquip>, StorageError> {
    let rows = tx
        .query(
            "SELECT s.slot_index, i.instance_id::text, i.item_id, i.durability, i.max_durability,
                    i.upgrade_level
             FROM tbg_origins.inventory_slots s
             JOIN tbg_origins.item_instances i ON i.instance_id = s.instance_id
             JOIN tbg_origins.item_definitions d ON d.item_id = i.item_id
             WHERE s.world_id = 1 AND s.character_id = $1
               AND i.location_kind = 'Inventory'
               AND NOT i.bound
               AND d.category = 'Equipment'
               AND d.bind_policy = 'None'
               AND i.upgrade_level <= 1
             ORDER BY s.slot_index
             LIMIT $2
             FOR UPDATE OF i",
            &[&victim, &i64::from(cap)],
        )
        .await
        .map_err(statement_failure)?;
    Ok(rows
        .into_iter()
        .map(|r| SeizedEquip {
            slot_index: r.get(0),
            instance_uuid: r.get(1),
            item_id: r.get(2),
            durability: r.get(3),
            max_durability: r.get(4),
            upgrade_level: r.get(5),
        })
        .collect())
}

pub(super) async fn goods_of(
    db: &impl GenericClient,
    loot: i64,
) -> Result<Vec<LootGood>, StorageError> {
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

pub(super) fn additions(goods: &[LootGood]) -> Vec<(&str, i32)> {
    goods
        .iter()
        .map(|g| (g.item_id.as_str(), i32::from(g.qty)))
        .collect()
}

/// Legacy ECO06 quick-claim from LifeView: honors winner priority & open-to-all policy.
pub(super) async fn claim(
    tx: &Transaction<'_>,
    who: i64,
    loot: i64,
) -> Result<LifeResult, StorageError> {
    let Some(row) = tx
        .query_opt(
            "SELECT victim_id, winner_id,
                    state = 'escrow' AND expires_at > clock_timestamp(),
                    COALESCE(winner_priority_until <= clock_timestamp(), false)
             FROM tbg_origins.death_loot WHERE loot_id = $1 AND world_id = 1 FOR UPDATE",
            &[&loot],
        )
        .await
        .map_err(statement_failure)?
    else {
        return Ok(LifeResult::NotOwned);
    };
    let (victim, winner, open, priority_ended): (i64, i64, bool, bool) =
        (row.get(0), row.get(1), row.get(2), row.get(3));
    if winner != who && !priority_ended {
        return Ok(LifeResult::NotOwned);
    }
    if !open {
        return Ok(LifeResult::Expired);
    }
    let goods = goods_of(tx, loot).await?;
    if !goods.is_empty() && !goods::apply(tx, who, &additions(&goods)).await? {
        return Ok(LifeResult::InventoryFull);
    }
    tx.execute(
        "DELETE FROM tbg_origins.death_loot_goods WHERE loot_id = $1",
        &[&loot],
    )
    .await
    .map_err(statement_failure)?;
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

/// Settle expired loot bags honoring each bag's immutable `expiry_policy`.
pub(crate) async fn expire(client: &mut Client) -> Result<usize, StorageError> {
    let tx = client.transaction().await.map_err(statement_failure)?;
    let due = tx
        .query(
            "SELECT loot_id, victim_id, expiry_policy, winner_id = victim_id
             FROM tbg_origins.death_loot
             WHERE world_id = 1 AND state = 'escrow' AND expires_at <= clock_timestamp()
             ORDER BY loot_id LIMIT 16 FOR UPDATE SKIP LOCKED",
            &[],
        )
        .await
        .map_err(statement_failure)?;
    for row in &due {
        let (loot, victim, policy, already_reclaim): (i64, i64, String, bool) =
            (row.get(0), row.get(1), row.get(2), row.get(3));
        if policy == "destroy_on_expiry" {
            let destroyed_ref = format!("expired_loot:{loot}");
            tx.execute(
                "UPDATE tbg_origins.item_instances i
                 SET location_kind = 'Destroyed', location_ref = $2, owner_character_id = NULL
                 FROM tbg_origins.death_loot_instances d
                 WHERE d.loot_id = $1 AND d.instance_id = i.instance_id",
                &[&loot, &destroyed_ref],
            )
            .await
            .map_err(statement_failure)?;
            tx.execute(
                "DELETE FROM tbg_origins.death_loot_instances WHERE loot_id = $1",
                &[&loot],
            )
            .await
            .map_err(statement_failure)?;
            tx.execute(
                "DELETE FROM tbg_origins.death_loot_goods WHERE loot_id = $1",
                &[&loot],
            )
            .await
            .map_err(statement_failure)?;
            tx.execute(
                "UPDATE tbg_origins.death_loot
                 SET state = 'destroyed', settled_at = clock_timestamp()
                 WHERE loot_id = $1",
                &[&loot],
            )
            .await
            .map_err(statement_failure)?;
        } else if !already_reclaim {
            let goods = goods_of(&tx, loot).await?;
            let returned =
                goods.is_empty() || goods::apply(&tx, victim, &additions(&goods)).await?;
            if returned {
                tx.execute(
                    "DELETE FROM tbg_origins.death_loot_goods WHERE loot_id = $1",
                    &[&loot],
                )
                .await
                .map_err(statement_failure)?;
                tx.execute(
                    "UPDATE tbg_origins.death_loot
                     SET state = 'returned', settled_at = clock_timestamp()
                     WHERE loot_id = $1",
                    &[&loot],
                )
                .await
                .map_err(statement_failure)?;
            } else {
                tx.execute(
                    &format!(
                        "UPDATE tbg_origins.death_loot
                         SET winner_id = victim_id,
                             winner_priority_until = clock_timestamp() + interval '{RECLAIM_DAYS} days',
                             expires_at = clock_timestamp() + interval '{RECLAIM_DAYS} days'
                         WHERE loot_id = $1"
                    ),
                    &[&loot],
                )
                .await
                .map_err(statement_failure)?;
            }
        }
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
    let mut by_loot: BTreeMap<i64, Vec<LootGood>> = BTreeMap::new();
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
        life: u32::try_from(row.get::<_, i64>(0)).map_err(|_| StorageError::Incompatible)?,
        by: row.get(1),
        lost,
    }))
}
