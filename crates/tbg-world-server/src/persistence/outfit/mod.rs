//! ADR-0056 the explorer's outfit in PostgreSQL: every wearable is one `item_instances` row,
//! worn in one slot (`explorer_outfit`) or carried in the bag. Cards carry what the database
//! knows; the catalog fills the bonuses with the shared upgrade rule, and the slots a piece
//! occupies come from its `wear` block, never from asset names.
mod change;

pub(crate) use change::{Outcome, Request, perform};

use super::{StorageError, armory::instance_from_text, ground::rules::Hunting, statement_failure};
use tbg_world_backend::content::{BackendCatalog, ItemDef, WearDef, WearSlot};
use tbg_world_core::WearModifiers;
use tbg_world_protocol::{WEAR_IN_BAG, WEAR_WORN, WearCard, WearMods};
use tokio_postgres::{GenericClient, Row};

/// Whether this database keeps the explorer's outfit (migration 1013).
pub(crate) async fn enabled(db: &impl GenericClient) -> Result<bool, StorageError> {
    Ok(db
        .query_one(
            "SELECT to_regclass('tbg_origins.explorer_outfit') IS NOT NULL",
            &[],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

/// A wearable that can be worn: a catalog piece with its fitted model.
pub(crate) fn wear_def<'a>(
    catalog: &'a BackendCatalog,
    item: &str,
) -> Option<(&'a ItemDef, &'a WearDef)> {
    catalog
        .wearable(item)
        .filter(|(def, _)| !def.placeholder_visual)
}

/// What a piece adds at an upgrade level: the catalog bonuses through the core rule, so the
/// simulation, the views and the client's comparison agree. `attack_bonus` never applies.
pub(crate) fn modifiers(def: &ItemDef, level: u8) -> WearModifiers {
    let narrow = |v: i32| i16::try_from(v).unwrap_or(if v < 0 { i16::MIN } else { i16::MAX });
    WearModifiers {
        hp: narrow(def.hp_bonus),
        defense: narrow(def.defense_bonus),
        speed_bps: narrow(def.speed_bonus_bps),
    }
    .upgraded(level)
}

pub(crate) fn wire(m: WearModifiers, bag: u8) -> WearMods {
    WearMods {
        hp: m.hp,
        defense: m.defense,
        speed_bps: m.speed_bps,
        bag,
    }
}

fn origin(text: &str) -> u8 {
    match text {
        "legacy" => 1,
        "starter" => 2,
        "crafted" => 3,
        "loot" => 4,
        "reward" => 5,
        _ => 0,
    }
}

const COLUMNS: &str = "i.instance_id::text, i.item_id, i.upgrade_level, i.durability,
    i.max_durability, i.maintenance, i.bound, i.origin, COALESCE(i.crafted_by_name, ''),
    extract(epoch FROM i.created_at)::bigint, o.slot, COALESCE(o.dye, 0::smallint)";

fn card(row: &Row) -> Option<WearCard> {
    let worn: Option<&str> = row.get(10);
    let slot = match worn {
        Some(key) => WearSlot::from_key(key)?.ordinal(),
        None => 0,
    };
    Some(WearCard {
        instance: instance_from_text(row.get(0))?,
        item_id: row.get(1),
        slot,
        place: if worn.is_some() {
            WEAR_WORN
        } else {
            WEAR_IN_BAG
        },
        upgrade: u8::try_from(row.get::<_, i16>(2)).ok()?,
        durability: u16::try_from(row.get::<_, i32>(3)).ok()?,
        max_durability: u16::try_from(row.get::<_, i32>(4)).ok()?,
        repairs: u32::try_from(row.get::<_, i32>(5)).ok()?,
        mods: WearMods::default(),
        dye: u8::try_from(row.get::<_, i16>(11)).ok()?,
        bound: row.get(6),
        origin: origin(row.get(7)),
        maker: row.get(8),
        made_unix: u64::try_from(row.get::<_, i64>(9)).unwrap_or(0),
    })
}

/// Every worn piece, then the unreserved wearables in the bag by bag slot. Bonuses and the
/// bag's slot hint are filled by `with_catalog`.
pub(crate) async fn cards(
    db: &impl GenericClient,
    who: i64,
) -> Result<Vec<WearCard>, StorageError> {
    let rows = db
        .query(
            &format!(
                "SELECT {COLUMNS} FROM tbg_origins.item_instances i
                 JOIN tbg_origins.item_definitions d
                   ON d.item_id = i.item_id AND d.category = 'Equipment'
                 LEFT JOIN tbg_origins.explorer_outfit o
                   ON o.instance_id = i.instance_id AND o.world_id = 1 AND o.character_id = $1
                 LEFT JOIN tbg_origins.inventory_slots s
                   ON s.instance_id = i.instance_id AND s.world_id = 1
                  AND s.character_id = $1 AND s.reserved_qty = 0
                 WHERE i.world_id = 1 AND i.owner_character_id = $1
                   AND (o.instance_id IS NOT NULL OR s.instance_id IS NOT NULL)
                 ORDER BY o.slot IS NULL, s.slot_index"
            ),
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    let mut cards: Vec<WearCard> = rows.iter().filter_map(card).collect();
    // Worn pieces by slot; the bag keeps its slot order (the sort is stable).
    cards.sort_by_key(|c| {
        if c.place == WEAR_WORN {
            (0, c.slot)
        } else {
            (1, 0)
        }
    });
    Ok(cards)
}

/// Fill the bonuses from the catalog and, in the bag, the first slot the piece fits. A piece
/// the catalog no longer describes as wearable is left out (it gives nothing and cannot be
/// worn).
pub(crate) fn with_catalog(mut cards: Vec<WearCard>, hunting: &Hunting) -> Vec<WearCard> {
    cards.retain_mut(|card| {
        let Some((def, wear)) = wear_def(&hunting.catalog, &card.item_id) else {
            return false;
        };
        if card.place == WEAR_IN_BAG {
            card.slot = wear.slot.slots().first().map_or(0, |s| s.ordinal());
            card.dye = 0;
        }
        card.mods = wire(modifiers(def, card.upgrade), wear.bag);
        true
    });
    cards
}

/// The last outfit revision: the public attire revision (0 before anything was worn).
pub(crate) async fn attire_revision(
    db: &impl GenericClient,
    who: i64,
) -> Result<u32, StorageError> {
    let last: i64 = db
        .query_one(
            "SELECT COALESCE(max(revision), 0) FROM tbg_origins.explorer_outfit_receipts
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .get(0);
    Ok(u32::try_from(last).unwrap_or(u32::MAX))
}
