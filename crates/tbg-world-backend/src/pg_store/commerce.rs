//! Durable PostgreSQL commerce transactions: marketplace escrow, direct trade settlement, and mail (`BE008`, `BE009`, `BE010`, `BE25` F3).

use tokio_postgres::Transaction;

use crate::error::{BackendError, BackendResult};
use crate::ids::{
    CharacterId, ItemInstanceId, ListingId, MailId, OperationId, TimestampMs, TradeId, Uuid128,
    WorldId,
};
use crate::transactions::fingerprint_payload;

use super::receipts::{
    DurableReceiptCheck, check_durable_receipt, enqueue_durable_outbox, record_durable_receipt,
};
use super::wallet::{
    PgWalletEntry, lock_wallets_canonical, post_balanced_entries, update_wallet_balances,
};
use super::{i64_id, map_pg_err, u64_id};

/// Mints a unique item instance directly into a character's first free inventory slot in SQL.
pub async fn mint_instance_to_inventory_tx(
    tx: &Transaction<'_>,
    world_id: WorldId,
    character_id: CharacterId,
    item_id: &str,
    max_durability: i32,
    bound: bool,
    operation_id: OperationId,
    reason: &str,
) -> BackendResult<(ItemInstanceId, i16)> {
    let world = i64_id(world_id, "world_id")?;
    let cid = i64_id(character_id, "character_id")?;
    let slot = find_free_inventory_slot(tx, world, cid).await?;
    let instance_id = Uuid128::random_v4()?;
    let inst_str = instance_id.to_hyphenated();
    let loc_ref = format!("char:{character_id}:slot:{slot}");
    tx.execute(
        "INSERT INTO tbg_origins.item_instances
             (instance_id, world_id, item_id, owner_character_id, location_kind,
              location_ref, durability, max_durability, upgrade_level, bound)
         VALUES ($1::text::uuid, $2, $3, $4, 'Inventory', $5, $6, $6, 0, $7)",
        &[
            &inst_str,
            &world,
            &item_id,
            &cid,
            &loc_ref,
            &max_durability,
            &bound,
        ],
    )
    .await
    .map_err(|e| map_pg_err("mint item_instances", e))?;

    tx.execute(
        "INSERT INTO tbg_origins.inventory_slots
             (world_id, character_id, slot_index, item_id, quantity, reserved_qty, instance_id)
         VALUES ($1, $2, $3, $4, 1, 0, $5::text::uuid)",
        &[&world, &cid, &slot, &item_id, &inst_str],
    )
    .await
    .map_err(|e| map_pg_err("insert inventory_slots", e))?;

    let op_str = operation_id.to_hyphenated();
    tx.execute(
        "INSERT INTO tbg_origins.item_transactions
             (operation_id, world_id, character_id, item_id, instance_id, delta_qty, reason)
         VALUES ($1::text::uuid, $2, $3, $4, $5::text::uuid, 1, $6)",
        &[&op_str, &world, &cid, &item_id, &inst_str, &reason],
    )
    .await
    .map_err(|e| map_pg_err("insert item_transactions", e))?;
    Ok((instance_id, slot))
}

