//! Settle one revalidated shop offer or recipe atomically, keyed by an immutable operation receipt.

use std::time::{SystemTime, UNIX_EPOCH};

use tbg_world_backend::{
    error::BackendError,
    ids::Uuid128,
    pg_store::{
        receipts::{
            DurableReceiptCheck, check_durable_receipt, enqueue_durable_outbox,
            record_durable_receipt,
        },
        wallet::PgWalletRow,
    },
    transactions::{IDEMPOTENCY_RETENTION_MS, fingerprint_payload},
};
use tokio_postgres::Transaction;

use super::{
    Reply, Request, Status, StorageError, Terms, Vendor, craft,
    inventory::{Grant, Inventory},
    post_wallet, statement_failure, stock,
    wallet::backend_failure,
};

const MAX_BATCH: u16 = 25;
const CLOCK_SKEW_MS: u64 = 300_000;

pub(super) struct Command<'a> {
    pub operation: u128,
    pub vendor: &'a str,
    pub entry: &'a str,
    pub revision: u64,
    pub quantity: u16,
}

struct Trade<'a> {
    request: &'a Request,
    command: Command<'a>,
    actor: i64,
    wallet: PgWalletRow,
    operation: Uuid128,
    actor_id: String,
    fingerprint: [u8; 32],
}

pub(super) async fn execute(
    tx: &Transaction<'_>,
    request: &Request,
    actor: i64,
    wallet: PgWalletRow,
    command: Command<'_>,
) -> Result<Reply, StorageError> {
    let reply = Reply::start(wallet);
    let operation = Uuid128::from_u128(command.operation);
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|time| u64::try_from(time.as_millis()).ok())
        .ok_or(StorageError::Unavailable)?;
    if !(1..=MAX_BATCH).contains(&command.quantity)
        || command.vendor.len() > 64
        || command.entry.len() > 64
        || operation.v7_timestamp_ms().is_none_or(|stamp| {
            stamp > now_ms.saturating_add(CLOCK_SKEW_MS)
                || now_ms.saturating_sub(stamp) >= IDEMPOTENCY_RETENTION_MS
        })
    {
        return Ok(reply.outcome(Status::Invalid));
    }
    let actor_id = format!("char:{}", request.character);
    let fingerprint = fingerprint_payload(
        "exp_commerce_v1",
        &(
            1u64,
            request.character,
            command.vendor,
            command.entry,
            command.revision,
            command.quantity,
        ),
    )
    .map_err(backend_failure)?;
    match check_durable_receipt(tx, &actor_id, operation, fingerprint, now_ms).await {
        Ok(DurableReceiptCheck::Replay(json)) => {
            let mut recorded: Reply =
                serde_json::from_str(&json).map_err(|_| StorageError::Incompatible)?;
            recorded.update_wallet(wallet);
            Ok(recorded)
        }
        Ok(DurableReceiptCheck::Fresh) => {
            Trade {
                request,
                command,
                actor,
                wallet,
                operation,
                actor_id,
                fingerprint,
            }
            .apply(tx, reply)
            .await
        }
        Err(BackendError::IdempotencyConflict(_)) => Ok(reply.outcome(Status::Conflict)),
        Err(BackendError::Expired(_)) => Ok(reply.outcome(Status::Invalid)),
        Err(error) => Err(backend_failure(error)),
    }
}

