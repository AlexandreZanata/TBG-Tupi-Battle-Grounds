//! Fence session changes and character selection with row locks and the current credential.

use super::{Hash, Reply, Request, StorageError, appearance_index, db, previous};
use tokio_postgres::{Row, Transaction};

/// The sign-in columns; `custom_look` tells the portal the explorer has a permanent recipe.
const SIGNED_IN: &str = "p.character_id, p.appearance_id, p.session_digest,
    EXISTS (SELECT 1 FROM tbg_origins.character_appearance a
            WHERE a.world_id = 1 AND a.character_id = p.character_id) AS custom_look";

pub(super) async fn apply(tx: &Transaction<'_>, req: Request) -> Result<Reply, StorageError> {
    match req {
        Request::LoginHash(email) => {
            let row = tx
                .query_opt(
                    "SELECT password_phc FROM tbg_origins.preview_accounts WHERE email=$1",
                    &[&email],
                )
                .await
                .map_err(db)?;
            Ok(Reply::Password(
                row.map(|r| r.try_get(0)).transpose().map_err(db)?,
            ))
        }
        Request::Login {
            email,
            phc,
            session,
        } => {
            // Recheck the exact PHC after the off-lock Argon2 verification, fencing password resets.
            let row=tx.query_opt(&format!("SELECT {SIGNED_IN} FROM tbg_origins.preview_accounts p WHERE email=$1 AND password_phc=$2 FOR UPDATE"),
                &[&email,&phc]).await.map_err(db)?;
            signin(tx, row, session).await
        }
        Request::KeyLogin { key, session } => {
            let row=tx.query_opt(&format!("SELECT {SIGNED_IN} FROM tbg_origins.preview_accounts p WHERE key_digest=$1 FOR UPDATE"),
                &[&&key[..]]).await.map_err(db)?;
            signin(tx, row, session).await
        }
        Request::Appearance {
            session,
            character,
            appearance,
        } => {
            if appearance_index(&appearance).is_none() {
                return Ok(Reply::Denied);
            }
            let n = tx
                .execute(
                    // ADR-0035: the human chosen at onboarding is permanent. ADR-0044: so is a
                    // recorded recipe, which replaces the legacy preset for good.
                    "UPDATE tbg_origins.preview_accounts SET appearance_id=$1
                WHERE character_id=$2 AND session_digest=$3 AND session_expires>now()
                  AND NOT EXISTS (SELECT 1 FROM tbg_origins.character_onboarding o
                      WHERE o.character_id=$2 AND o.state='completed' AND o.config_version>0)
                  AND NOT EXISTS (SELECT 1 FROM tbg_origins.character_appearance a
                      WHERE a.world_id=1 AND a.character_id=$2)",
                    &[&appearance, &character, &&session[..]],
                )
                .await
                .map_err(db)?;
            Ok(if n == 1 { Reply::Done } else { Reply::Denied })
        }
        Request::KeyRotate { session, key } => {
            let outcome=tx.query_opt("UPDATE tbg_origins.preview_accounts SET key_digest=$1,session_digest=NULL,session_expires=NULL
                WHERE session_digest=$2 AND session_expires>now() AND key_digest IS NOT NULL AND key_digest<>$1 RETURNING character_id",
                &[&&key[..],&&session[..]]).await;
            match outcome {
                Err(e) if e.code() == Some(&tokio_postgres::error::SqlState::UNIQUE_VIOLATION) => {
                    Ok(Reply::Denied)
                }
                Ok(Some(row))
                    if super::reserve_key(tx, row.try_get(0).map_err(db)?, key).await? =>
                {
                    Ok(Reply::Revoked(Some(session)))
                }
                Ok(_) => Ok(Reply::Denied),
                Err(e) => Err(db(e)),
            }
        }
        Request::KeyRevoke(session) => {
            let n=tx.execute("UPDATE tbg_origins.preview_accounts SET key_digest=NULL,key_revoked=true,session_digest=NULL,session_expires=NULL
                WHERE key_digest IS NOT NULL AND session_digest=$1 AND session_expires>now()", &[&&session[..]]).await.map_err(db)?;
            Ok(revoked(n, session))
        }
        Request::Logout(session) => {
            let n=tx.execute("UPDATE tbg_origins.preview_accounts SET session_digest=NULL,session_expires=NULL
                WHERE session_digest=$1 AND session_expires>now()", &[&&session[..]]).await.map_err(db)?;
            Ok(revoked(n, session))
        }
        _ => Err(StorageError::Incompatible),
    }
}
fn revoked(n: u64, hash: Hash) -> Reply {
    if n == 1 {
        Reply::Revoked(Some(hash))
    } else {
        Reply::Denied
    }
}
async fn signin(
    tx: &Transaction<'_>,
    row: Option<Row>,
    session: Hash,
) -> Result<Reply, StorageError> {
    let Some(row) = row else {
        return Ok(Reply::Denied);
    };
    let character: i64 = row.try_get(0).map_err(db)?;
    let appearance = row.try_get(1).map_err(db)?;
    let custom_look = row.try_get("custom_look").map_err(db)?;
    tx.execute("UPDATE tbg_origins.preview_accounts SET session_digest=$1,session_expires=now()+interval '8 hours'
        WHERE character_id=$2",&[&&session[..],&character]).await.map_err(db)?;
    Ok(Reply::SignedIn {
        character,
        appearance,
        custom_look,
        previous: previous(&row)?,
    })
}
