//! Durable stock and per-character offer counts, locked only during settlement.

use tokio_postgres::Transaction;

use super::{StorageError, Terms, statement_failure, terms::Stock};

pub(super) async fn read(
    tx: &Transaction<'_>,
    vendor: &str,
    terms: &Terms<'_>,
    lock: bool,
) -> Result<Option<u32>, StorageError> {
    let Some(stock) = terms.stock else {
        return Ok(None);
    };
    let id = terms.id;
    match stock {
        Stock::Legacy(max) => legacy(tx, vendor, id, terms.revision as u32, max, lock)
            .await
            .map(Some),
        Stock::Exchange { quantity, restock } => exchange(tx, vendor, id, quantity, restock, lock)
            .await
            .map(Some),
    }
}

async fn legacy(
    tx: &Transaction<'_>,
    vendor: &str,
    item: &str,
    revision: u32,
    max: u32,
    lock: bool,
) -> Result<u32, StorageError> {
    let max = i32::try_from(max).map_err(|_| StorageError::Incompatible)?;
    let revision = i32::try_from(revision).map_err(|_| StorageError::Incompatible)?;
    let row = if lock {
        tx.execute(
            "INSERT INTO tbg_origins.npc_shop_stock (world_id,shop_id,item_id,remaining_stock,price_revision)
             VALUES (1,$1,$2,$3,$4) ON CONFLICT DO NOTHING",
            &[&vendor, &item, &max, &revision],
        )
        .await
        .map_err(statement_failure)?;
        tx.query_opt(
            "SELECT remaining_stock FROM tbg_origins.npc_shop_stock
             WHERE world_id=1 AND shop_id=$1 AND item_id=$2 FOR UPDATE",
            &[&vendor, &item],
        )
        .await
        .map_err(statement_failure)?
    } else {
        tx.query_opt(
            "SELECT remaining_stock FROM tbg_origins.npc_shop_stock
             WHERE world_id=1 AND shop_id=$1 AND item_id=$2",
            &[&vendor, &item],
        )
        .await
        .map_err(statement_failure)?
    };
    let remaining = row
        .and_then(|row| row.get::<_, Option<i32>>(0))
        .unwrap_or(max);
    Ok(remaining.min(max) as u32)
}

async fn exchange(
    tx: &Transaction<'_>,
    vendor: &str,
    offer: &str,
    max: u32,
    restock: Option<u32>,
    lock: bool,
) -> Result<u32, StorageError> {
    let max = i32::try_from(max).map_err(|_| StorageError::Incompatible)?;
    let interval = restock.map(i64::from);
    if lock {
        tx.execute(
            "INSERT INTO tbg_origins.npc_exchange_stock (world_id,shop_id,offer_id,remaining)
             VALUES (1,$1,$2,$3) ON CONFLICT DO NOTHING",
            &[&vendor, &offer, &max],
        )
        .await
        .map_err(statement_failure)?;
        return tx.query_one(
            "UPDATE tbg_origins.npc_exchange_stock
             SET remaining=CASE
                   WHEN restocked_at+($4::bigint * interval '1 second') <= transaction_timestamp() THEN $3
                   ELSE LEAST(remaining,$3)
                 END,
                 restocked_at=CASE
                   WHEN restocked_at+($4::bigint * interval '1 second') <= transaction_timestamp()
                     THEN transaction_timestamp() ELSE restocked_at END
             WHERE world_id=1 AND shop_id=$1 AND offer_id=$2
             RETURNING remaining",
            &[&vendor, &offer, &max, &interval],
        ).await.map(|row| row.get::<_, i32>(0) as u32).map_err(statement_failure);
    }
    let row = tx.query_opt(
        "SELECT CASE WHEN restocked_at+($4::bigint * interval '1 second') <= transaction_timestamp()
                     THEN $3 ELSE LEAST(remaining,$3) END
         FROM tbg_origins.npc_exchange_stock WHERE world_id=1 AND shop_id=$1 AND offer_id=$2",
        &[&vendor, &offer, &max, &interval],
    ).await.map_err(statement_failure)?;
    Ok(row.map_or(max, |row| row.get::<_, i32>(0)) as u32)
}

