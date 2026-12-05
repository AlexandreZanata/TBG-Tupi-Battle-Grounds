//! ECO05 equip and unequip at Casa da Montaria: one PostgreSQL transaction per request under
//! the character's progression lock, the character's gear revision as the operation identity
//! (one immutable receipt each), and a savepoint so a refusal moves nothing. A piece is always
//! in exactly one place: the bag slot it leaves is the one a replaced piece returns to.
use super::{cards, fits, gear_def, with_catalog};
use crate::persistence::{
    StorageError,
    armory::{self, Wear, instance_text},
    commit_failure,
    ground::{goods, rules::Hunting},
    statement_failure,
};
use std::sync::Arc;
use tbg_world_backend::content::MountSlot;
use tbg_world_protocol::{GearAction, GearCard, GearResult};
use tokio_postgres::{Client, Transaction};

pub(crate) struct Request {
    pub character: i64,
    pub hunting: Arc<Hunting>,
    pub revision: u64,
    pub action: GearAction,
    /// Live wear of every carried weapon and installed piece, recorded first.
    pub wear: Vec<Wear>,
    /// The dinosaur the character rides now: its gear changes only on foot.
    pub ridden: Option<u64>,
}

pub(crate) struct Outcome {
    /// The revision the next equip or unequip must name.
    pub revision: u64,
    pub result: GearResult,
    /// Installed pieces, then the bag's, with catalog stats.
    pub cards: Vec<GearCard>,
}