/// Lists a unique item instance on the global marketplace, moving it into `MarketEscrow` atomically.
#[allow(clippy::too_many_arguments)]
pub async fn market_list_instance_tx(
    tx: &Transaction<'_>,
    world_id: WorldId,
    seller_id: CharacterId,
    instance_id: ItemInstanceId,
    total_price: i64,
    ttl_ms: u64,
    operation_id: OperationId,
    now_ms: TimestampMs,
) -> BackendResult<ListingId> {
    if total_price <= 0 || ttl_ms == 0 {
        return Err(BackendError::InvalidInput(
            "invalid market listing price/ttl".into(),
        ));
    }
    let actor = format!("char:{seller_id}");
    let fp = fingerprint_payload(
        "market_list_instance",
        &(world_id, seller_id, instance_id, total_price, ttl_ms),
    )?;
    if let DurableReceiptCheck::Replay(json) =
        check_durable_receipt(tx, &actor, operation_id, fp, now_ms).await?
    {
        return serde_json::from_str(&json)
            .map_err(|e| BackendError::InvalidState(format!("decode listing replay: {e}")));
    }

    let world = i64_id(world_id, "world_id")?;
    let seller = i64_id(seller_id, "seller_id")?;
    let inst_str = instance_id.to_hyphenated();
    let row = tx
        .query_opt(
            "SELECT i.item_id, i.bound, d.category, s.slot_index, s.reserved_qty
             FROM tbg_origins.item_instances i
             JOIN tbg_origins.item_definitions d ON d.item_id = i.item_id
             JOIN tbg_origins.inventory_slots s
               ON s.world_id = i.world_id AND s.character_id = $2 AND s.instance_id = i.instance_id
             WHERE i.instance_id = $1::text::uuid AND i.world_id = $3
             FOR UPDATE OF i, s",
            &[&inst_str, &seller, &world],
        )
        .await
        .map_err(|e| map_pg_err("lock seller instance for market", e))?
        .ok_or_else(|| BackendError::ItemUnavailable("instance not in seller inventory".into()))?;

    let item_id: String = row.get(0);
    let bound: bool = row.get(1);
    let category: String = row.get(2);
    let slot_index: i16 = row.get(3);
    let reserved_qty: i32 = row.get(4);
    if bound {
        return Err(BackendError::ItemUnavailable(
            "bound item cannot be listed".into(),
        ));
    }
    if reserved_qty > 0 {
        return Err(BackendError::ItemUnavailable("instance is reserved".into()));
    }

    let listing_id = Uuid128::random_v4()?;
    let list_str = listing_id.to_hyphenated();
    let ttl_i64 = i64_id(ttl_ms, "ttl_ms")?;

    tx.execute(
        "DELETE FROM tbg_origins.inventory_slots
         WHERE world_id = $1 AND character_id = $2 AND slot_index = $3",
        &[&world, &seller, &slot_index],
    )
    .await
    .map_err(|e| map_pg_err("remove listed slot", e))?;

    tx.execute(
        "UPDATE tbg_origins.item_instances
         SET location_kind = 'MarketEscrow', location_ref = $2, updated_at = clock_timestamp()
         WHERE instance_id = $1::text::uuid",
        &[&inst_str, &format!("listing:{list_str}")],
    )
    .await
    .map_err(|e| map_pg_err("move instance to market escrow", e))?;

    tx.execute(
        "INSERT INTO tbg_origins.market_listings
             (listing_id, world_id, seller_id, item_id, category, quantity, instance_id,
              total_price, status, expires_at)
         VALUES ($1::text::uuid, $2, $3, $4, $5, 1, $6::text::uuid, $7, 'Active',
                 clock_timestamp() + ($8::bigint * interval '1 millisecond'))",
        &[
            &list_str,
            &world,
            &seller,
            &item_id,
            &category,
            &inst_str,
            &total_price,
            &ttl_i64,
        ],
    )
    .await
    .map_err(|e| map_pg_err("insert market_listings", e))?;

    tx.execute(
        "INSERT INTO tbg_origins.market_escrow (listing_id, item_id, quantity, instance_id, state)
         VALUES ($1::text::uuid, $2, 1, $3::text::uuid, 'Held')",
        &[&list_str, &item_id, &inst_str],
    )
    .await
    .map_err(|e| map_pg_err("insert market_escrow", e))?;

    record_durable_receipt(
        tx,
        operation_id,
        &actor,
        "market_list_instance",
        fp,
        &listing_id,
    )
    .await?;
    enqueue_durable_outbox(
        tx,
        operation_id,
        "market_listed",
        &serde_json::json!({ "listing_id": list_str, "seller_id": seller_id }),
    )
    .await?;
    Ok(listing_id)
}

