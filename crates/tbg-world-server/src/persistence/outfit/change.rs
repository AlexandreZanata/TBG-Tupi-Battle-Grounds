//! ADR-0056 wear, remove and dye: one PostgreSQL transaction per request under the character's
//! progression lock, the character's outfit revision as the operation identity (one immutable
//! receipt each, also the public attire revision), and a savepoint so a refusal moves nothing.
//! A piece is always in exactly one place, and worn bag pieces raise the bag while worn.
use std::collections::BTreeSet;
use std::sync::Arc;

use super::{attire_revision, cards, wear_def, with_catalog};
use crate::persistence::{
    StorageError,
    armory::{self, Wear, instance_text},
    commit_failure,
    ground::{goods, rules::Hunting},
    mount_gear::to_bag,
    statement_failure,
};
use tbg_world_backend::content::WearSlot;
use tbg_world_protocol::{MAX_BAG_SLOTS, OutfitAction, OutfitResult, WearCard};
use tokio_postgres::{Client, Transaction};

pub(crate) struct Request {
    pub character: i64,
    pub hunting: Arc<Hunting>,
    pub revision: u64,
    pub action: OutfitAction,
    /// Live wear of every carried weapon, installed and worn piece, recorded first.
    pub wear: Vec<Wear>,
    /// Alive, on foot, not climbing and not in combat (the world decided at admission).
    pub allowed: bool,
    /// Entries of the shared dye table.
    pub dyes: u8,
}

pub(crate) struct Outcome {
    /// The revision the next wear, removal or dye must name.
    pub revision: u64,
    /// The last committed revision: what others see.
    pub attire: u32,
    pub result: OutfitResult,
    /// Worn pieces by slot, then the bag's, with catalog bonuses.
    pub cards: Vec<WearCard>,
    pub capacity: u16,
}

/// A worn piece read for a change.
struct Worn {
    slot: WearSlot,
    instance: String,
    bag: i16,
    dye: i16,
    occupies: BTreeSet<WearSlot>,
}

async fn next_revision(tx: &Transaction<'_>, who: i64) -> Result<i64, StorageError> {
    Ok(i64::from(attire_revision(tx, who).await?) + 1)
}

/// A retry of a committed revision returns `Applied` when it names the same change.
async fn replay(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
    action: OutfitAction,
) -> Result<OutfitResult, StorageError> {
    let Some(row) = tx
        .query_opt(
            "SELECT action, slot, instance_id::text, dye FROM tbg_origins.explorer_outfit_receipts
             WHERE world_id = 1 AND character_id = $1 AND revision = $2",
            &[&who, &revision],
        )
        .await
        .map_err(statement_failure)?
    else {
        return Ok(OutfitResult::Stale);
    };
    let (kind, slot, piece, dye): (&str, &str, &str, i16) =
        (row.get(0), row.get(1), row.get(2), row.get(3));
    let at = |s: u8| WearSlot::from_ordinal(s).is_some_and(|s| s.key() == slot);
    let same = match action {
        OutfitAction::Wear { item, slot: s } => {
            kind == "wear" && at(s) && instance_text(item) == piece
        }
        OutfitAction::Remove { slot: s } => kind == "remove" && at(s),
        OutfitAction::Dye { slot: s, dye: d } => kind == "dye" && at(s) && i16::from(d) == dye,
        OutfitAction::Inspect => false,
    };
    Ok(if same {
        OutfitResult::Applied
    } else {
        OutfitResult::Conflict
    })
}

/// Every worn piece with the slots its catalog definition occupies.
async fn worn(tx: &Transaction<'_>, req: &Request) -> Result<Vec<Worn>, StorageError> {
    let rows = tx
        .query(
            "SELECT o.slot, o.instance_id::text, o.bag, o.dye, i.item_id
             FROM tbg_origins.explorer_outfit o
             JOIN tbg_origins.item_instances i ON i.instance_id = o.instance_id
             WHERE o.world_id = 1 AND o.character_id = $1
             FOR UPDATE OF o",
            &[&req.character],
        )
        .await
        .map_err(statement_failure)?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            let slot = WearSlot::from_key(row.get(0))?;
            let occupies = wear_def(&req.hunting.catalog, row.get(4)).map_or_else(
                || BTreeSet::from([slot]),
                |(_, w)| w.occupies(slot).collect(),
            );
            Some(Worn {
                slot,
                instance: row.get(1),
                bag: row.get(2),
                dye: row.get(3),
                occupies,
            })
        })
        .collect())
}

