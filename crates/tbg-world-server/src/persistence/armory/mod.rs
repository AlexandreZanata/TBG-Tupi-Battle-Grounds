//! ECO04 individual weapons in PostgreSQL: the cards a player sees, the belt the authority
//! arms, minting a crafted weapon into one location, and wear recorded against the repair
//! generation it was measured in. Weapons never live outside `item_instances` and its slots.
use super::{StorageError, ground::rules::Hunting, statement_failure, uuid_text};
use tbg_world_backend::content::{BindPolicy, ItemDef};
use tbg_world_protocol::{WEAPON_IN_BAG, WEAPON_IN_VAULT, WeaponCard, WeaponStats};
use tokio_postgres::{GenericClient, Row, Transaction};

/// Whether this database holds weapons as instances (ECO04 conversion installed).
pub(crate) async fn instanced(db: &impl GenericClient) -> Result<bool, StorageError> {
    Ok(db
        .query_one(
            "SELECT to_regprocedure('tbg_origins.convert_weapon_entitlements(bigint,bigint)')
                 IS NOT NULL",
            &[],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

/// Wear the live actor measured on one carried instance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Wear {
    pub instance: [u8; 16],
    pub durability: u16,
    pub repairs: u32,
}

pub(crate) fn instance_text(instance: [u8; 16]) -> String {
    uuid_text(u128::from_be_bytes(instance))
}

pub(crate) fn instance_from_text(text: &str) -> Option<[u8; 16]> {
    let hex: String = text.chars().filter(|c| *c != '-').collect();
    u128::from_str_radix(&hex, 16).ok().map(u128::to_be_bytes)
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

/// The profile the authority fires with: the catalog weapon (cross-validated against the world
/// arsenal) with the shared upgrade rule. The same function feeds combat.
pub(crate) fn stats(item: &ItemDef, upgrade: u8) -> WeaponStats {
    let base = u16::try_from(item.attack_bonus.max(0)).unwrap_or(u16::MAX);
    WeaponStats {
        damage: tbg_world_core::upgraded_damage(base, upgrade),
        range_cm: item.range_cm,
        cooldown_ticks: u16::try_from(item.cooldown_ticks).unwrap_or(u16::MAX),
        reload_ticks: u16::try_from(item.reload_ticks).unwrap_or(u16::MAX),
    }
}

const COLUMNS: &str = "s.slot_index, i.instance_id::text, s.item_id, o.ordinal, i.upgrade_level,
    i.durability, i.max_durability, i.maintenance, i.bound, i.origin,
    COALESCE(i.crafted_by_name, ''), extract(epoch FROM i.created_at)::bigint";

/// Fill each card's effective profile from the catalog.
pub(crate) fn with_stats(mut cards: Vec<WeaponCard>, hunting: &Hunting) -> Vec<WeaponCard> {
    cards.retain_mut(|card| {
        let Some(def) = hunting.catalog.items.get(&card.item_id) else {
            return false;
        };
        card.stats = stats(def, card.upgrade);
        true
    });
    cards
}

/// A card without its profile: the authority fills it from the live weapon rules, and views
/// from the catalog (`with_stats`).
fn card(row: &Row, place: u8) -> Option<WeaponCard> {
    let item: &str = row.get(2);
    let upgrade = u8::try_from(row.get::<_, i16>(4)).ok()?;
    Some(WeaponCard {
        slot: u16::try_from(row.get::<_, i16>(0)).ok()?,
        instance: instance_from_text(row.get(1))?,
        item_id: item.to_owned(),
        weapon_id: u8::try_from(row.get::<_, i16>(3)).ok()?,
        place,
        upgrade,
        durability: u16::try_from(row.get::<_, i32>(5)).ok()?,
        max_durability: u16::try_from(row.get::<_, i32>(6)).ok()?,
        repairs: u32::try_from(row.get::<_, i32>(7)).ok()?,
        stats: WeaponStats::default(),
        bound: row.get(8),
        origin: origin(row.get(9)),
        maker: row.get(10),
        made_unix: u64::try_from(row.get::<_, i64>(11)).unwrap_or(0),
    })
}

/// The unreserved weapons in the bag, by slot: what the character carries and fires. A weapon
/// reserved for a trade stays in the bag but cannot be armed.
pub(crate) async fn belt(
    db: &impl GenericClient,
    who: i64,
) -> Result<Vec<WeaponCard>, StorageError> {
    let rows = db
        .query(
            &format!(
                "SELECT {COLUMNS} FROM tbg_origins.inventory_slots s
                 JOIN tbg_origins.item_instances i USING (instance_id)
                 JOIN tbg_origins.outpost_weapon_ordinals o ON o.item_id = s.item_id
                 WHERE s.world_id = 1 AND s.character_id = $1 AND s.reserved_qty = 0
                 ORDER BY s.slot_index LIMIT 2"
            ),
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    Ok(rows.iter().filter_map(|r| card(r, WEAPON_IN_BAG)).collect())
}

/// Every weapon the character keeps in the personal vault (including migration overflow).
pub(crate) async fn stored(
    db: &impl GenericClient,
    who: i64,
) -> Result<Vec<WeaponCard>, StorageError> {
    let rows = db
        .query(
            &format!(
                "SELECT {COLUMNS} FROM (
                     SELECT slot_index, item_id, instance_id FROM tbg_origins.storage_slots
                     WHERE world_id = 1 AND character_id = $1 AND instance_id IS NOT NULL
                     UNION ALL
                     SELECT slot_index, item_id, instance_id FROM tbg_origins.outpost_vault_overflow
                     WHERE world_id = 1 AND character_id = $1 AND instance_id IS NOT NULL) s
                 JOIN tbg_origins.item_instances i USING (instance_id)
                 JOIN tbg_origins.outpost_weapon_ordinals o ON o.item_id = s.item_id
                 ORDER BY s.slot_index"
            ),
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    Ok(rows
        .iter()
        .filter_map(|r| card(r, WEAPON_IN_VAULT))
        .collect())
}

/// Apply live wear before anything moves, upgrades, repairs or reads a weapon. Durability
/// only falls this way and only within the same repair generation, so a stale or replayed
/// report can never restore durability or undo a repair. A `BindOnEquip` weapon binds on its
/// first worn shot.
pub(crate) async fn record_wear(
    db: &impl GenericClient,
    who: i64,
    reports: &[Wear],
) -> Result<(), StorageError> {
    for wear in reports {
        db.execute(
            "UPDATE tbg_origins.item_instances i
             SET durability = $3,
                 bound = i.bound OR d.bind_policy = 'BindOnEquip',
                 updated_at = clock_timestamp()
             FROM tbg_origins.item_definitions d
             WHERE d.item_id = i.item_id AND i.world_id = 1 AND i.owner_character_id = $1
               AND i.instance_id = $2::text::uuid AND i.maintenance = $4
               AND $3 < i.durability",
            &[
                &who,
                &instance_text(wear.instance),
                &i32::from(wear.durability),
                &i32::try_from(wear.repairs).unwrap_or(i32::MAX),
            ],
        )
        .await
        .map_err(statement_failure)?;
    }
    Ok(())
}

/// The name a crafted weapon is signed with: the character's display name, else its number.
/// Never an account email.
async fn signature(tx: &Transaction<'_>, who: i64) -> Result<String, StorageError> {
    Ok(tx
        .query_one(
            "SELECT COALESCE((SELECT display_name FROM tbg_origins.account_characters
                              WHERE world_id = 1 AND character_id = $1), '#' || $1::text)",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

/// Where a new weapon goes: the bag while the belt has room, else the personal vault.
pub(crate) enum Destination {
    Bag(i16),
    Vault(i16),
}

/// The first free bag slot if fewer than two weapons are carried, else the first free vault
/// slot. Call after the inputs left the bag so a freed slot counts.
pub(crate) async fn destination(
    tx: &Transaction<'_>,
    who: i64,
    bag: i16,
) -> Result<Option<Destination>, StorageError> {
    let row = tx
        .query_one(
            "SELECT
               (SELECT count(*) FROM tbg_origins.inventory_slots s
                JOIN tbg_origins.item_definitions d USING (item_id)
                WHERE s.world_id = 1 AND s.character_id = $1 AND d.category = 'Weapon'),
               (SELECT min(n)::smallint FROM generate_series(0, $2::smallint - 1) n
                WHERE NOT EXISTS (SELECT 1 FROM tbg_origins.inventory_slots s
                    WHERE s.world_id = 1 AND s.character_id = $1 AND s.slot_index = n)),
               (SELECT min(n)::smallint FROM generate_series(0, p.storage_capacity - 1) n
                WHERE NOT EXISTS (SELECT 1 FROM tbg_origins.storage_slots s
                    WHERE s.world_id = 1 AND s.character_id = $1 AND s.slot_index = n))
             FROM tbg_origins.character_progression p
             WHERE p.world_id = 1 AND p.character_id = $1",
            &[&who, &bag],
        )
        .await
        .map_err(statement_failure)?;
    let carried: i64 = row.get(0);
    let free_bag: Option<i16> = row.get(1);
    let free_vault: Option<i16> = row.get(2);
    Ok(match (carried < 2, free_bag, free_vault) {
        (true, Some(slot), _) => Some(Destination::Bag(slot)),
        (_, _, Some(slot)) => Some(Destination::Vault(slot)),
        _ => None,
    })
}

/// The first free bag slot (ECO05 gear goes to the bag only: the bank stores weapons).
pub(crate) async fn free_bag_slot(
    tx: &Transaction<'_>,
    who: i64,
    bag: i16,
) -> Result<Option<i16>, StorageError> {
    Ok(tx
        .query_one(
            "SELECT min(n)::smallint FROM generate_series(0, $2::smallint - 1) n
             WHERE NOT EXISTS (SELECT 1 FROM tbg_origins.inventory_slots s
                 WHERE s.world_id = 1 AND s.character_id = $1 AND s.slot_index = n)",
            &[&who, &bag],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

/// Mint one crafted weapon or gear piece at full durability into its destination, signed by
/// its maker.
pub(crate) async fn mint(
    tx: &Transaction<'_>,
    who: i64,
    item: &ItemDef,
    to: &Destination,
) -> Result<String, StorageError> {
    let (kind, table, slot) = match to {
        Destination::Bag(slot) => ("Inventory", "inventory_slots", *slot),
        Destination::Vault(slot) => ("Storage", "storage_slots", *slot),
    };
    let maker = signature(tx, who).await?;
    let durability = i32::try_from(item.max_durability).map_err(|_| StorageError::Incompatible)?;
    let key: String = tx
        .query_one(
            "INSERT INTO tbg_origins.item_instances (instance_id, world_id, item_id,
                 owner_character_id, location_kind, location_ref, durability, max_durability,
                 bound, origin, crafted_by, crafted_by_name)
             VALUES (gen_random_uuid(), 1, $1, $2, $3, $4, $5, $5, $6, 'crafted', $2, $7)
             RETURNING instance_id::text",
            &[
                &item.id,
                &who,
                &kind,
                &format!("char:{who}:slot:{slot}"),
                &durability,
                &(item.bind_policy == BindPolicy::BindOnPickup),
                &maker,
            ],
        )
        .await
        .map_err(statement_failure)?
        .get(0);
    // The table name comes from the destination only.
    tx.execute(
        &format!(
            "INSERT INTO tbg_origins.{table} (world_id, character_id, slot_index, item_id,
                 quantity, instance_id)
             VALUES (1, $1, $2, $3, 1, $4::text::uuid)"
        ),
        &[&who, &slot, &item.id, &key],
    )
    .await
    .map_err(statement_failure)?;
    Ok(key)
}

/// The belt and the bag revision it was read at, for the authority after a pickup.
pub(crate) async fn reload(
    client: &mut tokio_postgres::Client,
    who: i64,
) -> Result<(u64, Vec<WeaponCard>), StorageError> {
    let tx = client.transaction().await.map_err(statement_failure)?;
    let revision: i64 = tx
        .query_opt(
            "SELECT revision FROM tbg_origins.outpost_vaults WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .map_or(1, |r| r.get(0));
    let cards = belt(&tx, who).await?;
    tx.commit().await.map_err(super::commit_failure)?;
    Ok((u64::try_from(revision).unwrap_or(1), cards))
}