/// Atomically buys an `Active` marketplace listing in canonical lock order (`BE009`, `BE013-I01`):
/// locks `market_listings FOR UPDATE`, then `wallet_accounts` sorted ASC `[min, max]`,
/// transfers tokens (minus fee to `SystemFeeSink`), delivers item (or spills to `pending_rewards`),
/// records `market_transactions`, `operation_receipts`, and `outbox_events`.
pub async fn market_buy_listing_tx(
    tx: &Transaction<'_>,
    world_id: WorldId,
    buyer_id: CharacterId,
    listing_id: ListingId,
    fee_bps: u16,
    operation_id: OperationId,
    now_ms: TimestampMs,
) -> BackendResult<i64> {
    let actor = format!("char:{buyer_id}");
    let fp = fingerprint_payload("market_buy", &(world_id, buyer_id, listing_id))?;
    if let DurableReceiptCheck::Replay(json) =
        check_durable_receipt(tx, &actor, operation_id, fp, now_ms).await?
    {
        return serde_json::from_str(&json)
            .map_err(|e| BackendError::InvalidState(format!("decode market_buy replay: {e}")));
    }

    let world = i64_id(world_id, "world_id")?;
    let list_str = listing_id.to_hyphenated();
    let row = tx
        .query_opt(
            "SELECT seller_id, item_id, quantity, instance_id::text, total_price, status,
                    (expires_at <= clock_timestamp()) AS expired
             FROM tbg_origins.market_listings
             WHERE world_id = $1 AND listing_id = $2::text::uuid
             FOR UPDATE",
            &[&world, &list_str],
        )
        .await
        .map_err(|e| map_pg_err("lock market_listings", e))?
        .ok_or_else(|| BackendError::NotFound("market listing not found".into()))?;

    let seller_id = u64_id(row.get(0), "seller_id")?;
    let item_id: String = row.get(1);
    let quantity: i32 = row.get(2);
    let instance_text: Option<String> = row.get(3);
    let gross_price: i64 = row.get(4);
    let status: String = row.get(5);
    let expired: bool = row.get(6);

    if seller_id == buyer_id {
        return Err(BackendError::SelfActionForbidden(
            "cannot buy own marketplace listing".into(),
        ));
    }
    if status != "Active" {
        return Err(BackendError::InvalidState(format!(
            "listing is not Active (status={status})"
        )));
    }
    if expired {
        return Err(BackendError::Expired("market listing expired".into()));
    }

    // Canonical lock order: wallet_accounts sorted ascending by character_id.
    let wallets = lock_wallets_canonical(tx, world_id, &[buyer_id, seller_id]).await?;
    let wb = wallets[&buyer_id];
    let ws = wallets[&seller_id];
    if wb.available < gross_price {
        return Err(BackendError::InsufficientFunds {
            required: gross_price,
            available: wb.available,
        });
    }

    let fee = if fee_bps == 0 {
        0
    } else {
        (gross_price.saturating_mul(i64::from(fee_bps)) + 9_999) / 10_000
    };
    let net_seller = gross_price - fee;

    let mut entries = vec![
        PgWalletEntry {
            account_kind: "Character",
            account_ref: format!("char:{buyer_id}"),
            delta_amount: -gross_price,
        },
        PgWalletEntry {
            account_kind: "Character",
            account_ref: format!("char:{seller_id}"),
            delta_amount: net_seller,
        },
    ];
    if fee > 0 {
        entries.push(PgWalletEntry {
            account_kind: "SystemFeeSink",
            account_ref: "market_fee".to_string(),
            delta_amount: fee,
        });
    }
    post_balanced_entries(tx, operation_id, "market_buy", &entries).await?;
    update_wallet_balances(
        tx,
        world_id,
        buyer_id,
        wb.available - gross_price,
        wb.reserved,
    )
    .await?;
    update_wallet_balances(
        tx,
        world_id,
        seller_id,
        ws.available + net_seller,
        ws.reserved,
    )
    .await?;

    let buyer_i64 = i64_id(buyer_id, "buyer_id")?;
    let seller_i64 = i64_id(seller_id, "seller_id")?;
    if let Some(inst_str) = instance_text {
        deliver_instance_to_character_or_pending(
            tx,
            world,
            buyer_i64,
            &item_id,
            &inst_str,
            operation_id,
        )
        .await?;
    } else {
        let reward_id = Uuid128::random_v4()?.to_hyphenated();
        let op_str = operation_id.to_hyphenated();
        tx.execute(
            "INSERT INTO tbg_origins.pending_rewards
                 (reward_id, world_id, character_id, source_operation_id, item_id, quantity)
             VALUES ($1::text::uuid, $2, $3, $4::text::uuid, $5, $6)",
            &[&reward_id, &world, &buyer_i64, &op_str, &item_id, &quantity],
        )
        .await
        .map_err(|e| map_pg_err("deliver market stack to pending_rewards", e))?;
    }

    tx.execute(
        "UPDATE tbg_origins.market_listings SET status = 'Sold', updated_at = clock_timestamp()
         WHERE listing_id = $1::text::uuid",
        &[&list_str],
    )
    .await
    .map_err(|e| map_pg_err("mark listing Sold", e))?;
    tx.execute(
        "UPDATE tbg_origins.market_escrow SET state = 'Transferred'
         WHERE listing_id = $1::text::uuid",
        &[&list_str],
    )
    .await
    .map_err(|e| map_pg_err("mark market_escrow Transferred", e))?;

    let mtx_str = Uuid128::random_v4()?.to_hyphenated();
    let op_str = operation_id.to_hyphenated();
    tx.execute(
        "INSERT INTO tbg_origins.market_transactions
             (market_tx_id, world_id, listing_id, buyer_id, seller_id,
              gross_price, fee_amount, net_seller_amount, operation_id)
         VALUES ($1::text::uuid, $2, $3::text::uuid, $4, $5, $6, $7, $8, $9::text::uuid)",
        &[
            &mtx_str,
            &world,
            &list_str,
            &buyer_i64,
            &seller_i64,
            &gross_price,
            &fee,
            &net_seller,
            &op_str,
        ],
    )
    .await
    .map_err(|e| map_pg_err("insert market_transactions", e))?;

    record_durable_receipt(tx, operation_id, &actor, "market_buy", fp, &gross_price).await?;
    enqueue_durable_outbox(
        tx,
        operation_id,
        "market_sold",
        &serde_json::json!({
            "listing_id": list_str,
            "buyer_id": buyer_id,
            "seller_id": seller_id,
            "gross_price": gross_price
        }),
    )
    .await?;
    Ok(gross_price)
}

