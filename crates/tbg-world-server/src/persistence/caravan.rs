//! Authoritative mount commercial cargo and regional transport contracts (ADR-0057):
//! single economic location between bag and mount cargo, combat-tag transfer blocking,
//! and treasury-backed delivery payouts via the shared Tupi Coins ledger.

use tbg_world_backend::{
    ids::Uuid128,
    pg_store::monetary::{self, Operation, Settlement, Shortfall},
};
use tbg_world_core::content::CaravanConfig;
use tbg_world_protocol::{
    ActiveContract, CaravanAction, CaravanResult, CaravanView, CargoStack, MAX_CARGO_STACKS,
    TransportOffer,
};
use tokio_postgres::{Client, Transaction};

use crate::persistence::{StorageError, commit_failure, ground::goods, statement_failure};

#[derive(Clone, Copy)]
struct RouteDef {
    origin_service: &'static str,
    origin_merchant: &'static str,
    origin_region: u16,
    dest_service: &'static str,
    dest_merchant: &'static str,
    dest_region: u16,
    risk_tier: u8,
    risk_label: &'static str,
    item_id: &'static str,
    qty: u16,
    reward_coins: u32,
}

/// Regional trade routes connecting real seeded establishments and merchant treasuries.
const ROUTES: &[RouteDef] = &[
    RouteDef {
        origin_service: "forest_sawmill",
        origin_merchant: "forest_sawyer",
        origin_region: 2,
        dest_service: "resource_market",
        dest_merchant: "resource_trader",
        dest_region: 1,
        risk_tier: 1,
        risk_label: "yellow",
        item_id: "wood",
        qty: 16,
        reward_coins: 35,
    },
    RouteDef {
        origin_service: "basalt_quarry",
        origin_merchant: "basalt_quarryman",
        origin_region: 3,
        dest_service: "resource_market",
        dest_merchant: "resource_trader",
        dest_region: 1,
        risk_tier: 2,
        risk_label: "red",
        item_id: "cut_stone",
        qty: 18,
        reward_coins: 65,
    },
    RouteDef {
        origin_service: "highland_mine",
        origin_merchant: "highland_miner",
        origin_region: 4,
        dest_service: "resource_market",
        dest_merchant: "resource_trader",
        dest_region: 1,
        risk_tier: 2,
        risk_label: "red",
        item_id: "iron_ore",
        qty: 20,
        reward_coins: 110,
    },
    RouteDef {
        origin_service: "resource_farm",
        origin_merchant: "farm_steward",
        origin_region: 1,
        dest_service: "forest_sawmill",
        dest_merchant: "forest_sawyer",
        dest_region: 2,
        risk_tier: 1,
        risk_label: "yellow",
        item_id: "animal_feed",
        qty: 14,
        reward_coins: 30,
    },
    RouteDef {
        origin_service: "fiber_workshop",
        origin_merchant: "fiber_weaver",
        origin_region: 1,
        dest_service: "basalt_quarry",
        dest_merchant: "basalt_quarryman",
        dest_region: 3,
        risk_tier: 2,
        risk_label: "red",
        item_id: "fiber_rope",
        qty: 12,
        reward_coins: 55,
    },
    RouteDef {
        origin_service: "frontier_tannery",
        origin_merchant: "frontier_tanner",
        origin_region: 1,
        dest_service: "highland_mine",
        dest_merchant: "highland_miner",
        dest_region: 4,
        risk_tier: 2,
        risk_label: "red",
        item_id: "treated_leather",
        qty: 12,
        reward_coins: 95,
    },
];

