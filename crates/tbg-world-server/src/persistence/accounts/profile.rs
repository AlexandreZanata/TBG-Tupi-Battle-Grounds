//! Reserve public player IDs in the same namespace before and after account activation.

use tbg_world_core::PlayerIdentity;
use tokio_postgres::{Transaction, error::SqlState};

use super::{Hash, Reply, StorageError, db, onboarding::signed_in};

async fn clear_expired(tx: &Transaction<'_>, player_id: &str) -> Result<(), StorageError> {
    tx.execute(
        "DELETE FROM tbg_origins.preview_pending WHERE expires_at <= now() AND email = (
             SELECT pending_email FROM tbg_origins.player_identities WHERE player_id = $1
         )",
        &[&player_id],
    )
    .await
    .map_err(db)?;
    Ok(())
}

pub(super) async fn reserve_pending(
    tx: &Transaction<'_>,
    email: &str,
    identity: &PlayerIdentity,
) -> Result<bool, StorageError> {
    clear_expired(tx, &identity.player_id).await?;
    // A fresh proof can replace its own reservation. The account transaction rolls this
    // deletion back if the new ID belongs to somebody else.
    tx.execute(
        "DELETE FROM tbg_origins.player_identities WHERE pending_email = $1",
        &[&email],
    )
    .await
    .map_err(db)?;
    tx.execute(
        "INSERT INTO tbg_origins.player_identities (player_id, display_name, pending_email)
         VALUES ($1, $2, $3) ON CONFLICT (player_id) DO NOTHING",
        &[&identity.player_id, &identity.display_name, &email],
    )
    .await
    .map(|count| count == 1)
    .map_err(db)
}

pub(super) async fn activate_pending(
    tx: &Transaction<'_>,
    email: &str,
    character: i64,
) -> Result<(), StorageError> {
    tx.execute(
        "UPDATE tbg_origins.player_identities SET character_id = $2, pending_email = NULL
         WHERE pending_email = $1",
        &[&email, &character],
    )
    .await
    .map_err(db)?;
    Ok(())
}

pub(super) async fn reserve_character(
    tx: &Transaction<'_>,
    character: i64,
    identity: &PlayerIdentity,
) -> Result<bool, StorageError> {
    clear_expired(tx, &identity.player_id).await?;
    tx.execute(
        "INSERT INTO tbg_origins.player_identities (player_id, display_name, character_id)
         VALUES ($1, $2, $3) ON CONFLICT (player_id) DO NOTHING",
        &[&identity.player_id, &identity.display_name, &character],
    )
    .await
    .map(|count| count == 1)
    .map_err(db)
}

pub(super) async fn read(
    tx: &Transaction<'_>,
    session: Hash,
    character: Option<i64>,
) -> Result<Reply, StorageError> {
    let Some(character) = signed_in(tx, session, character).await? else {
        return Ok(Reply::Denied);
    };
    let Some(row) = tx
        .query_opt(
            "SELECT display_name, player_id, revision FROM tbg_origins.player_identities
             WHERE character_id = $1",
            &[&character],
        )
        .await
        .map_err(db)?
    else {
        return Ok(Reply::Identity {
            identity: None,
            character,
            revision: 0,
        });
    };
    Ok(Reply::Identity {
        identity: Some(PlayerIdentity {
            display_name: row.try_get(0).map_err(db)?,
            player_id: row.try_get(1).map_err(db)?,
        }),
        character,
        revision: u64::try_from(row.try_get::<_, i64>(2).map_err(db)?)
            .map_err(|_| StorageError::Incompatible)?,
    })
}

pub(super) async fn set(
    tx: &Transaction<'_>,
    session: Hash,
    character: Option<i64>,
    identity: PlayerIdentity,
) -> Result<Reply, StorageError> {
    let Some(character) = signed_in(tx, session, character).await? else {
        return Ok(Reply::Denied);
    };
    clear_expired(tx, &identity.player_id).await?;
    let result = tx
        .query_one(
            "INSERT INTO tbg_origins.player_identities AS stored (player_id, display_name, character_id)
             VALUES ($1, $2, $3) ON CONFLICT (character_id) DO UPDATE
             SET player_id = EXCLUDED.player_id, display_name = EXCLUDED.display_name,
                 revision = stored.revision + 1
             RETURNING revision",
            &[&identity.player_id, &identity.display_name, &character],
        )
        .await;
    match result {
        Ok(row) => Ok(Reply::Identity {
            identity: Some(identity),
            character,
            revision: u64::try_from(row.try_get::<_, i64>(0).map_err(db)?)
                .map_err(|_| StorageError::Incompatible)?,
        }),
        Err(error)
            if error.as_db_error().is_some_and(|details| {
                details.code() == &SqlState::UNIQUE_VIOLATION
                    && details.constraint() == Some("player_identities_pkey")
            }) =>
        {
            Ok(Reply::PlayerIdTaken)
        }
        Err(error) => Err(db(error)),
    }
}
