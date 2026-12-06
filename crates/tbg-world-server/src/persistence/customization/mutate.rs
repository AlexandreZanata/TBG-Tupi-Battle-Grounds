//! Fence one durable cosmetic customization mutation under the character's progression lock.

use tokio_postgres::Transaction;

use super::{
    Change, Status, StorageError, projection, receipt::Receipt, statement_failure, valid_key,
};
use crate::persistence::ground;

pub(super) async fn apply(
    tx: &Transaction<'_>,
    actor: i64,
    mount_instance_id: i64,
    operation: u128,
    expected: u64,
    change: &Change,
    denial: Option<Status>,
) -> Result<Status, StorageError> {
    let Some(receipt) = Receipt::new(actor, mount_instance_id, operation, expected, change) else {
        return Ok(Status::Invalid);
    };
    if expected == 0 || !valid_change(change) {
        return Ok(Status::Invalid);
    }
    // Ground Loot, ECO05 gear, farmers and workshops serialize on the same progression lock.
    let _capacity = ground::goods::lock(tx, actor).await?;
    if let Some(status) = receipt.check(tx).await? {
        return Ok(status);
    }
    // A retry can arrive after the actor leaves the stable or evolves. Fresh mutations must
    // still satisfy live admission checks while committed receipts remain replayable.
    if let Some(status) = denial {
        return Ok(status);
    }
    if !lock_owned_mount(tx, actor, mount_instance_id).await? {
        return Ok(Status::Unavailable);
    }
    let mount_state = projection::one(tx, actor, mount_instance_id).await?;
    let revision = mount_state.as_ref().map_or(1, |state| state.revision);
    if expected != revision {
        return Ok(Status::Stale);
    }
    let status = match change {
        Change::Unlock { skin, item } => {
            unlock(tx, actor, skin, item, &receipt.operation.to_hyphenated()).await?
        }
        Change::Skin { .. } | Change::SaddleSkin { .. } | Change::Restore => {
            cosmetics(tx, actor, mount_instance_id, change, mount_state.as_ref()).await?
        }
    };
    if status == Status::Applied && !matches!(change, Change::Unlock { .. }) {
        bump(tx, mount_instance_id, revision).await?;
    }
    if matches!(status, Status::Applied | Status::AlreadyUnlocked) {
        receipt.write(tx, status).await?;
    }
    Ok(status)
}

fn valid_change(change: &Change) -> bool {
    match change {
        Change::Skin { skin } | Change::SaddleSkin { skin } => {
            skin.as_deref().is_none_or(valid_key)
        }
        Change::Unlock { skin, item } => valid_key(skin) && valid_key(item),
        Change::Restore => true,
    }
}

async fn lock_owned_mount(
    tx: &Transaction<'_>,
    actor: i64,
    mount_instance_id: i64,
) -> Result<bool, StorageError> {
    Ok(tx
        .query_opt(
            "SELECT 1 FROM tbg_origins.mount_instances
             WHERE world_id = 1 AND instance_id = $1 AND owner_character_id = $2
               AND ownership IN ('owned', 'stabled')
             FOR UPDATE",
            &[&mount_instance_id, &actor],
        )
        .await
        .map_err(statement_failure)?
        .is_some())
}

async fn ensure_style_row(
    tx: &Transaction<'_>,
    mount_instance_id: i64,
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.mount_instance_styles (world_id, mount_instance_id)
         VALUES (1, $1) ON CONFLICT DO NOTHING",
        &[&mount_instance_id],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

async fn bump(
    tx: &Transaction<'_>,
    mount_instance_id: i64,
    revision: u64,
) -> Result<(), StorageError> {
    let revision = i64::try_from(revision).map_err(|_| StorageError::Incompatible)?;
    let advanced = tx
        .execute(
            "UPDATE tbg_origins.mount_instance_styles
             SET revision = revision + 1, updated_at = transaction_timestamp()
             WHERE world_id = 1 AND mount_instance_id = $1
               AND revision = $2 AND revision < 9223372036854775807",
            &[&mount_instance_id, &revision],
        )
        .await
        .map_err(statement_failure)?;
    if advanced != 1 {
        return Err(StorageError::Conflict);
    }
    Ok(())
}

async fn unlocked(tx: &Transaction<'_>, actor: i64, skin: &str) -> Result<bool, StorageError> {
    tx.query_one(
        "SELECT EXISTS (
             SELECT FROM tbg_origins.mount_unlocked_skins
             WHERE world_id = 1 AND character_id = $1 AND skin_id = $2
         )",
        &[&actor, &skin],
    )
    .await
    .map(|row| row.get(0))
    .map_err(statement_failure)
}

async fn unlock(
    tx: &Transaction<'_>,
    actor: i64,
    skin: &str,
    item: &str,
    operation: &str,
) -> Result<Status, StorageError> {
    if unlocked(tx, actor, skin).await? {
        return Ok(Status::AlreadyUnlocked);
    }
    if !projection::burn_skin_item(tx, actor, item, operation).await? {
        return Ok(Status::ItemUnavailable);
    }
    tx.execute(
        "INSERT INTO tbg_origins.mount_unlocked_skins (world_id, character_id, skin_id)
         VALUES (1, $1, $2)",
        &[&actor, &skin],
    )
    .await
    .map_err(statement_failure)?;
    Ok(Status::Applied)
}

async fn cosmetics(
    tx: &Transaction<'_>,
    actor: i64,
    mount_instance_id: i64,
    change: &Change,
    state: Option<&super::MountState>,
) -> Result<Status, StorageError> {
    let current_body = state.and_then(|state| state.skin.as_deref());
    let current_saddle = state.and_then(|state| state.saddle_skin.as_deref());
    let (body, saddle, selected) = match change {
        Change::Skin { skin } => (skin.as_deref(), current_saddle, skin.as_deref()),
        Change::SaddleSkin { skin } => (current_body, skin.as_deref(), skin.as_deref()),
        Change::Restore => (None, None, None),
        Change::Unlock { .. } => return Err(StorageError::Incompatible),
    };
    if let Some(selected) = selected
        && !unlocked(tx, actor, selected).await?
    {
        return Ok(Status::SkinLocked);
    }
    ensure_style_row(tx, mount_instance_id).await?;
    tx.execute(
        "UPDATE tbg_origins.mount_instance_styles
         SET skin_id = $2, saddle_skin_id = $3, updated_at = transaction_timestamp()
         WHERE world_id = 1 AND mount_instance_id = $1",
        &[&mount_instance_id, &body, &saddle],
    )
    .await
    .map_err(statement_failure)?;
    Ok(Status::Applied)
}