#[derive(Clone, Debug)]
pub(crate) struct CaravanRequest {
    pub epoch: u64,
    pub revision: u64,
    pub who: i64,
    pub region_id: i64,
    pub risk_label: String,
    pub mount_instance: Option<u64>,
    pub mount_family: String,
    pub in_combat: bool,
    pub near_service: Option<String>,
    pub action: CaravanAction,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct CaravanOutcome {
    pub view: CaravanView,
    pub cargo_tier: u8,
    pub new_wallet: Option<(u64, u64)>,
}

fn offers_for(near_service: Option<&str>, duration_s: u16) -> Vec<TransportOffer> {
    ROUTES
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            near_service.is_none_or(|svc| svc == r.origin_service || svc == r.dest_service)
        })
        .map(|(i, r)| TransportOffer {
            offer_index: i as u8,
            origin_merchant: r.origin_service.to_owned(),
            destination_merchant: r.dest_service.to_owned(),
            origin_region: r.origin_region,
            destination_region: r.dest_region,
            risk_tier: r.risk_tier,
            item_id: r.item_id.to_owned(),
            qty: r.qty,
            reward_coins: r.reward_coins,
            duration_s,
        })
        .collect()
}

fn contract_status(s: &str) -> u8 {
    match s {
        "active" => 1,
        "delivered" => 2,
        "failed_stolen" => 3,
        _ => 4,
    }
}

async fn load_cargo_stacks(
    tx: &Transaction<'_>,
    who: i64,
    mount_id: i64,
) -> Result<(Vec<CargoStack>, u16), StorageError> {
    let rows = tx
        .query(
            "SELECT item_id, quantity, contract_id IS NOT NULL
             FROM tbg_origins.mount_cargo_items
             WHERE world_id = 1 AND owner_character_id = $1 AND mount_instance_id = $2
             ORDER BY item_id
             LIMIT $3",
            &[&who, &mount_id, &(MAX_CARGO_STACKS as i64)],
        )
        .await
        .map_err(statement_failure)?;
    let mut stacks = Vec::with_capacity(rows.len());
    let mut used: u32 = 0;
    for r in rows {
        let qty = u16::try_from(r.get::<_, i32>(1)).unwrap_or(0);
        used = used.saturating_add(u32::from(qty));
        stacks.push(CargoStack {
            item_id: r.get(0),
            qty,
            contract_locked: r.get(2),
        });
    }
    Ok((stacks, used.min(u32::from(u16::MAX)) as u16))
}