async fn next_revision(tx: &Transaction<'_>, who: i64) -> Result<i64, StorageError> {
    Ok(tx
        .query_one(
            "SELECT COALESCE(max(revision), 0) + 1 FROM tbg_origins.mount_gear_receipts
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

/// A retry of a committed revision returns `Applied` when it names the same change.
async fn replay(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
    action: GearAction,
) -> Result<GearResult, StorageError> {
    let Some(row) = tx
        .query_opt(
            "SELECT action, mount_instance_id, slot, instance_id::text
             FROM tbg_origins.mount_gear_receipts
             WHERE world_id = 1 AND character_id = $1 AND revision = $2",
            &[&who, &revision],
        )
        .await
        .map_err(statement_failure)?
    else {
        return Ok(GearResult::Stale);
    };
    let (kind, mount, slot, piece): (&str, i64, &str, &str) =
        (row.get(0), row.get(1), row.get(2), row.get(3));
    let same = match action {
        GearAction::Equip { mount: m, item } => {
            kind == "equip" && i64::try_from(m) == Ok(mount) && instance_text(item) == piece
        }
        GearAction::Unequip { mount: m, slot: s } => {
            kind == "unequip"
                && i64::try_from(m) == Ok(mount)
                && MountSlot::from_ordinal(s).is_some_and(|s| s.key() == slot)
        }
        GearAction::Inspect => false,
    };
    Ok(if same {
        GearResult::Applied
    } else {
        GearResult::Conflict
    })
}

/// The owner's dinosaur's coat, locked for the change; `None` when it is not theirs.
async fn owned_mount(
    tx: &Transaction<'_>,
    who: i64,
    mount: u64,
) -> Result<Option<(i64, String)>, StorageError> {
    let Ok(id) = i64::try_from(mount) else {
        return Ok(None);
    };
    Ok(tx
        .query_opt(
            "SELECT mount_content_id FROM tbg_origins.mount_instances
             WHERE world_id = 1 AND instance_id = $1 AND owner_character_id = $2
               AND ownership IN ('owned', 'stabled')
             FOR UPDATE",
            &[&id, &who],
        )
        .await
        .map_err(statement_failure)?
        .map(|row| (id, row.get(0))))
}

/// Put an owned instance into a bag slot (mount gear and explorer wear alike).
pub(crate) async fn to_bag(
    tx: &Transaction<'_>,
    who: i64,
    piece: &str,
    slot: i16,
) -> Result<(), StorageError> {
    let item: String = tx
        .query_one(
            "UPDATE tbg_origins.item_instances
             SET location_kind = 'Inventory', location_ref = $3, updated_at = clock_timestamp()
             WHERE world_id = 1 AND owner_character_id = $1 AND instance_id = $2::text::uuid
             RETURNING item_id",
            &[&who, &piece, &format!("char:{who}:slot:{slot}")],
        )
        .await
        .map_err(statement_failure)?
        .get(0);
    tx.execute(
        "INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id,
             quantity, instance_id)
         VALUES (1, $1, $2, $3, 1, $4::text::uuid)",
        &[&who, &slot, &item, &piece],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

async fn receipt(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
    (action, mount, slot): (&str, i64, &str),
    (piece, replaced): (&str, Option<&str>),
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.mount_gear_receipts (world_id, character_id, revision, action,
             mount_instance_id, slot, instance_id, replaced_id)
         VALUES (1, $1, $2, $3, $4, $5, $6::text::uuid, $7::text::uuid)",
        &[&who, &revision, &action, &mount, &slot, &piece, &replaced],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

async fn equip(
    tx: &Transaction<'_>,
    req: &Request,
    revision: i64,
    (mount, item): (u64, [u8; 16]),
) -> Result<GearResult, StorageError> {
    let who = req.character;
    let Some((mount_id, coat)) = owned_mount(tx, who, mount).await? else {
        return Ok(GearResult::NotOwned);
    };
    let piece = instance_text(item);
    let Some(row) = tx
        .query_opt(
            "SELECT s.slot_index, s.item_id FROM tbg_origins.inventory_slots s
             JOIN tbg_origins.item_instances i ON i.instance_id = s.instance_id
             WHERE s.world_id = 1 AND s.character_id = $1 AND s.instance_id = $2::text::uuid
               AND s.reserved_qty = 0 AND i.owner_character_id = $1",
            &[&who, &piece],
        )
        .await
        .map_err(statement_failure)?
    else {
        return Ok(GearResult::NotOwned);
    };
    let (bag_slot, item_id): (i16, String) = (row.get(0), row.get(1));
    let catalog = &req.hunting.catalog;
    let Some(def) = gear_def(catalog, &item_id) else {
        return Ok(GearResult::NotOwned);
    };
    // A piece without its fitted model is never offered as wearable equipment.
    if def.placeholder_visual {
        return Ok(GearResult::Unavailable);
    }
    if !fits(catalog, def, &coat) {
        return Ok(GearResult::Incompatible);
    }
    if req.ridden == Some(mount) {
        return Ok(GearResult::Riding);
    }
    let slot = def.mount_slot.map_or("saddle", MountSlot::key);
    // The piece leaves the bag first; the one it replaces takes the freed slot.
    tx.execute(
        "DELETE FROM tbg_origins.inventory_slots
         WHERE world_id = 1 AND character_id = $1 AND slot_index = $2
           AND instance_id = $3::text::uuid",
        &[&who, &bag_slot, &piece],
    )
    .await
    .map_err(statement_failure)?;
    let replaced: Option<String> = tx
        .query_opt(
            "DELETE FROM tbg_origins.mount_equipment WHERE mount_instance_id = $1 AND slot = $2
             RETURNING instance_id::text",
            &[&mount_id, &slot],
        )
        .await
        .map_err(statement_failure)?
        .map(|row| row.get(0));
    if let Some(old) = &replaced {
        to_bag(tx, who, old, bag_slot).await?;
    }
    tx.execute(
        "UPDATE tbg_origins.item_instances i
         SET location_kind = 'Equipment', location_ref = $3,
             bound = i.bound OR d.bind_policy = 'BindOnEquip', updated_at = clock_timestamp()
         FROM tbg_origins.item_definitions d
         WHERE d.item_id = i.item_id AND i.world_id = 1 AND i.owner_character_id = $1
           AND i.instance_id = $2::text::uuid",
        &[&who, &piece, &format!("mount:{mount_id}:{slot}")],
    )
    .await
    .map_err(statement_failure)?;
    tx.execute(
        "INSERT INTO tbg_origins.mount_equipment (world_id, mount_instance_id, slot, instance_id)
         VALUES (1, $1, $2, $3::text::uuid)",
        &[&mount_id, &slot, &piece],
    )
    .await
    .map_err(statement_failure)?;
    receipt(
        tx,
        who,
        revision,
        ("equip", mount_id, slot),
        (&piece, replaced.as_deref()),
    )
    .await?;
    Ok(GearResult::Applied)
}

async fn unequip(
    tx: &Transaction<'_>,
    req: &Request,
    (revision, capacity): (i64, i16),
    (mount, slot): (u64, u8),
) -> Result<GearResult, StorageError> {
    let who = req.character;
    let Some(slot) = MountSlot::from_ordinal(slot).map(MountSlot::key) else {
        return Ok(GearResult::NotOwned);
    };
    let Some((mount_id, _)) = owned_mount(tx, who, mount).await? else {
        return Ok(GearResult::NotOwned);
    };
    if req.ridden == Some(mount) {
        return Ok(GearResult::Riding);
    }
    let Some(piece) = tx
        .query_opt(
            "DELETE FROM tbg_origins.mount_equipment WHERE mount_instance_id = $1 AND slot = $2
             RETURNING instance_id::text",
            &[&mount_id, &slot],
        )
        .await
        .map_err(statement_failure)?
        .map(|row| row.get::<_, String>(0))
    else {
        return Ok(GearResult::NotOwned);
    };
    let Some(bag_slot) = armory::free_bag_slot(tx, who, capacity).await? else {
        return Ok(GearResult::InventoryFull);
    };
    to_bag(tx, who, &piece, bag_slot).await?;
    receipt(
        tx,
        who,
        revision,
        ("unequip", mount_id, slot),
        (&piece, None),
    )
    .await?;
    Ok(GearResult::Applied)
}

async fn attempt(
    tx: &mut Transaction<'_>,
    req: &Request,
    (revision, capacity): (i64, i16),
) -> Result<GearResult, StorageError> {
    let savepoint = tx
        .savepoint("mount_gear")
        .await
        .map_err(statement_failure)?;
    let result = match req.action {
        GearAction::Equip { mount, item } => {
            equip(&savepoint, req, revision, (mount, item)).await?
        }
        GearAction::Unequip { mount, slot } => {
            unequip(&savepoint, req, (revision, capacity), (mount, slot)).await?
        }
        GearAction::Inspect => GearResult::Ready,
    };
    if result == GearResult::Applied {
        savepoint.commit().await.map_err(statement_failure)?;
    } else {
        savepoint.rollback().await.map_err(statement_failure)?;
    }
    Ok(result)
}

pub(crate) async fn perform(client: &mut Client, req: Request) -> Result<Outcome, StorageError> {
    let who = req.character;
    let mut tx = client.transaction().await.map_err(statement_failure)?;
    // The progression row serializes every bag, commerce, crafting and gear change.
    let capacity = goods::lock(&tx, who).await?;
    armory::record_wear(&tx, who, &req.wear).await?;
    let next = next_revision(&tx, who).await?;
    let result = if req.action == GearAction::Inspect {
        GearResult::Ready
    } else {
        let expected = i64::try_from(req.revision).map_err(|_| StorageError::RejectedOperation)?;
        if expected < next {
            replay(&tx, who, expected, req.action).await?
        } else if expected > next {
            GearResult::Stale
        } else {
            attempt(&mut tx, &req, (expected, capacity)).await?
        }
    };
    let next = next_revision(&tx, who).await?;
    let cards = with_catalog(cards(&tx, who).await?, &req.hunting);
    tx.commit().await.map_err(commit_failure)?;
    Ok(Outcome {
        revision: u64::try_from(next).unwrap_or(1),
        result,
        cards,
    })
}
