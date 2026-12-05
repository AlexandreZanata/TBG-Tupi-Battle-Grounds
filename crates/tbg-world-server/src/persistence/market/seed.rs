//! Bind catalog merchants to the world at `migrate`, and the operator's explicit restock and
//! treasury funding. Each seed, restock and funding is idempotent by its key; nothing refills
//! on a restart, and a lowered maximum never destroys goods silently.
use super::production;
use crate::persistence::{StorageError, ground::rules::Hunting, statement_failure};
use sha2::{Digest, Sha256};
use tbg_world_backend::{
    content::{MerchantDef, NpcShopDef, TradeOfferDef},
    ids::Uuid128,
    monetary::TUPI_COINS,
    pg_store::monetary::{self, Coins, Funded, Funding},
    production::Rate,
};
use tbg_world_core::content::{Catalog, ServiceAvailability};
use tokio_postgres::Transaction;

fn operation_id(domain: &str) -> Result<Uuid128, StorageError> {
    let digest = Sha256::digest(domain.as_bytes());
    let mut raw = [0u8; 16];
    raw.copy_from_slice(&digest[..16]);
    raw[6] = (raw[6] & 0x0f) | 0x50;
    raw[8] = (raw[8] & 0x3f) | 0x80;
    Uuid128::parse_hyphenated(&crate::persistence::uuid_text(u128::from_be_bytes(raw)))
        .map_err(|_| StorageError::Incompatible)
}

/// Every available buy, sell, barter or orders capability must have exactly one bound
/// merchant, and every merchant must stand at a counter of its own region (ECO07: counters
/// exist outside the capital, so a mistyped region would fund an unreachable treasury).
pub(crate) fn check_bindings(catalog: &Catalog, hunting: &Hunting) -> Result<(), StorageError> {
    for shop in hunting.catalog.shops.values() {
        let Some(merchant) = &shop.merchant else {
            continue;
        };
        let placed = catalog.regions().iter().any(|region| {
            region.key() == shop.region_id
                && region
                    .settlement_services()
                    .iter()
                    .any(|service| service.id == merchant.service_id)
        });
        if !placed {
            tracing::error!(merchant = %shop.id, "a merchant has no counter in its region");
            return Err(StorageError::Incompatible);
        }
    }
    let commerce = ["buy", "sell", "barter", "orders"];
    for region in catalog.regions() {
        for service in region.settlement_services() {
            let open = service.capabilities.iter().any(|c| {
                commerce.contains(&c.id.as_str())
                    && c.availability == ServiceAvailability::Available
            });
            let bound = hunting.catalog.shops.values().any(|s| {
                s.region_id == region.key()
                    && s.merchant
                        .as_ref()
                        .is_some_and(|m| m.service_id == service.id)
            });
            if open && !bound {
                tracing::error!(service = %service.id, "a commerce counter has no merchant");
                return Err(StorageError::Incompatible);
            }
        }
    }
    Ok(())
}

async fn bind(
    tx: &Transaction<'_>,
    shop: &NpcShopDef,
    m: &MerchantDef,
) -> Result<(), StorageError> {
    let price_revision =
        i32::try_from(shop.price_revision).map_err(|_| StorageError::Incompatible)?;
    tx.execute(
        "INSERT INTO tbg_origins.merchants (world_id, merchant_id, service_id, owner_type,
             owner_id, currency_key, pricing_mode, stock_mode, price_revision, region_id)
         VALUES (1, $1, $2, $3, $4, $5, 'catalog', 'shared', $6, $7)
         ON CONFLICT (world_id, merchant_id) DO UPDATE
         SET service_id = excluded.service_id, price_revision = excluded.price_revision,
             region_id = excluded.region_id",
        &[
            &shop.id,
            &m.service_id,
            &m.owner_type.key(),
            &m.owner_id,
            &m.currency_key,
            &price_revision,
            &shop.region_id,
        ],
    )
    .await
    .map_err(statement_failure)?;
    for trade in &m.trades {
        let initial = i32::try_from(trade.initial_stock).map_err(|_| StorageError::Incompatible)?;
        let maximum = i32::try_from(trade.maximum_stock).map_err(|_| StorageError::Incompatible)?;
        let created = tx
            .execute(
                "INSERT INTO tbg_origins.npc_shop_stock (world_id, shop_id, item_id,
                     remaining_stock, maximum_stock, price_revision)
                 VALUES (1, $1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
                &[
                    &shop.id,
                    &trade.item_id,
                    &initial,
                    &maximum,
                    &price_revision,
                ],
            )
            .await
            .map_err(statement_failure)?;
        if created == 1 && initial > 0 {
            stock_event(
                tx,
                &shop.id,
                "seed",
                &trade.item_id,
                initial,
                "catalog initial stock",
            )
            .await?;
        }
        // A maximum below the goods on the shelf needs an explicit discard first.
        let kept = tx
            .execute(
                "UPDATE tbg_origins.npc_shop_stock SET maximum_stock = $3, price_revision = $4
                 WHERE world_id = 1 AND shop_id = $1 AND item_id = $2 AND remaining_stock <= $3",
                &[&shop.id, &trade.item_id, &maximum, &price_revision],
            )
            .await
            .map_err(statement_failure)?;
        if kept != 1 {
            tracing::error!(merchant = %shop.id, item = %trade.item_id, "stock above new maximum");
            return Err(StorageError::Incompatible);
        }
        bind_production(tx, &shop.id, trade).await?;
    }
    Ok(())
}

