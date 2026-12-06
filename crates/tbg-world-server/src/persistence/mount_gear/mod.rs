//! ECO05 mount gear in PostgreSQL: every saddle and armor piece is one `item_instances` row,
//! installed on one dinosaur (`mount_equipment`) or carried in the bag. Cards carry what the
//! database knows; the catalog fills slot, visual and modifiers with the shared upgrade rule,
//! and anatomical fit comes from the rig map, never from asset names.
mod stable;

pub(crate) use stable::{Outcome, Request, perform, to_bag};

use super::{StorageError, armory::instance_from_text, ground::rules::Hunting, statement_failure};
use tbg_world_backend::content::{BackendCatalog, ItemCategory, ItemDef};
use tbg_world_core::GearModifiers;
use tbg_world_protocol::{GEAR_IN_BAG, GEAR_INSTALLED, GearCard, GearMods};
use tokio_postgres::{GenericClient, Row};

/// Whether this database keeps mount gear as installed instances (migration 1011).
pub(crate) async fn enabled(db: &impl GenericClient) -> Result<bool, StorageError> {
    Ok(db
        .query_one(
            "SELECT to_regclass('tbg_origins.mount_equipment') IS NOT NULL",
            &[],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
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

/// What a piece adds at an upgrade level: the catalog bonuses through the core rule, so the
/// simulation, the views and the client's comparison agree.
pub(crate) fn modifiers(def: &ItemDef, level: u8) -> GearModifiers {
    let narrow = |v: i32| i16::try_from(v).unwrap_or(if v < 0 { i16::MIN } else { i16::MAX });
    GearModifiers {
        hp: narrow(def.hp_bonus),
        damage: narrow(def.attack_bonus),
        defense: narrow(def.defense_bonus),
        speed_bps: narrow(def.speed_bonus_bps),
    }
    .upgraded(level)
}

pub(crate) fn wire(m: GearModifiers) -> GearMods {
    GearMods {
        hp: m.hp,
        damage: m.damage,
        defense: m.defense,
        speed_bps: m.speed_bps,
    }
}

/// Whether a piece fits a dinosaur's anatomy: the coat's rig must be one the piece names.
pub(crate) fn fits(catalog: &BackendCatalog, def: &ItemDef, mount_key: &str) -> bool {
    catalog
        .mount_rigs
        .get(mount_key)
        .is_some_and(|rig| def.compatible_rigs.iter().any(|r| r == rig))
}

/// A gear definition that can be installed: a mount slot and a fitted model.
pub(crate) fn gear_def<'a>(catalog: &'a BackendCatalog, item: &str) -> Option<&'a ItemDef> {
    catalog
        .items
        .get(item)
        .filter(|d| d.category == ItemCategory::MountGear && d.mount_slot.is_some())
}

const COLUMNS: &str = "i.instance_id::text, i.item_id, i.upgrade_level, i.durability,
    i.max_durability, i.maintenance, i.bound, i.origin, COALESCE(i.crafted_by_name, ''),
    extract(epoch FROM i.created_at)::bigint, e.mount_instance_id";

fn card(row: &Row) -> Option<GearCard> {
    let mount: Option<i64> = row.get(10);
    Some(GearCard {
        instance: instance_from_text(row.get(0))?,
        item_id: row.get(1),
        slot: 0,
        visual: 0,
        place: if mount.is_some() {
            GEAR_INSTALLED
        } else {
            GEAR_IN_BAG
        },
        mount: mount.map_or(Some(0), |m| u64::try_from(m).ok())?,
        upgrade: u8::try_from(row.get::<_, i16>(2)).ok()?,
        durability: u16::try_from(row.get::<_, i32>(3)).ok()?,
        max_durability: u16::try_from(row.get::<_, i32>(4)).ok()?,
        repairs: u32::try_from(row.get::<_, i32>(5)).ok()?,
        mods: GearMods::default(),
        bound: row.get(6),
        origin: origin(row.get(7)),
        maker: row.get(8),
        made_unix: u64::try_from(row.get::<_, i64>(9)).unwrap_or(0),
        fits: 0,
    })
}

/// Every piece installed on the character's dinosaurs, then the unreserved pieces in its bag
/// by slot. Slot, visual and modifiers are filled by `with_catalog`.
pub(crate) async fn cards(
    db: &impl GenericClient,
    who: i64,
) -> Result<Vec<GearCard>, StorageError> {
    let rows = db
        .query(
            &format!(
                "SELECT {COLUMNS} FROM tbg_origins.item_instances i
                 JOIN tbg_origins.item_definitions d
                   ON d.item_id = i.item_id AND d.category = 'MountGear'
                 LEFT JOIN tbg_origins.mount_equipment e ON e.instance_id = i.instance_id
                 LEFT JOIN tbg_origins.inventory_slots s
                   ON s.instance_id = i.instance_id AND s.world_id = 1
                  AND s.character_id = $1 AND s.reserved_qty = 0
                 WHERE i.world_id = 1 AND i.owner_character_id = $1
                   AND (e.instance_id IS NOT NULL OR s.instance_id IS NOT NULL)
                 ORDER BY e.mount_instance_id NULLS LAST, e.slot, s.slot_index"
            ),
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    Ok(rows.iter().filter_map(card).collect())
}

/// Fill slot, visual and upgraded modifiers from the catalog; a piece the catalog no longer
/// describes as mount gear is left out (it gives nothing and cannot be installed).
pub(crate) fn with_catalog(mut cards: Vec<GearCard>, hunting: &Hunting) -> Vec<GearCard> {
    cards.retain_mut(|card| {
        let Some(def) = gear_def(&hunting.catalog, &card.item_id) else {
            return false;
        };
        card.slot = def.mount_slot.map_or(0, |s| s.ordinal());
        card.visual = def.gear_visual.min(7);
        card.mods = wire(modifiers(def, card.upgrade));
        true
    });
    cards
}