/// Inserts an escrowed mail message (tokens moved to `EscrowPool`, optional instance moved to `MailEscrow`).
#[allow(clippy::too_many_arguments)]
pub async fn send_mail_tx(
    tx: &Transaction<'_>,
    world_id: WorldId,
    sender_id: CharacterId,
    recipient_id: CharacterId,
    subject: &str,
    body: &str,
    attached_tokens: i64,
    ttl_ms: u64,
    operation_id: OperationId,
    now_ms: TimestampMs,
) -> BackendResult<MailId> {
    if sender_id == recipient_id || attached_tokens < 0 || ttl_ms == 0 {
        return Err(BackendError::InvalidInput("invalid mail parameters".into()));
    }
    let actor = format!("char:{sender_id}");
    let fp = fingerprint_payload(
        "send_mail",
        &(
            world_id,
            sender_id,
            recipient_id,
            subject,
            attached_tokens,
            ttl_ms,
        ),
    )?;
    if let DurableReceiptCheck::Replay(json) =
        check_durable_receipt(tx, &actor, operation_id, fp, now_ms).await?
    {
        return serde_json::from_str(&json)
            .map_err(|e| BackendError::InvalidState(format!("decode mail replay: {e}")));
    }

    if attached_tokens > 0 {
        let wallets = lock_wallets_canonical(tx, world_id, &[sender_id]).await?;
        let ws = wallets[&sender_id];
        if ws.available < attached_tokens {
            return Err(BackendError::InsufficientFunds {
                required: attached_tokens,
                available: ws.available,
            });
        }
        post_balanced_entries(
            tx,
            operation_id,
            "mail_escrow_deposit",
            &[
                PgWalletEntry {
                    account_kind: "Character",
                    account_ref: format!("char:{sender_id}"),
                    delta_amount: -attached_tokens,
                },
                PgWalletEntry {
                    account_kind: "EscrowPool",
                    account_ref: "mail_escrow".to_string(),
                    delta_amount: attached_tokens,
                },
            ],
        )
        .await?;
        update_wallet_balances(
            tx,
            world_id,
            sender_id,
            ws.available - attached_tokens,
            ws.reserved,
        )
        .await?;
    }

    let mail_id = Uuid128::random_v4()?;
    let mail_str = mail_id.to_hyphenated();
    let world = i64_id(world_id, "world_id")?;
    let sender = i64_id(sender_id, "sender_id")?;
    let recipient = i64_id(recipient_id, "recipient_id")?;
    let ttl_i64 = i64_id(ttl_ms, "ttl_ms")?;
    tx.execute(
        "INSERT INTO tbg_origins.mail_messages
             (mail_id, world_id, sender_id, recipient_id, subject, body,
              attached_tokens, expires_at)
         VALUES ($1::text::uuid, $2, $3, $4, $5, $6, $7,
                 clock_timestamp() + ($8::bigint * interval '1 millisecond'))",
        &[
            &mail_str,
            &world,
            &sender,
            &recipient,
            &subject,
            &body,
            &attached_tokens,
            &ttl_i64,
        ],
    )
    .await
    .map_err(|e| map_pg_err("insert mail_messages", e))?;

    record_durable_receipt(tx, operation_id, &actor, "send_mail", fp, &mail_id).await?;
    Ok(mail_id)
}