pub(super) async fn consume(
    tx: &Transaction<'_>,
    vendor: &str,
    terms: &Terms<'_>,
    remaining: Option<u32>,
) -> Result<(), StorageError> {
    let Some(remaining) = remaining else {
        return Ok(());
    };
    let remaining = i32::try_from(remaining).map_err(|_| StorageError::Incompatible)?;
    let updated = match terms.stock {
        Some(Stock::Legacy(_)) => {
            tx.execute(
                "UPDATE tbg_origins.npc_shop_stock
             SET remaining_stock=$3,price_revision=$4,updated_at=transaction_timestamp()
             WHERE world_id=1 AND shop_id=$1 AND item_id=$2",
                &[&vendor, &terms.id, &remaining, &(terms.revision as i32)],
            )
            .await
        }
        Some(Stock::Exchange { .. }) => {
            tx.execute(
                "UPDATE tbg_origins.npc_exchange_stock SET remaining=$3
             WHERE world_id=1 AND shop_id=$1 AND offer_id=$2",
                &[&vendor, &terms.id, &remaining],
            )
            .await
        }
        None => return Err(StorageError::Incompatible),
    }
    .map_err(statement_failure)?;
    if updated != 1 {
        return Err(StorageError::Conflict);
    }
    Ok(())
}

pub(super) async fn within_limits(
    tx: &Transaction<'_>,
    who: i64,
    vendor: &str,
    terms: &Terms<'_>,
    quantity: u16,
) -> Result<bool, StorageError> {
    let Some(offer) = terms.exchange else {
        return Ok(true);
    };
    if offer.per_player_limit.is_none() && offer.per_day_limit.is_none() {
        return Ok(true);
    }
    // Own-wallet locking serializes every request by this character before this query.
    let row = tx
        .query_opt(
            "SELECT lifetime_count,
                CASE WHEN utc_day=(transaction_timestamp() AT TIME ZONE 'UTC')::date
                     THEN day_count ELSE 0 END
         FROM tbg_origins.npc_exchange_limits WHERE world_id=1 AND character_id=$1
           AND shop_id=$2 AND offer_id=$3",
            &[&who, &vendor, &terms.id],
        )
        .await
        .map_err(statement_failure)?;
    let (lifetime, daily) = row.map_or((0i64, 0i64), |row| (row.get(0), row.get(1)));
    let quantity = i128::from(quantity);
    Ok(offer
        .per_player_limit
        .is_none_or(|max| i128::from(lifetime) + quantity <= i128::from(max))
        && offer
            .per_day_limit
            .is_none_or(|max| i128::from(daily) + quantity <= i128::from(max)))
}

pub(super) async fn count_trade(
    tx: &Transaction<'_>,
    who: i64,
    vendor: &str,
    terms: &Terms<'_>,
    quantity: u16,
) -> Result<(), StorageError> {
    if !terms
        .exchange
        .is_some_and(|offer| offer.per_player_limit.is_some() || offer.per_day_limit.is_some())
    {
        return Ok(());
    }
    tx.execute(
        "INSERT INTO tbg_origins.npc_exchange_limits
             (world_id,character_id,shop_id,offer_id,lifetime_count,utc_day,day_count)
         VALUES(1,$1,$2,$3,$4,(transaction_timestamp() AT TIME ZONE 'UTC')::date,$4)
         ON CONFLICT (world_id,character_id,shop_id,offer_id) DO UPDATE SET
           lifetime_count=npc_exchange_limits.lifetime_count+excluded.lifetime_count,
           utc_day=excluded.utc_day,
           day_count=excluded.day_count+CASE WHEN npc_exchange_limits.utc_day=excluded.utc_day
                     THEN npc_exchange_limits.day_count ELSE 0 END",
        &[&who, &vendor, &terms.id, &i64::from(quantity)],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}