async fn load_active_contract(
    tx: &Transaction<'_>,
    who: i64,
) -> Result<Option<ActiveContract>, StorageError> {
    let Some(r) = tx
        .query_opt(
            "SELECT contract_id, origin_service_id, destination_service_id, destination_region_id,
                    item_id, quantity, reward_coins,
                    GREATEST(0, EXTRACT(EPOCH FROM deadline_at - clock_timestamp()))::float8,
                    state
             FROM tbg_origins.transport_contracts
             WHERE world_id = 1 AND carrier_character_id = $1
             ORDER BY (state = 'active') DESC, contract_id DESC
             LIMIT 1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
    else {
        return Ok(None);
    };
    let state: String = r.get(8);
    if state == "cancelled" {
        return Ok(None);
    }
    Ok(Some(ActiveContract {
        contract_id: u64::try_from(r.get::<_, i64>(0)).unwrap_or(1),
        origin_merchant: r.get(1),
        destination_merchant: r.get(2),
        destination_region: u16::try_from(r.get::<_, i64>(3)).unwrap_or(1),
        item_id: r.get(4),
        qty: u16::try_from(r.get::<_, i32>(5)).unwrap_or(0),
        reward_coins: u32::try_from(r.get::<_, i64>(6)).unwrap_or(0),
        expires_in_s: r.get::<_, f64>(7).ceil().clamp(0.0, 65535.0) as u16,
        status: contract_status(&state),
    }))
}

pub(crate) async fn perform(
    client: &mut Client,
    cfg: &CaravanConfig,
    req: CaravanRequest,
) -> Result<CaravanOutcome, StorageError> {
    let capacity = if req.mount_family.is_empty() {
        0
    } else {
        cfg.capacity_for_mount_key(&req.mount_family)
    };
    let Some(mount_u64) = req.mount_instance else {
        return Ok(CaravanOutcome {
            view: CaravanView {
                epoch: req.epoch,
                revision: req.revision,
                result: CaravanResult::NoActiveMount,
                mount_instance: 0,
                mount_family: String::new(),
                cargo_used: 0,
                cargo_capacity: 0,
                cargo_tier: 0,
                in_combat: req.in_combat,
                cargo: Vec::new(),
                active_contract: None,
                offers: offers_for(req.near_service.as_deref(), cfg.contract_deadline_s as u16),
            },
            cargo_tier: 0,
            new_wallet: None,
        });
    };
    let mount_id = i64::try_from(mount_u64).map_err(|_| StorageError::RejectedOperation)?;
    let tx = client.transaction().await.map_err(statement_failure)?;
    // Serialize all mutations for this character's inventory + cargo.
    let _ = goods::lock(&tx, req.who).await?;

    let mut result = CaravanResult::Ready;
    let mut new_wallet = None;

    if !req.enabled && !matches!(req.action, CaravanAction::Inspect) {
        result = CaravanResult::Unavailable;
    } else {
        match &req.action {
            CaravanAction::Inspect => {}
            CaravanAction::LoadCargo { item_id, qty } => {
                if req.in_combat {
                    result = CaravanResult::InCombat;
                } else {
                    let is_resource: bool = tx
                        .query_opt(
                            "SELECT category = 'Resource' FROM tbg_origins.item_definitions
                             WHERE item_id = $1",
                            &[item_id],
                        )
                        .await
                        .map_err(statement_failure)?
                        .is_some_and(|r| r.get::<_, bool>(0));
                    let (_, used) = load_cargo_stacks(&tx, req.who, mount_id).await?;
                    if !is_resource {
                        result = CaravanResult::Unavailable;
                    } else if u32::from(used) + u32::from(*qty) > u32::from(capacity) {
                        result = CaravanResult::OverCapacity;
                    } else if !goods::apply(&tx, req.who, &[(item_id.as_str(), -i32::from(*qty))])
                        .await?
                    {
                        result = CaravanResult::InsufficientItems;
                    } else {
                        tx.execute(
                            "INSERT INTO tbg_origins.mount_cargo_items (
                                 world_id, mount_instance_id, owner_character_id, item_id,
                                 quantity, origin_region_id, risk_tier
                             )
                             VALUES (1, $1, $2, $3, $4, $5, $6)
                             ON CONFLICT (world_id, mount_instance_id, item_id)
                             DO UPDATE SET quantity = tbg_origins.mount_cargo_items.quantity + EXCLUDED.quantity,
                                           updated_at = clock_timestamp()",
                            &[
                                &mount_id,
                                &req.who,
                                item_id,
                                &i32::from(*qty),
                                &req.region_id,
                                &req.risk_label,
                            ],
                        )
                        .await
                        .map_err(statement_failure)?;
                        result = CaravanResult::Applied;
                    }
                }
            }
            CaravanAction::UnloadCargo { item_id, qty } => {
                if req.in_combat {
                    result = CaravanResult::InCombat;
                } else {
                    let row = tx
                        .query_opt(
                            "SELECT quantity, contract_id FROM tbg_origins.mount_cargo_items
                             WHERE world_id = 1 AND mount_instance_id = $1
                               AND owner_character_id = $2 AND item_id = $3
                             FOR UPDATE",
                            &[&mount_id, &req.who, item_id],
                        )
                        .await
                        .map_err(statement_failure)?;
                    match row {
                        None => result = CaravanResult::InsufficientItems,
                        Some(r) => {
                            let have: i32 = r.get(0);
                            let locked: Option<i64> = r.get(1);
                            if locked.is_some() {
                                result = CaravanResult::Unavailable;
                            } else if have < i32::from(*qty) {
                                result = CaravanResult::InsufficientItems;
                            } else if !goods::apply(
                                &tx,
                                req.who,
                                &[(item_id.as_str(), i32::from(*qty))],
                            )
                            .await?
                            {
                                result = CaravanResult::OverCapacity;
                            } else if have == i32::from(*qty) {
                                tx.execute(
                                    "DELETE FROM tbg_origins.mount_cargo_items
                                     WHERE world_id = 1 AND mount_instance_id = $1 AND item_id = $2",
                                    &[&mount_id, item_id],
                                )
                                .await
                                .map_err(statement_failure)?;
                                result = CaravanResult::Applied;
                            } else {
                                tx.execute(
                                    "UPDATE tbg_origins.mount_cargo_items
                                     SET quantity = quantity - $3, updated_at = clock_timestamp()
                                     WHERE world_id = 1 AND mount_instance_id = $1 AND item_id = $2",
                                    &[&mount_id, item_id, &i32::from(*qty)],
                                )
                                .await
                                .map_err(statement_failure)?;
                                result = CaravanResult::Applied;
                            }
                        }
                    }
                }
            }
            CaravanAction::AcceptContract { offer_index } => {
                let Some(route) = ROUTES.get(usize::from(*offer_index)) else {
                    result = CaravanResult::Unavailable;
                    let (cargo, cargo_used) = load_cargo_stacks(&tx, req.who, mount_id).await?;
                    let active_contract = load_active_contract(&tx, req.who).await?;
                    let tier = CaravanConfig::cargo_visual_tier(cargo_used, capacity);
                    tx.commit().await.map_err(commit_failure)?;
                    return Ok(CaravanOutcome {
                        view: CaravanView {
                            epoch: req.epoch,
                            revision: req.revision,
                            result,
                            mount_instance: mount_u64,
                            mount_family: req.mount_family,
                            cargo_used,
                            cargo_capacity: capacity,
                            cargo_tier: tier,
                            in_combat: req.in_combat,
                            cargo,
                            active_contract,
                            offers: offers_for(
                                req.near_service.as_deref(),
                                cfg.contract_deadline_s as u16,
                            ),
                        },
                        cargo_tier: tier,
                        new_wallet: None,
                    });
                };
                if req.in_combat {
                    result = CaravanResult::InCombat;
                } else if req.near_service.as_deref() != Some(route.origin_service) {
                    result = CaravanResult::OutOfRange;
                } else {
                    let has_active: bool = tx
                        .query_one(
                            "SELECT EXISTS(
                                 SELECT 1 FROM tbg_origins.transport_contracts
                                 WHERE world_id = 1 AND carrier_character_id = $1 AND state = 'active'
                             )",
                            &[&req.who],
                        )
                        .await
                        .map_err(statement_failure)?
                        .get(0);
                    let (_, used) = load_cargo_stacks(&tx, req.who, mount_id).await?;
                    if has_active {
                        result = CaravanResult::AlreadyHasContract;
                    } else if u32::from(used) + u32::from(route.qty) > u32::from(capacity) {
                        result = CaravanResult::OverCapacity;
                    } else {
                        // Verify destination merchant treasury can pay on delivery.
                        let treasury: i64 = tx
                            .query_opt(
                                "SELECT treasury FROM tbg_origins.merchants
                                 WHERE world_id = 1 AND merchant_id = $1",
                                &[&route.dest_merchant],
                            )
                            .await
                            .map_err(statement_failure)?
                            .map_or(0, |r| r.get(0));
                        if treasury < i64::from(route.reward_coins) {
                            result = CaravanResult::NotEnoughTreasury;
                        } else {
                            // Reserve real stock from origin merchant if tracked (never fabricate).
                            let stock_row = tx
                                .query_opt(
                                    "SELECT remaining_stock FROM tbg_origins.npc_shop_stock
                                     WHERE world_id = 1 AND shop_id = $1 AND item_id = $2
                                     FOR UPDATE",
                                    &[&route.origin_merchant, &route.item_id],
                                )
                                .await
                                .map_err(statement_failure)?;
                            let stock_ok = match stock_row {
                                Some(r) => {
                                    let rem: i32 = r.get::<_, Option<i32>>(0).unwrap_or(0);
                                    if rem >= i32::from(route.qty) {
                                        tx.execute(
                                            "UPDATE tbg_origins.npc_shop_stock
                                             SET remaining_stock = remaining_stock - $3,
                                                 updated_at = clock_timestamp()
                                             WHERE world_id = 1 AND shop_id = $1 AND item_id = $2",
                                            &[
                                                &route.origin_merchant,
                                                &route.item_id,
                                                &i32::from(route.qty),
                                            ],
                                        )
                                        .await
                                        .map_err(statement_failure)?;
                                        true
                                    } else {
                                        false
                                    }
                                }
                                None => false,
                            };
                            if !stock_ok {
                                result = CaravanResult::InsufficientItems;
                            } else {
                                let dur = i32::from(cfg.contract_deadline_s as u16);
                                let contract_id: i64 = tx
                                    .query_one(
                                        &format!(
                                            "INSERT INTO tbg_origins.transport_contracts (
                                                 world_id, carrier_character_id, mount_instance_id,
                                                 origin_service_id, origin_region_id,
                                                 destination_service_id, destination_region_id,
                                                 item_id, quantity, reward_coins,
                                                 treasury_merchant_id, risk_tier, deadline_at
                                             )
                                             VALUES (
                                                 1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11,
                                                 clock_timestamp() + interval '{dur} seconds'
                                             )
                                             RETURNING contract_id"
                                        ),
                                        &[
                                            &req.who,
                                            &mount_id,
                                            &route.origin_service,
                                            &i64::from(route.origin_region),
                                            &route.dest_service,
                                            &i64::from(route.dest_region),
                                            &route.item_id,
                                            &i32::from(route.qty),
                                            &i64::from(route.reward_coins),
                                            &route.dest_merchant,
                                            &route.risk_label,
                                        ],
                                    )
                                    .await
                                    .map_err(statement_failure)?
                                    .get(0);
                                tx.execute(
                                    "INSERT INTO tbg_origins.mount_cargo_items (
                                         world_id, mount_instance_id, owner_character_id, item_id,
                                         quantity, origin_region_id, risk_tier, contract_id
                                     )
                                     VALUES (1, $1, $2, $3, $4, $5, $6, $7)
                                     ON CONFLICT (world_id, mount_instance_id, item_id)
                                     DO UPDATE SET quantity = tbg_origins.mount_cargo_items.quantity + EXCLUDED.quantity,
                                                   contract_id = EXCLUDED.contract_id,
                                                   updated_at = clock_timestamp()",
                                    &[
                                        &mount_id,
                                        &req.who,
                                        &route.item_id,
                                        &i32::from(route.qty),
                                        &i64::from(route.origin_region),
                                        &route.risk_label,
                                        &contract_id,
                                    ],
                                )
                                .await
                                .map_err(statement_failure)?;
                                result = CaravanResult::Applied;
                            }
                        }
                    }
                }
            }
            CaravanAction::DeliverContract { contract_id } => {
                let cid =
                    i64::try_from(*contract_id).map_err(|_| StorageError::RejectedOperation)?;
                let row = tx
                    .query_opt(
                        "SELECT mount_instance_id, destination_service_id, treasury_merchant_id,
                                item_id, quantity, reward_coins, state,
                                deadline_at > clock_timestamp()
                         FROM tbg_origins.transport_contracts
                         WHERE world_id = 1 AND contract_id = $1 AND carrier_character_id = $2
                         FOR UPDATE",
                        &[&cid, &req.who],
                    )
                    .await
                    .map_err(statement_failure)?;
                match row {
                    None => result = CaravanResult::Unavailable,
                    Some(r) => {
                        let (cmount, dest_svc, dest_merchant, item_id, qty, reward, state, live): (
                            i64,
                            String,
                            String,
                            String,
                            i32,
                            i64,
                            String,
                            bool,
                        ) = (
                            r.get(0),
                            r.get(1),
                            r.get(2),
                            r.get(3),
                            r.get(4),
                            r.get(5),
                            r.get(6),
                            r.get(7),
                        );
                        if state != "active" || !live {
                            result = CaravanResult::Expired;
                        } else if req.near_service.as_deref() != Some(dest_svc.as_str()) {
                            result = CaravanResult::OutOfRange;
                        } else {
                            let have_cargo: i32 = tx
                                .query_opt(
                                    "SELECT quantity FROM tbg_origins.mount_cargo_items
                                     WHERE world_id = 1 AND mount_instance_id = $1
                                       AND owner_character_id = $2 AND item_id = $3
                                     FOR UPDATE",
                                    &[&cmount, &req.who, &item_id],
                                )
                                .await
                                .map_err(statement_failure)?
                                .map_or(0, |row| row.get(0));
                            if have_cargo < qty {
                                result = CaravanResult::InsufficientItems;
                            } else {
                                // Pay strictly out of destination merchant treasury (NEVER mint!).
                                let op_uuid =
                                    Uuid128::random_v4().map_err(|_| StorageError::Conflict)?;
                                let op = Operation {
                                    world: 1,
                                    id: op_uuid,
                                    kind: "caravan_delivery",
                                };
                                match monetary::settle_with_merchant(
                                    &tx,
                                    op,
                                    req.who,
                                    &dest_merchant,
                                    -reward,
                                )
                                .await
                                .map_err(|_| StorageError::Conflict)?
                                {
                                    Settlement::Applied { wallet, .. } => {
                                        let tx_id = monetary::transaction_id(&tx, &op)
                                            .await
                                            .map_err(|_| StorageError::Conflict)?;
                                        if have_cargo == qty {
                                            tx.execute(
                                                "DELETE FROM tbg_origins.mount_cargo_items
                                                 WHERE world_id = 1 AND mount_instance_id = $1 AND item_id = $2",
                                                &[&cmount, &item_id],
                                            )
                                            .await
                                            .map_err(statement_failure)?;
                                        } else {
                                            tx.execute(
                                                "UPDATE tbg_origins.mount_cargo_items
                                                 SET quantity = quantity - $3, contract_id = NULL,
                                                     updated_at = clock_timestamp()
                                                 WHERE world_id = 1 AND mount_instance_id = $1 AND item_id = $2",
                                                &[&cmount, &item_id, &qty],
                                            )
                                            .await
                                            .map_err(statement_failure)?;
                                        }
                                        // Credit destination merchant stock (bounded by maximum_stock).
                                        tx.execute(
                                            "UPDATE tbg_origins.npc_shop_stock
                                             SET remaining_stock = LEAST(
                                                     COALESCE(maximum_stock, remaining_stock + $3),
                                                     remaining_stock + $3
                                                 ),
                                                 updated_at = clock_timestamp()
                                             WHERE world_id = 1 AND shop_id = $1 AND item_id = $2",
                                            &[&dest_merchant, &item_id, &qty],
                                        )
                                        .await
                                        .map_err(statement_failure)?;
                                        tx.execute(
                                            "UPDATE tbg_origins.transport_contracts
                                             SET state = 'delivered',
                                                 settled_at = clock_timestamp(),
                                                 receipt_tx_id = $2::text::uuid
                                             WHERE contract_id = $1",
                                            &[&cid, &tx_id],
                                        )
                                        .await
                                        .map_err(statement_failure)?;
                                        new_wallet = Some((
                                            u64::try_from(wallet.available).unwrap_or(0),
                                            u64::try_from(wallet.revision).unwrap_or(1),
                                        ));
                                        result = CaravanResult::Applied;
                                    }
                                    Settlement::Short(Shortfall::Merchant) => {
                                        result = CaravanResult::NotEnoughTreasury;
                                    }
                                    _ => result = CaravanResult::Unavailable,
                                }
                            }
                        }
                    }
                }
            }
            CaravanAction::CancelContract { contract_id } => {
                let cid =
                    i64::try_from(*contract_id).map_err(|_| StorageError::RejectedOperation)?;
                let updated = tx
                    .query_opt(
                        "UPDATE tbg_origins.transport_contracts
                         SET state = 'cancelled', settled_at = clock_timestamp()
                         WHERE world_id = 1 AND contract_id = $1
                           AND carrier_character_id = $2 AND state = 'active'
                         RETURNING mount_instance_id, item_id, quantity",
                        &[&cid, &req.who],
                    )
                    .await
                    .map_err(statement_failure)?;
                if let Some(r) = updated {
                    let cmount: i64 = r.get(0);
                    let item_id: String = r.get(1);
                    let qty: i32 = r.get(2);
                    tx.execute(
                        "DELETE FROM tbg_origins.mount_cargo_items
                         WHERE world_id = 1 AND mount_instance_id = $1
                           AND item_id = $2 AND contract_id = $3 AND quantity <= $4",
                        &[&cmount, &item_id, &cid, &qty],
                    )
                    .await
                    .map_err(statement_failure)?;
                    tx.execute(
                        "UPDATE tbg_origins.mount_cargo_items
                         SET quantity = quantity - $4, contract_id = NULL
                         WHERE world_id = 1 AND mount_instance_id = $1
                           AND item_id = $2 AND contract_id = $3 AND quantity > $4",
                        &[&cmount, &item_id, &cid, &qty],
                    )
                    .await
                    .map_err(statement_failure)?;
                    result = CaravanResult::Applied;
                } else {
                    result = CaravanResult::Unavailable;
                }
            }
        }
    }

    let (cargo, cargo_used) = load_cargo_stacks(&tx, req.who, mount_id).await?;
    let active_contract = load_active_contract(&tx, req.who).await?;
    let tier = CaravanConfig::cargo_visual_tier(cargo_used, capacity);
    tx.commit().await.map_err(commit_failure)?;
    Ok(CaravanOutcome {
        view: CaravanView {
            epoch: req.epoch,
            revision: req
                .revision
                .saturating_add(u64::from(result == CaravanResult::Applied)),
            result,
            mount_instance: mount_u64,
            mount_family: req.mount_family,
            cargo_used,
            cargo_capacity: capacity,
            cargo_tier: tier,
            in_combat: req.in_combat,
            cargo,
            active_contract,
            offers: offers_for(req.near_service.as_deref(), cfg.contract_deadline_s as u16),
        },
        cargo_tier: tier,
        new_wallet,
    })
}

/// Deadline sweep expiring overdue transport contracts and clearing their locked cargo.
pub(crate) async fn expire_contracts(client: &mut Client) -> Result<usize, StorageError> {
    let tx = client.transaction().await.map_err(statement_failure)?;
    let expired = tx
        .query(
            "UPDATE tbg_origins.transport_contracts
             SET state = 'expired', settled_at = clock_timestamp()
             WHERE world_id = 1 AND state = 'active' AND deadline_at <= clock_timestamp()
             RETURNING contract_id",
            &[],
        )
        .await
        .map_err(statement_failure)?;
    for row in &expired {
        let cid: i64 = row.get(0);
        tx.execute(
            "DELETE FROM tbg_origins.mount_cargo_items
             WHERE world_id = 1 AND contract_id = $1",
            &[&cid],
        )
        .await
        .map_err(statement_failure)?;
    }
    tx.commit().await.map_err(commit_failure)?;
    Ok(expired.len())
}