/// Executes a durable two-sided trade commit inside PostgreSQL in canonical lock order (`BE008`, `BE013-I01`).
#[allow(clippy::too_many_arguments)]
pub async fn commit_trade_session_tx(
    tx: &Transaction<'_>,
    world_id: WorldId,
    trade_id: TradeId,
    region_content_id: &str,
    char_a: CharacterId,
    char_b: CharacterId,
    tokens_a_to_b: i64,
    tokens_b_to_a: i64,
    operation_id: OperationId,
    now_ms: TimestampMs,
) -> BackendResult<()> {
    if char_a == char_b || tokens_a_to_b < 0 || tokens_b_to_a < 0 {
        return Err(BackendError::InvalidInput(
            "invalid trade commit inputs".into(),
        ));
    }
    let actor = format!("char:{char_a}");
    let fp = fingerprint_payload(
        "trade_commit",
        &(
            world_id,
            trade_id,
            char_a,
            char_b,
            tokens_a_to_b,
            tokens_b_to_a,
        ),
    )?;
    if let DurableReceiptCheck::Replay(_) =
        check_durable_receipt(tx, &actor, operation_id, fp, now_ms).await?
    {
        return Ok(());
    }

    let world = i64_id(world_id, "world_id")?;
    let trade_str = trade_id.to_hyphenated();
    let row = tx
        .query_opt(
            "SELECT state FROM tbg_origins.trade_sessions
             WHERE world_id = $1 AND trade_id = $2::text::uuid
             FOR UPDATE",
            &[&world, &trade_str],
        )
        .await
        .map_err(|e| map_pg_err("lock trade_sessions", e))?;
    match row {
        Some(r) => {
            let state: String = r.get(0);
            if state == "Completed" {
                return Err(BackendError::InvalidState("trade already completed".into()));
            }
            if state != "BothLocked" && state != "Active" {
                return Err(BackendError::InvalidState(format!(
                    "trade cannot commit from state {state}"
                )));
            }
        }
        None => {
            let ca = i64_id(char_a, "char_a")?;
            let cb = i64_id(char_b, "char_b")?;
            tx.execute(
                "INSERT INTO tbg_origins.trade_sessions
                     (trade_id, world_id, region_content_id, char_a, char_b,
                      state, offer_revision, expires_at)
                 VALUES ($1::text::uuid, $2, $3, $4, $5, 'BothLocked', 1,
                         clock_timestamp() + interval '5 minutes')",
                &[&trade_str, &world, &region_content_id, &ca, &cb],
            )
            .await
            .map_err(|e| map_pg_err("insert trade_sessions", e))?;
        }
    }

    let wallets = lock_wallets_canonical(tx, world_id, &[char_a, char_b]).await?;
    let mut avail_a = wallets[&char_a].available;
    let mut avail_b = wallets[&char_b].available;
    if avail_a < tokens_a_to_b {
        return Err(BackendError::InsufficientFunds {
            required: tokens_a_to_b,
            available: avail_a,
        });
    }
    if avail_b < tokens_b_to_a {
        return Err(BackendError::InsufficientFunds {
            required: tokens_b_to_a,
            available: avail_b,
        });
    }
    if tokens_a_to_b > 0 {
        post_balanced_entries(
            tx,
            operation_id,
            "trade_commit_a_to_b",
            &[
                PgWalletEntry {
                    account_kind: "Character",
                    account_ref: format!("char:{char_a}"),
                    delta_amount: -tokens_a_to_b,
                },
                PgWalletEntry {
                    account_kind: "Character",
                    account_ref: format!("char:{char_b}"),
                    delta_amount: tokens_a_to_b,
                },
            ],
        )
        .await?;
        avail_a -= tokens_a_to_b;
        avail_b += tokens_a_to_b;
    }
    if tokens_b_to_a > 0 {
        post_balanced_entries(
            tx,
            operation_id,
            "trade_commit_b_to_a",
            &[
                PgWalletEntry {
                    account_kind: "Character",
                    account_ref: format!("char:{char_b}"),
                    delta_amount: -tokens_b_to_a,
                },
                PgWalletEntry {
                    account_kind: "Character",
                    account_ref: format!("char:{char_a}"),
                    delta_amount: tokens_b_to_a,
                },
            ],
        )
        .await?;
        avail_b -= tokens_b_to_a;
        avail_a += tokens_b_to_a;
    }
    update_wallet_balances(tx, world_id, char_a, avail_a, wallets[&char_a].reserved).await?;
    update_wallet_balances(tx, world_id, char_b, avail_b, wallets[&char_b].reserved).await?;

    tx.execute(
        "UPDATE tbg_origins.trade_sessions
         SET state = 'Completed', updated_at = clock_timestamp()
         WHERE world_id = $1 AND trade_id = $2::text::uuid",
        &[&world, &trade_str],
    )
    .await
    .map_err(|e| map_pg_err("mark trade Completed", e))?;

    record_durable_receipt(tx, operation_id, &actor, "trade_commit", fp, &true).await?;
    Ok(())
}