impl Trade<'_> {
    async fn apply(self, tx: &Transaction<'_>, mut reply: Reply) -> Result<Reply, StorageError> {
        let Some(vendor) = Vendor::pick(self.request, Some(self.command.vendor)) else {
            return Ok(reply.outcome(Status::OutOfRange));
        };
        let entries = vendor.entries(&self.request.catalog);
        let Some((page, terms)) = entries
            .iter()
            .enumerate()
            .find(|(_, offer)| offer.id == self.command.entry)
        else {
            return Ok(reply.outcome(Status::Unavailable));
        };
        reply.select(vendor, page, entries.len());
        let mut inventory = Inventory::load(tx, self.actor).await?;
        let available = is_available(tx, self.actor, terms).await?;
        let remaining = stock::read(
            tx,
            vendor.id(),
            terms,
            available && self.command.revision == terms.revision,
        )
        .await?;
        reply.offer(terms, &inventory, remaining, available);
        let quantity = self.command.quantity;
        if self.command.revision != terms.revision {
            return Ok(reply.outcome(Status::Stale));
        }
        if !available {
            return Ok(reply.outcome(Status::Unavailable));
        }
        if remaining.is_some_and(|stock| stock < u32::from(quantity)) {
            return Ok(reply.outcome(Status::SoldOut));
        }
        let rejection = self.validate(tx, terms, vendor.id()).await?;
        if let Some(status) = rejection {
            return Ok(reply.outcome(status));
        }
        if !terms
            .inputs
            .iter()
            .all(|item| inventory.take(item, quantity))
        {
            return Ok(reply.outcome(Status::InsufficientItems));
        }
        self.commit(tx, reply, terms, vendor.id(), remaining, inventory)
            .await
    }

    async fn validate(
        &self,
        tx: &Transaction<'_>,
        terms: &Terms<'_>,
        vendor: &str,
    ) -> Result<Option<Status>, StorageError> {
        let units = self.command.quantity;
        if !stock::within_limits(tx, self.actor, vendor, terms, units).await? {
            return Ok(Some(Status::Limit));
        }
        let xp: i64 = tx
            .query_one(
                "SELECT GREATEST(loc.experience,p.xp)
             FROM tbg_origins.character_locations loc
             JOIN tbg_origins.character_progression p USING(world_id,character_id)
             WHERE loc.world_id=1 AND loc.character_id=$1",
                &[&self.actor],
            )
            .await
            .map_err(statement_failure)?
            .get(0);
        let level = self.request.catalog.level_for_xp(xp as u64).level;
        if level < terms.level {
            return Ok(Some(Status::Level));
        }
        if total(terms.coins_cost, units)? > self.wallet.available {
            return Ok(Some(Status::InsufficientCoins));
        }
        if let Some(recipe) = terms.recipe {
            if (recipe.duration_seconds > 0 || recipe.upgrade_target_item_id.is_some())
                && units != 1
            {
                return Ok(Some(Status::Invalid));
            }
            if recipe.duration_seconds > 0 && craft::pending(tx, self.actor).await?.is_some() {
                return Ok(Some(Status::CraftBusy));
            }
        }
        Ok(None)
    }

    async fn commit(
        &self,
        tx: &Transaction<'_>,
        mut reply: Reply,
        terms: &Terms<'_>,
        vendor: &str,
        remaining: Option<u32>,
        mut inventory: Inventory,
    ) -> Result<Reply, StorageError> {
        let quantity = self.command.quantity;
        let grants: Vec<_> = terms
            .outputs
            .iter()
            .map(|item| Grant::new(&self.request.catalog, item, quantity))
            .collect::<Result<_, _>>()?;
        let duration = terms.recipe.map_or(0, |recipe| recipe.duration_seconds);
        let target = terms
            .recipe
            .and_then(|recipe| recipe.upgrade_target_item_id.as_deref());
        if let Some(target) = target {
            let Some(instance) = inventory.upgrade_target(target) else {
                return Ok(reply.outcome(Status::InsufficientItems));
            };
            if !craft::upgrade(tx, instance, self.actor).await? {
                return Ok(reply.outcome(Status::Unavailable));
            }
        } else if duration == 0 && !grants.iter().all(|grant| inventory.grant(grant)) {
            return Ok(reply.outcome(Status::InventoryFull));
        }

        let fee = total(terms.coins_cost, quantity)?;
        let payout = total(terms.coins_payout, quantity)?;
        let kind = if terms.recipe.is_some() {
            "exp_craft"
        } else {
            "exp_npc_exchange"
        };
        let wallet = post_wallet(tx, self.operation, kind, self.wallet, payout - fee).await?;
        inventory
            .persist(tx, self.actor, self.operation, kind)
            .await?;
        let remaining = remaining.map(|count| count - u32::from(quantity));
        stock::consume(tx, vendor, terms, remaining).await?;
        stock::count_trade(tx, self.actor, vendor, terms, quantity).await?;

        reply.status = if duration > 0 {
            Status::Crafting
        } else {
            Status::Applied
        };
        reply.completed_quantity = if duration > 0 { 0 } else { quantity };
        reply.update_wallet(wallet);
        reply.offer(terms, &inventory, remaining, true);
        if terms.recipe.is_some() {
            let grant = grants.first().ok_or(StorageError::Incompatible)?;
            if duration > 0 {
                craft::start(tx, self.actor, self.operation, terms, grant, fee, duration).await?;
            } else {
                craft::receipt(tx, self.actor, self.operation, terms.id, grant, fee).await?;
            }
        }
        record_durable_receipt(
            tx,
            self.operation,
            &self.actor_id,
            kind,
            self.fingerprint,
            &reply,
        )
        .await
        .map_err(backend_failure)?;
        enqueue_durable_outbox(
            tx,
            self.operation,
            kind,
            &serde_json::json!({
                "character_id": self.actor,
                "vendor": vendor,
                "offer": terms.id,
                "quantity": quantity,
                "revision": terms.revision,
                "wallet_delta": payout - fee,
                "timed": duration > 0,
            }),
        )
        .await
        .map_err(backend_failure)?;
        Ok(reply)
    }
}

pub(super) async fn is_available(
    tx: &Transaction<'_>,
    actor: i64,
    terms: &Terms<'_>,
) -> Result<bool, StorageError> {
    if let Some(offer) = terms.exchange {
        return tx.query_one(
            "SELECT ($1::bigint IS NULL OR clock_timestamp() >= to_timestamp($1::bigint::double precision))
               AND ($2::bigint IS NULL OR clock_timestamp() < to_timestamp($2::bigint::double precision))
               AND ($3::text IS NULL OR EXISTS(
                    SELECT 1 FROM tbg_origins.world_event_occurrences
                    WHERE world_id=1 AND event_id=$3 AND state='Active'
                      AND starts_at <= clock_timestamp() AND ends_at > clock_timestamp()))",
            &[&offer.starts_at_unix_seconds, &offer.ends_at_unix_seconds, &offer.required_event],
        ).await.map(|row| row.get(0)).map_err(statement_failure);
    }
    if terms.recipe.is_some_and(|recipe| recipe.requires_unlock) {
        return tx
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM tbg_origins.crafting_recipe_unlocks
             WHERE world_id=1 AND character_id=$1 AND recipe_id=$2)",
                &[&actor, &terms.id],
            )
            .await
            .map(|row| row.get(0))
            .map_err(statement_failure);
    }
    Ok(true)
}

fn total(price: i64, quantity: u16) -> Result<i64, StorageError> {
    price
        .checked_mul(i64::from(quantity))
        .ok_or(StorageError::RejectedOperation)
}