/// Take a worn piece off its slot; the caller puts it in the bag.
async fn take_off(tx: &Transaction<'_>, who: i64, piece: &Worn) -> Result<(), StorageError> {
    tx.execute(
        "DELETE FROM tbg_origins.explorer_outfit
         WHERE world_id = 1 AND character_id = $1 AND slot = $2",
        &[&who, &piece.slot.key()],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

/// Resize the bag to `capacity`; `false` when an item still sits past the new end.
async fn resize(tx: &Transaction<'_>, who: i64, capacity: i16) -> Result<bool, StorageError> {
    let beyond: i64 = tx
        .query_one(
            "SELECT count(*) FROM tbg_origins.inventory_slots
             WHERE world_id = 1 AND character_id = $1 AND slot_index >= $2",
            &[&who, &capacity],
        )
        .await
        .map_err(statement_failure)?
        .get(0);
    if beyond > 0 {
        return Ok(false);
    }
    tx.execute(
        "UPDATE tbg_origins.character_progression SET inventory_capacity = $2,
             updated_at = clock_timestamp()
         WHERE world_id = 1 AND character_id = $1",
        &[&who, &capacity],
    )
    .await
    .map_err(statement_failure)?;
    Ok(true)
}

async fn receipt(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
    (action, slot, dye): (&str, WearSlot, i16),
    (piece, replaced): (&str, &[String]),
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.explorer_outfit_receipts (world_id, character_id, revision,
             action, slot, instance_id, dye, replaced_ids)
         VALUES (1, $1, $2, $3, $4, $5::text::uuid, $6, $7::text[]::uuid[])",
        &[
            &who,
            &revision,
            &action,
            &slot.key(),
            &piece,
            &dye,
            &replaced,
        ],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

/// The piece's bag slot, or why it cannot be worn from there.
async fn in_bag(
    tx: &Transaction<'_>,
    who: i64,
    piece: &str,
) -> Result<Result<(i16, String), OutfitResult>, StorageError> {
    let row = tx
        .query_opt(
            "SELECT s.slot_index, s.item_id, s.reserved_qty FROM tbg_origins.inventory_slots s
             JOIN tbg_origins.item_instances i ON i.instance_id = s.instance_id
             WHERE s.world_id = 1 AND s.character_id = $1 AND s.instance_id = $2::text::uuid
               AND i.owner_character_id = $1",
            &[&who, &piece],
        )
        .await
        .map_err(statement_failure)?;
    Ok(match row {
        None => Err(OutfitResult::NotOwned),
        Some(row) if row.get::<_, i32>(2) > 0 => Err(OutfitResult::Reserved),
        Some(row) => Ok((row.get(0), row.get(1))),
    })
}

/// Return pieces taken off to the bag: the first to the slot the worn piece left, the rest
/// to free slots below the new capacity.
async fn stow(
    tx: &Transaction<'_>,
    who: i64,
    (freed, capacity): (i16, i16),
    pieces: &[&Worn],
) -> Result<bool, StorageError> {
    let mut freed = (freed < capacity).then_some(freed);
    for piece in pieces {
        let slot = match freed.take() {
            Some(slot) => slot,
            None => match armory::free_bag_slot(tx, who, capacity).await? {
                Some(slot) => slot,
                None => return Ok(false),
            },
        };
        to_bag(tx, who, &piece.instance, slot).await?;
    }
    Ok(true)
}

async fn wear(
    tx: &Transaction<'_>,
    req: &Request,
    (revision, capacity): (i64, i16),
    (item, slot): ([u8; 16], u8),
) -> Result<OutfitResult, StorageError> {
    let who = req.character;
    let piece = instance_text(item);
    let (bag_slot, item_id) = match in_bag(tx, who, &piece).await? {
        Ok(found) => found,
        Err(refused) => return Ok(refused),
    };
    let Some((_, def)) = wear_def(&req.hunting.catalog, &item_id) else {
        return Ok(OutfitResult::NotOwned);
    };
    let Some(slot) = WearSlot::from_ordinal(slot).filter(|s| def.slot.fits(*s)) else {
        return Ok(OutfitResult::Incompatible);
    };
    let occupies: BTreeSet<WearSlot> = def.occupies(slot).collect();
    let all = worn(tx, req).await?;
    let replaced: Vec<&Worn> = all
        .iter()
        .filter(|w| !w.occupies.is_disjoint(&occupies))
        .collect();
    let grown = i32::from(capacity) + i32::from(def.bag)
        - replaced.iter().map(|w| i32::from(w.bag)).sum::<i32>();
    let Ok(grown) = i16::try_from(grown) else {
        return Ok(OutfitResult::Incompatible);
    };
    if grown > MAX_BAG_SLOTS as i16 {
        return Ok(OutfitResult::Incompatible);
    }
    tx.execute(
        "DELETE FROM tbg_origins.inventory_slots
         WHERE world_id = 1 AND character_id = $1 AND slot_index = $2
           AND instance_id = $3::text::uuid",
        &[&who, &bag_slot, &piece],
    )
    .await
    .map_err(statement_failure)?;
    for old in &replaced {
        take_off(tx, who, old).await?;
    }
    if !stow(tx, who, (bag_slot, grown), &replaced).await? {
        return Ok(OutfitResult::InventoryFull);
    }
    if !resize(tx, who, grown).await? {
        return Ok(OutfitResult::BagInUse);
    }
    // A new piece keeps the dye its slot showed when it can take one.
    let dye = replaced
        .iter()
        .find(|w| w.slot == slot && def.dyeable)
        .map_or(0, |w| w.dye);
    put_on(tx, who, (&piece, slot), (dye, i16::from(def.bag))).await?;
    let ids: Vec<String> = replaced.iter().map(|w| w.instance.clone()).collect();
    receipt(tx, who, revision, ("wear", slot, dye), (&piece, &ids)).await?;
    Ok(OutfitResult::Applied)
}

async fn put_on(
    tx: &Transaction<'_>,
    who: i64,
    (piece, slot): (&str, WearSlot),
    (dye, bag): (i16, i16),
) -> Result<(), StorageError> {
    tx.execute(
        "UPDATE tbg_origins.item_instances i
         SET location_kind = 'Equipment', location_ref = $3,
             bound = i.bound OR d.bind_policy = 'BindOnEquip', updated_at = clock_timestamp()
         FROM tbg_origins.item_definitions d
         WHERE d.item_id = i.item_id AND i.world_id = 1 AND i.owner_character_id = $1
           AND i.instance_id = $2::text::uuid",
        &[&who, &piece, &format!("char:{who}:wear:{}", slot.key())],
    )
    .await
    .map_err(statement_failure)?;
    tx.execute(
        "INSERT INTO tbg_origins.explorer_outfit (world_id, character_id, slot, instance_id,
             dye, bag)
         VALUES (1, $1, $2, $3::text::uuid, $4, $5)",
        &[&who, &slot.key(), &piece, &dye, &bag],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

async fn remove(
    tx: &Transaction<'_>,
    req: &Request,
    (revision, capacity): (i64, i16),
    slot: u8,
) -> Result<OutfitResult, StorageError> {
    let who = req.character;
    let all = worn(tx, req).await?;
    let Some(piece) = WearSlot::from_ordinal(slot).and_then(|s| all.iter().find(|w| w.slot == s))
    else {
        return Ok(OutfitResult::NotOwned);
    };
    let shrunk = capacity - piece.bag;
    take_off(tx, who, piece).await?;
    if !resize(tx, who, shrunk).await? {
        return Ok(OutfitResult::BagInUse);
    }
    if !stow(tx, who, (shrunk, shrunk), &[piece]).await? {
        return Ok(OutfitResult::InventoryFull);
    }
    receipt(
        tx,
        who,
        revision,
        ("remove", piece.slot, 0),
        (&piece.instance, &[]),
    )
    .await?;
    Ok(OutfitResult::Applied)
}

async fn dye(
    tx: &Transaction<'_>,
    req: &Request,
    revision: i64,
    (slot, dye): (u8, u8),
) -> Result<OutfitResult, StorageError> {
    let who = req.character;
    let rows = tx
        .query(
            "SELECT o.instance_id::text, i.item_id FROM tbg_origins.explorer_outfit o
             JOIN tbg_origins.item_instances i ON i.instance_id = o.instance_id
             WHERE o.world_id = 1 AND o.character_id = $1 AND o.slot = $2
             FOR UPDATE OF o",
            &[
                &who,
                &WearSlot::from_ordinal(slot).map_or("", WearSlot::key),
            ],
        )
        .await
        .map_err(statement_failure)?;
    let Some(row) = rows.first() else {
        return Ok(OutfitResult::NotOwned);
    };
    let (piece, item_id): (String, String) = (row.get(0), row.get(1));
    let dyeable = wear_def(&req.hunting.catalog, &item_id).is_some_and(|(_, w)| w.dyeable);
    // Natural (0) is always allowed; a colour needs a dyeable piece and a known dye.
    if dye > 0 && (dye >= req.dyes || !dyeable) {
        return Ok(OutfitResult::NotDyeable);
    }
    let Some(slot) = WearSlot::from_ordinal(slot) else {
        return Ok(OutfitResult::NotOwned);
    };
    tx.execute(
        "UPDATE tbg_origins.explorer_outfit SET dye = $3
         WHERE world_id = 1 AND character_id = $1 AND slot = $2",
        &[&who, &slot.key(), &i16::from(dye)],
    )
    .await
    .map_err(statement_failure)?;
    receipt(
        tx,
        who,
        revision,
        ("dye", slot, i16::from(dye)),
        (&piece, &[]),
    )
    .await?;
    Ok(OutfitResult::Applied)
}

async fn attempt(
    tx: &mut Transaction<'_>,
    req: &Request,
    (revision, capacity): (i64, i16),
) -> Result<OutfitResult, StorageError> {
    if !req.allowed {
        return Ok(OutfitResult::Unavailable);
    }
    let savepoint = tx
        .savepoint("explorer_outfit")
        .await
        .map_err(statement_failure)?;
    let result = match req.action {
        OutfitAction::Wear { item, slot } => {
            wear(&savepoint, req, (revision, capacity), (item, slot)).await?
        }
        OutfitAction::Remove { slot } => {
            remove(&savepoint, req, (revision, capacity), slot).await?
        }
        OutfitAction::Dye { slot, dye: d } => dye(&savepoint, req, revision, (slot, d)).await?,
        OutfitAction::Inspect => OutfitResult::Ready,
    };
    if result == OutfitResult::Applied {
        savepoint.commit().await.map_err(statement_failure)?;
    } else {
        savepoint.rollback().await.map_err(statement_failure)?;
    }
    Ok(result)
}

/// Read the outfit as it stands: what a login, a reread and every view show.
pub(crate) async fn read(
    tx: &Transaction<'_>,
    who: i64,
    hunting: &Hunting,
) -> Result<(u32, Vec<WearCard>, u16), StorageError> {
    let attire = attire_revision(tx, who).await?;
    let cards = with_catalog(cards(tx, who).await?, hunting);
    let capacity: i16 = tx
        .query_one(
            "SELECT inventory_capacity FROM tbg_origins.character_progression
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .get(0);
    Ok((attire, cards, u16::try_from(capacity).unwrap_or(0)))
}

pub(crate) async fn perform(client: &mut Client, req: Request) -> Result<Outcome, StorageError> {
    let who = req.character;
    let mut tx = client.transaction().await.map_err(statement_failure)?;
    // The progression row serializes every bag, commerce, crafting, gear and outfit change.
    let capacity = goods::lock(&tx, who).await?;
    armory::record_wear(&tx, who, &req.wear).await?;
    let next = next_revision(&tx, who).await?;
    let result = if req.action == OutfitAction::Inspect {
        OutfitResult::Ready
    } else {
        let expected = i64::try_from(req.revision).map_err(|_| StorageError::RejectedOperation)?;
        if expected < next {
            replay(&tx, who, expected, req.action).await?
        } else if expected > next {
            OutfitResult::Stale
        } else {
            attempt(&mut tx, &req, (expected, capacity)).await?
        }
    };
    let (attire, cards, capacity) = read(&tx, who, &req.hunting).await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(Outcome {
        revision: u64::from(attire) + 1,
        attire,
        result,
        cards,
        capacity,
    })
}
