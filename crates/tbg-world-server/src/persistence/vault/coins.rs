//! Preserve C016 wallet revisions and post balanced transfers to a character-specific escrow account.
use super::{StorageError, statement_failure};
use tokio_postgres::Transaction;
pub(super) async fn lock(tx: &Transaction<'_>, who: i64) -> Result<(i64, i64), StorageError> {
    tx.execute("INSERT INTO tbg_origins.wallet_accounts(world_id,character_id,currency_key,available,economy_revision)
                SELECT world_id,character_id,currency_key,balance,economy_revision FROM tbg_origins.character_balances
                WHERE world_id=1 AND character_id=$1 AND currency_key='reward_token' ON CONFLICT DO NOTHING",&[&who]).await.map_err(statement_failure)?;
    let row=tx.query_one("SELECT available,economy_revision FROM tbg_origins.wallet_accounts
                         WHERE world_id=1 AND character_id=$1 AND currency_key='reward_token' FOR UPDATE",&[&who]).await.map_err(statement_failure)?;
    Ok((row.get(0), row.get(1)))
}
pub(super) async fn transfer(
    tx: &Transaction<'_>,
    who: i64,
    wallet: i64,
    stored: i64,
    delta: i64,
) -> Result<bool, StorageError> {
    let Some(next_wallet) = wallet.checked_sub(delta).filter(|v| *v >= 0) else {
        return Ok(false);
    };
    let Some(next_stored) = stored.checked_add(delta).filter(|v| *v >= 0) else {
        return Ok(false);
    };
    let row=tx.query_one("INSERT INTO tbg_origins.wallet_transactions(tx_id,operation_id,kind)
                          VALUES(gen_random_uuid(),gen_random_uuid(),'outpost_vault') RETURNING tx_id::text",&[]).await.map_err(statement_failure)?;
    let key: String = row.get(0);
    tx.execute(
        "INSERT INTO tbg_origins.wallet_entries(tx_id,account_kind,account_ref,delta_amount)
                VALUES($1::text::uuid,'Character',$2,$3),($1::text::uuid,'EscrowPool',$4,$5)",
        &[
            &key,
            &format!("char:{who}"),
            &(-delta),
            &format!("outpost:1:{who}"),
            &delta,
        ],
    )
    .await
    .map_err(statement_failure)?;
    tx.execute("UPDATE tbg_origins.wallet_accounts SET available=$2,economy_revision=economy_revision+1,updated_at=clock_timestamp()
                WHERE world_id=1 AND character_id=$1 AND currency_key='reward_token'",&[&who,&next_wallet]).await.map_err(statement_failure)?;
    tx.execute("UPDATE tbg_origins.outpost_vaults SET stored_coins=$2 WHERE world_id=1 AND character_id=$1",&[&who,&next_stored]).await.map_err(statement_failure)?;
    Ok(true)
}
