//! Pinned timed crafting jobs and exactly-once output delivery.

use tbg_world_backend::{
    ids::Uuid128,
    pg_store::{receipts::enqueue_durable_outbox, wallet::PgWalletRow},
};
use tokio_postgres::Transaction;

use super::{
    Reply, Status, StorageError,
    inventory::{Grant, Inventory},
    statement_failure,
    terms::Terms,
    wallet::backend_failure,
};

pub(super) async fn pending(
    tx: &Transaction<'_>,
    actor: i64,
) -> Result<Option<String>, StorageError> {
    let row = tx
        .query_opt(
            "SELECT operation_id::text FROM tbg_origins.crafting_jobs
         WHERE world_id=1 AND character_id=$1 AND delivered_at IS NULL",
            &[&actor],
        )
        .await
        .map_err(statement_failure)?;
    Ok(row.map(|row| row.get(0)))
}

pub(super) async fn start(
    tx: &Transaction<'_>,
    actor: i64,
    operation: Uuid128,
    terms: &Terms<'_>,
    output: &Grant,
    fee: i64,
    seconds: u32,
) -> Result<(), StorageError> {
    let output = serde_json::to_string(output).map_err(|_| StorageError::Incompatible)?;
    let revision = i64::try_from(terms.revision).map_err(|_| StorageError::Incompatible)?;
    tx.execute(
        "INSERT INTO tbg_origins.crafting_jobs
            (operation_id,world_id,character_id,recipe_id,recipe_revision,output_json,fee_paid,available_at)
         VALUES($1::text::uuid,1,$2,$3,$4,$5::text::jsonb,$6,
                transaction_timestamp()+($7::bigint * interval '1 second'))",
        &[&operation.to_hyphenated(), &actor, &terms.id, &revision, &output, &fee, &i64::from(seconds)],
    ).await.map_err(statement_failure)?;
    Ok(())
}

pub(super) async fn claim(
    tx: &Transaction<'_>,
    actor: i64,
    wallet: PgWalletRow,
    job: u128,
) -> Result<Reply, StorageError> {
    let operation = Uuid128::from_u128(job);
    let operation_text = operation.to_hyphenated();
    let reply = Reply::start(wallet);
    let row = tx
        .query_opt(
            "SELECT recipe_id, fee_paid, output_json::text,
               transaction_timestamp() >= available_at, delivered_at IS NOT NULL
         FROM tbg_origins.crafting_jobs WHERE operation_id=$1::text::uuid
           AND world_id=1 AND character_id=$2 FOR UPDATE",
            &[&operation_text, &actor],
        )
        .await
        .map_err(statement_failure)?;
    let Some(row) = row else {
        return Ok(reply.outcome(Status::Unavailable));
    };
    if !row.get::<_, bool>(3) {
        return Ok(reply.outcome(Status::NotReady));
    }
    if !row.get::<_, bool>(4) {
        let grant =
            serde_json::from_str::<Grant>(row.get(2)).map_err(|_| StorageError::Incompatible)?;
        let mut inventory = Inventory::load(tx, actor).await?;
        tx.execute(
            "UPDATE tbg_origins.crafting_jobs
             SET completed_at=COALESCE(completed_at,transaction_timestamp())
             WHERE operation_id=$1::text::uuid",
            &[&operation_text],
        )
        .await
        .map_err(statement_failure)?;
        if !inventory.grant(&grant) {
            return Ok(reply.outcome(Status::InventoryFull));
        }
        inventory.persist(tx, actor, operation, "exp_craft").await?;
        receipt(tx, actor, operation, row.get(0), &grant, row.get(1)).await?;
        tx.execute(
            "UPDATE tbg_origins.crafting_jobs SET delivered_at=transaction_timestamp()
             WHERE operation_id=$1::text::uuid",
            &[&operation_text],
        )
        .await
        .map_err(statement_failure)?;
        enqueue_durable_outbox(
            tx,
            operation,
            "craft_delivered",
            &serde_json::json!({
                "character_id": actor,
                "recipe": row.get::<_, &str>(0),
            }),
        )
        .await
        .map_err(backend_failure)?;
    }
    let mut reply = reply.outcome(Status::Applied);
    reply.completed_quantity = 1;
    Ok(reply)
}

pub(super) async fn receipt(
    tx: &Transaction<'_>,
    actor: i64,
    operation: Uuid128,
    recipe: &str,
    output: &Grant,
    fee: i64,
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.crafting_receipts
             (receipt_id,operation_id,world_id,character_id,recipe_id,output_item_id,output_qty,fee_paid)
         VALUES(gen_random_uuid(),$1::text::uuid,1,$2,$3,$4,$5,$6)",
        &[&operation.to_hyphenated(), &actor, &recipe, &output.item, &output.quantity, &fee],
    ).await.map_err(statement_failure)?;
    Ok(())
}

pub(super) async fn upgrade(
    tx: &Transaction<'_>,
    instance: &str,
    character: i64,
) -> Result<bool, StorageError> {
    let updated = tx
        .execute(
            "UPDATE tbg_origins.item_instances SET upgrade_level=upgrade_level+1,
                                              updated_at=transaction_timestamp()
         WHERE instance_id=$1::text::uuid AND world_id=1 AND owner_character_id=$2
           AND location_kind='Inventory' AND upgrade_level<15",
            &[&instance, &character],
        )
        .await
        .map_err(statement_failure)?;
    Ok(updated == 1)
}