/// Settle the production a row earned under its stored rate up to now, then store the
/// catalog's rate from now on. A changed rate never rewrites production already earned.
async fn bind_production(
    tx: &Transaction<'_>,
    merchant: &str,
    trade: &TradeOfferDef,
) -> Result<(), StorageError> {
    let stock = production::lock(tx, merchant, &trade.item_id).await?;
    let advanced = stock.projected();
    production::store(
        tx,
        merchant,
        &trade.item_id,
        &stock,
        advanced,
        advanced.level.remaining,
    )
    .await?;
    let rate = trade.production.map_or(Rate::NONE, |p| Rate {
        per_hour: p.per_hour,
        capacity: i32::try_from(p.capacity).unwrap_or(i32::MAX),
        enabled: p.enabled,
    });
    tx.execute(
        "UPDATE tbg_origins.npc_shop_stock
         SET production_per_hour = $3, production_capacity = $4, production_enabled = $5,
             produced_at = CASE WHEN $3 = 0 THEN produced_at
                                ELSE GREATEST(COALESCE(produced_at, clock_timestamp()),
                                              clock_timestamp()) END,
             production_remainder = CASE WHEN $3 = 0 THEN 0 ELSE production_remainder END
         WHERE world_id = 1 AND shop_id = $1 AND item_id = $2",
        &[
            &merchant,
            &trade.item_id,
            &rate.per_hour,
            &rate.capacity,
            &rate.enabled,
        ],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

async fn stock_event(
    tx: &Transaction<'_>,
    merchant: &str,
    key: &str,
    item: &str,
    delta: i32,
    reason: &str,
) -> Result<bool, StorageError> {
    Ok(tx
        .execute(
            "INSERT INTO tbg_origins.merchant_stock_events
                 (world_id, merchant_id, event_key, item_id, delta, reason)
             VALUES (1, $1, $2, $3, $4, $5) ON CONFLICT DO NOTHING",
            &[&merchant, &key, &item, &delta, &reason],
        )
        .await
        .map_err(statement_failure)?
        == 1)
}

/// Create coins for a treasury once per key: the catalog seed or an operator decision.
pub(crate) async fn fund(
    tx: &Transaction<'_>,
    merchant: &str,
    amount: i64,
    key: &str,
    reason: &str,
    content_revision: i64,
) -> Result<bool, StorageError> {
    let policy = TUPI_COINS
        .as_ref()
        .map_err(|_| StorageError::Incompatible)?;
    let operation = monetary::Operation {
        id: operation_id(&format!("TBG-MERCHANT-FUNDING:{merchant}:{key}"))?,
        kind: "merchant_funding",
        world: 1,
    };
    let funding = Funding {
        merchant,
        amount: Coins::new(amount).map_err(|_| StorageError::RejectedOperation)?,
        event_key: key,
        content_revision,
        reason,
    };
    match monetary::fund_treasury(tx, policy, operation, &funding).await {
        Ok(Funded::Applied { .. }) => Ok(true),
        Ok(Funded::Replayed) => Ok(false),
        Err(error) => {
            tracing::error!(%error, %merchant, "merchant funding refused");
            Err(StorageError::RejectedOperation)
        }
    }
}

/// Add goods to a stock once per key, never above its maximum.
pub(crate) async fn restock(
    tx: &Transaction<'_>,
    merchant: &str,
    item: &str,
    quantity: i32,
    key: &str,
) -> Result<bool, StorageError> {
    if quantity <= 0 {
        return Err(StorageError::RejectedOperation);
    }
    if !stock_event(tx, merchant, key, item, quantity, "operator restock").await? {
        return Ok(false);
    }
    let moved = tx
        .execute(
            "UPDATE tbg_origins.npc_shop_stock SET remaining_stock = remaining_stock + $3,
                 updated_at = clock_timestamp()
             WHERE world_id = 1 AND shop_id = $1 AND item_id = $2
               AND remaining_stock + $3 <= maximum_stock",
            &[&merchant, &item, &quantity],
        )
        .await
        .map_err(statement_failure)?;
    if moved != 1 {
        return Err(StorageError::RejectedOperation);
    }
    Ok(true)
}

/// Bind every catalog merchant: identity, stock seeded once, treasury funded once.
pub(crate) async fn seed(
    tx: &Transaction<'_>,
    hunting: &Hunting,
    content_revision: i64,
) -> Result<(), StorageError> {
    for shop in hunting.catalog.shops.values() {
        let Some(merchant) = &shop.merchant else {
            continue;
        };
        bind(tx, shop, merchant).await?;
        if merchant.initial_treasury > 0 {
            let key = format!("seed:{}", shop.id);
            fund(
                tx,
                &shop.id,
                merchant.initial_treasury,
                &key,
                "catalog initial treasury",
                content_revision,
            )
            .await?;
        }
    }
    Ok(())
}
