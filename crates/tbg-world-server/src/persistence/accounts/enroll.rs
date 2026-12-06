//! Proof-bound enrollment and recovery only provision characters after mailbox confirmation.

use super::{CatalogBinding, Hash, Reply, StorageError, create_character, db, previous, profile};
use tbg_world_core::PlayerIdentity;
use tokio_postgres::Transaction;

pub(super) async fn register(
    tx: &Transaction<'_>,
    email: &str,
    phc: &str,
    proof: Hash,
    appearance: &str,
    identity: Option<&PlayerIdentity>,
) -> Result<Reply, StorageError> {
    tx.execute(
        "DELETE FROM tbg_origins.preview_pending WHERE email IN
        (SELECT email FROM tbg_origins.preview_pending WHERE expires_at < now() LIMIT 64)",
        &[],
    )
    .await
    .map_err(db)?;
    let count = tx.execute("INSERT INTO tbg_origins.preview_pending(email,password_phc,token_digest,expires_at,appearance_id)
        SELECT $1,$2,$3,now()+interval '15 minutes',$4
        WHERE NOT EXISTS(SELECT 1 FROM tbg_origins.preview_accounts WHERE email=$1)
        ON CONFLICT(email) DO UPDATE SET password_phc=EXCLUDED.password_phc,token_digest=EXCLUDED.token_digest,
        appearance_id=EXCLUDED.appearance_id, expires_at=EXCLUDED.expires_at WHERE preview_pending.expires_at < now()+interval '14 minutes'",
        &[&email,&phc,&&proof[..],&appearance]).await.map_err(db)?;
    if count == 1
        && let Some(identity) = identity
        && !profile::reserve_pending(tx, email, identity).await?
    {
        return Ok(Reply::PlayerIdTaken);
    }
    Ok(Reply::Mail(count == 1))
}
pub(super) async fn pending(tx: &Transaction<'_>, proof: Hash) -> Result<Reply, StorageError> {
    let row = tx.query_opt("SELECT password_phc FROM tbg_origins.preview_pending WHERE token_digest=$1 AND expires_at>now()",
       &[&&proof[..]]).await.map_err(db)?;
    Ok(Reply::Password(
        row.map(|r| r.try_get(0)).transpose().map_err(db)?,
    ))
}
pub(super) async fn verify(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    proof: Hash,
    phc: &str,
) -> Result<Reply, StorageError> {
    let Some(row) = tx
        .query_opt(
            "SELECT email,appearance_id FROM tbg_origins.preview_pending WHERE token_digest=$1
        AND expires_at>now() AND password_phc=$2 FOR UPDATE",
            &[&&proof[..], &phc],
        )
        .await
        .map_err(db)?
    else {
        return Ok(Reply::Denied);
    };
    let email: &str = row.try_get(0).map_err(db)?;
    let appearance: &str = row.try_get(1).map_err(db)?;
    let character = create_character(tx, binding).await?;
    let inserted = tx
        .execute(
            "INSERT INTO tbg_origins.preview_accounts(character_id,email,password_phc,appearance_id)
        VALUES($1,$2,$3,$4) ON CONFLICT(email) DO NOTHING",
            &[&character, &email, &phc, &appearance],
        )
        .await
        .map_err(db)?;
    if inserted != 1 {
        return Ok(Reply::Denied);
    }
    profile::activate_pending(tx, email, character).await?;
    tx.execute(
        "DELETE FROM tbg_origins.preview_pending WHERE email = $1",
        &[&email],
    )
    .await
    .map_err(db)?;
    Ok(Reply::Done)
}
/// Confirm a pending registration from its link: the mailbox owner opened it, and the stored
/// password hash from sign-up becomes the account's. A second open finds nothing to confirm.
pub(super) async fn confirm(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    proof: Hash,
) -> Result<Reply, StorageError> {
    let Some(row) = tx
        .query_opt(
            "SELECT password_phc FROM tbg_origins.preview_pending
             WHERE token_digest=$1 AND expires_at>now() FOR UPDATE",
            &[&&proof[..]],
        )
        .await
        .map_err(db)?
    else {
        return Ok(Reply::Denied);
    };
    let phc: String = row.try_get(0).map_err(db)?;
    verify(tx, binding, proof, &phc).await
}
pub(super) async fn forgot(
    tx: &Transaction<'_>,
    email: &str,
    proof: Hash,
) -> Result<Reply, StorageError> {
    let count=tx.execute("UPDATE tbg_origins.preview_accounts SET reset_digest=$1, reset_expires=now()+interval '15 minutes'
        WHERE email=$2 AND (reset_expires IS NULL OR reset_expires < now()+interval '14 minutes')",
        &[&&proof[..],&email]).await.map_err(db)?;
    Ok(Reply::Mail(count == 1))
}
pub(super) async fn reset(
    tx: &Transaction<'_>,
    proof: Hash,
    phc: &str,
) -> Result<Reply, StorageError> {
    let Some(row) = tx
        .query_opt(
            "SELECT character_id,session_digest FROM tbg_origins.preview_accounts
        WHERE reset_digest=$1 AND reset_expires>now() FOR UPDATE",
            &[&&proof[..]],
        )
        .await
        .map_err(db)?
    else {
        return Ok(Reply::Denied);
    };
    let id: i64 = row.try_get(0).map_err(db)?;
    tx.execute("UPDATE tbg_origins.preview_accounts SET password_phc=$1,reset_digest=NULL,reset_expires=NULL,
        session_digest=NULL,session_expires=NULL WHERE character_id=$2", &[&phc,&id]).await.map_err(db)?;
    Ok(Reply::Revoked(previous(&row)?))
}
pub(super) async fn key(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    key: Hash,
    session: Hash,
    appearance: &str,
    identity: Option<&PlayerIdentity>,
) -> Result<Reply, StorageError> {
    let character = create_character(tx, binding).await?;
    let inserted=tx.execute("INSERT INTO tbg_origins.preview_accounts(character_id,key_digest,session_digest,session_expires,appearance_id)
        VALUES($1,$2,$3,now()+interval '8 hours',$4) ON CONFLICT(key_digest) DO NOTHING", &[&character,&&key[..],&&session[..],&appearance]).await.map_err(db)?;
    if inserted != 1 || !super::reserve_key(tx, character, key).await? {
        return Ok(Reply::Denied);
    }
    if let Some(identity) = identity
        && !profile::reserve_character(tx, character, identity).await?
    {
        return Ok(Reply::PlayerIdTaken);
    }
    Ok(Reply::SignedIn {
        character,
        appearance: appearance.to_owned(),
        custom_look: false,
        previous: None,
    })
}
