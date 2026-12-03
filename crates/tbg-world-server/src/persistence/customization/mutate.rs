//! Fence one durable customization mutation with the existing inventory row lock.

use tokio_postgres::Transaction;

use super::{
    Change, Status, StorageError, inventory, projection, receipt::Receipt, statement_failure,
    valid_key,
};
use crate::persistence::ground;

pub(super) async fn apply(
    tx: &Transaction<'_>,
    actor: i64,
    mount: &str,
    operation: u128,
    expected: u64,
    change: &Change,
    denial: Option<Status>,
) -> Result<Status, StorageError> {
    let Some(receipt) = Receipt::new(actor, mount, operation, expected, change) else {
        return Ok(Status::Invalid);
    };
    if expected == 0 || !valid_change(change) {
        return Ok(Status::Invalid);
    }
    // Ground Loot and farmers take the same lock before modifying inventory.
    let capacity = ground::goods::lock(tx, actor).await?;
    if let Some(status) = receipt.check(tx).await? {
        return Ok(status);
    }
    // A retry can arrive after the actor moves or evolves. Admission restrictions
    // still apply to fresh operations, while a committed receipt remains usable.
    if let Some(status) = denial {
        return Ok(status);
    }
    let mount_state = projection::one(tx, actor, mount).await?;
    let revision = mount_state.as_ref().map_or(1, |state| state.revision);
    if expected != revision {
        return Ok(Status::Stale);
    }
    let status = match change {
        Change::Equip {
            slot,
            instance,
            item,
            required_level,
        } => {
            if !can_equip(tx, actor, *required_level).await? {
                return Ok(Status::Level);
            }
            inventory::equip(tx, actor, mount, *slot, *instance, item).await?
        }
        Change::Unequip { slot } => inventory::unequip(tx, actor, mount, *slot, capacity).await?,
        Change::Unlock { skin, item } => {
            unlock(tx, actor, skin, item, &receipt.operation.to_hyphenated()).await?
        }
        Change::Restore => {
            if let Some(state) = &mount_state {
                let status =
                    inventory::restore(tx, actor, mount, capacity, &state.equipment).await?;
                if status != Status::Applied {
                    return Ok(status);
                }
            }
            cosmetics(tx, actor, mount, change, mount_state.as_ref()).await?
        }
        Change::Skin { .. } | Change::SaddleSkin { .. } => {
            cosmetics(tx, actor, mount, change, mount_state.as_ref()).await?
        }
    };
    if status == Status::Applied && !matches!(change, Change::Unlock { .. }) {
        bump(tx, actor, mount, revision).await?;
    }
    if matches!(status, Status::Applied | Status::AlreadyUnlocked) {
        receipt.write(tx, status).await?;
    }
    Ok(status)
}

fn valid_change(change: &Change) -> bool {
    match change {
        Change::Equip {
            item,
            instance,
            required_level,
            ..
        } => *instance != 0 && valid_key(item) && (1..=100).contains(required_level),
        Change::Skin { skin } | Change::SaddleSkin { skin } => {
            skin.as_deref().is_none_or(valid_key)
        }
        Change::Unlock { skin, item } => valid_key(skin) && valid_key(item),
        Change::Unequip { .. } | Change::Restore => true,
    }
}

async fn can_equip(tx: &Transaction<'_>, actor: i64, required: u8) -> Result<bool, StorageError> {
    tx.query_one(
        "SELECT level >= $2 FROM tbg_origins.character_progression WHERE world_id=1 AND character_id=$1",
        &[&actor, &i32::from(required)],
    ).await.map(|row| row.get(0)).map_err(statement_failure)
}

pub(super) async fn ensure_mount(
    tx: &Transaction<'_>,
    actor: i64,
    mount: &str,
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.mount_customizations (world_id,character_id,mount_content_id)
         VALUES(1,$1,$2) ON CONFLICT DO NOTHING",
        &[&actor, &mount],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

async fn bump(
    tx: &Transaction<'_>,
    actor: i64,
    mount: &str,
    revision: u64,
) -> Result<(), StorageError> {
    let revision = i64::try_from(revision).map_err(|_| StorageError::Incompatible)?;
    let advanced = tx
        .execute(
            "UPDATE tbg_origins.mount_customizations SET revision=revision+1
         WHERE world_id=1 AND character_id=$1 AND mount_content_id=$2
           AND revision=$3 AND revision<9223372036854775807",
            &[&actor, &mount, &revision],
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
        "SELECT EXISTS (SELECT FROM tbg_origins.mount_unlocked_skins
           WHERE world_id=1 AND character_id=$1 AND skin_id=$2)",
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
    if !inventory::burn_skin_item(tx, actor, item, operation).await? {
        return Ok(Status::ItemUnavailable);
    }
    tx.execute(
        "INSERT INTO tbg_origins.mount_unlocked_skins (world_id,character_id,skin_id) VALUES(1,$1,$2)",
        &[&actor, &skin],
    ).await.map_err(statement_failure)?;
    Ok(Status::Applied)
}

async fn cosmetics(
    tx: &Transaction<'_>,
    actor: i64,
    mount: &str,
    change: &Change,
    state: Option<&super::MountState>,
) -> Result<Status, StorageError> {
    let current_body = state.and_then(|state| state.skin.as_deref());
    let current_saddle = state.and_then(|state| state.saddle_skin.as_deref());
    let (body, saddle, selected) = match change {
        Change::Skin { skin } => (skin.as_deref(), current_saddle, skin.as_deref()),
        Change::SaddleSkin { skin } => (current_body, skin.as_deref(), skin.as_deref()),
        Change::Restore => (None, None, None),
        _ => return Err(StorageError::Incompatible),
    };
    if let Some(selected) = selected
        && !unlocked(tx, actor, selected).await?
    {
        return Ok(Status::SkinLocked);
    }
    ensure_mount(tx, actor, mount).await?;
    tx.execute(
        "UPDATE tbg_origins.mount_customizations SET skin_id=$3,saddle_skin_id=$4
         WHERE world_id=1 AND character_id=$1 AND mount_content_id=$2",
        &[&actor, &mount, &body, &saddle],
    )
    .await
    .map_err(statement_failure)?;
    Ok(Status::Applied)
}