pub(crate) async fn find_free_inventory_slot(
    tx: &Transaction<'_>,
    world: i64,
    character_id: i64,
) -> BackendResult<i16> {
    let cap: i16 = tx
        .query_opt(
            "SELECT inventory_capacity FROM tbg_origins.character_progression
             WHERE world_id = $1 AND character_id = $2",
            &[&world, &character_id],
        )
        .await
        .map_err(|e| map_pg_err("read inventory_capacity", e))?
        .map_or(30, |r| r.get(0));
    let used_rows = tx
        .query(
            "SELECT slot_index FROM tbg_origins.inventory_slots
             WHERE world_id = $1 AND character_id = $2
             ORDER BY slot_index ASC
             FOR UPDATE",
            &[&world, &character_id],
        )
        .await
        .map_err(|e| map_pg_err("lock inventory_slots", e))?;
    let used: std::collections::BTreeSet<i16> = used_rows.into_iter().map(|r| r.get(0)).collect();
    (0..cap)
        .find(|idx| !used.contains(idx))
        .ok_or(BackendError::InventoryFull)
}

pub(crate) async fn deliver_instance_to_character_or_pending(
    tx: &Transaction<'_>,
    world: i64,
    character_id: i64,
    item_id: &str,
    inst_str: &str,
    source_op: OperationId,
) -> BackendResult<()> {
    match find_free_inventory_slot(tx, world, character_id).await {
        Ok(slot) => {
            let loc_ref = format!("char:{character_id}:slot:{slot}");
            tx.execute(
                "UPDATE tbg_origins.item_instances
                 SET owner_character_id = $2, location_kind = 'Inventory',
                     location_ref = $3, updated_at = clock_timestamp()
                 WHERE instance_id = $1::text::uuid",
                &[&inst_str, &character_id, &loc_ref],
            )
            .await
            .map_err(|e| map_pg_err("move instance to buyer inventory", e))?;
            tx.execute(
                "INSERT INTO tbg_origins.inventory_slots
                     (world_id, character_id, slot_index, item_id, quantity, reserved_qty, instance_id)
                 VALUES ($1, $2, $3, $4, 1, 0, $5::text::uuid)",
                &[&world, &character_id, &slot, &item_id, &inst_str],
            )
            .await
            .map_err(|e| map_pg_err("insert buyer inventory slot", e))?;
            Ok(())
        }
        Err(BackendError::InventoryFull) => {
            let reward_id = Uuid128::random_v4()?.to_hyphenated();
            let op_str = source_op.to_hyphenated();
            tx.execute(
                "UPDATE tbg_origins.item_instances
                 SET owner_character_id = $2, location_kind = 'PendingReward',
                     location_ref = $3, updated_at = clock_timestamp()
                 WHERE instance_id = $1::text::uuid",
                &[&inst_str, &character_id, &format!("pending:{reward_id}")],
            )
            .await
            .map_err(|e| map_pg_err("move instance to pending_rewards", e))?;
            tx.execute(
                "INSERT INTO tbg_origins.pending_rewards
                     (reward_id, world_id, character_id, source_operation_id,
                      item_id, quantity, instance_id)
                 VALUES ($1::text::uuid, $2, $3, $4::text::uuid, $5, 1, $6::text::uuid)",
                &[
                    &reward_id,
                    &world,
                    &character_id,
                    &op_str,
                    &item_id,
                    &inst_str,
                ],
            )
            .await
            .map_err(|e| map_pg_err("insert pending_rewards", e))?;
            Ok(())
        }
        Err(other) => Err(other),
    }
}
