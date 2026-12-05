//! The persistent onboarding of a new explorer (ADR-0035): a permanent human, one starter
//! dinosaur generated once by the server, the starter weapon and saddle. Repeating the
//! request returns the same receipt; nothing is drawn twice.

use tbg_world_core::MountPreview;
use tbg_world_core::genetics::{CreatureGenetics, GENERATION_VERSION, roll_genetics};
use tokio_postgres::Transaction;

use super::super::roster::birth_seed;
use super::super::schema::CatalogBinding;
use super::identity::{self, IdentitySetup, StoredIdentity};
use super::{Hash, Reply, appearance_index, db};
use crate::persistence::StorageError;

/// Every preview account lives in world 1 (see `create_character`).
pub(super) const WORLD: i64 = 1;

/// What a completed onboarding granted, read back from storage.
pub(crate) struct Receipt {
    pub(crate) instance: i64,
    pub(crate) mount: String,
    pub(crate) genetics: CreatureGenetics,
    pub(crate) preview: MountPreview,
    pub(crate) weapon: String,
    pub(crate) appearance: String,
}

pub(crate) struct Onboarding {
    /// The character the session belongs to; a saved session learns it here.
    pub(crate) character: i64,
    pub(crate) required: bool,
    pub(crate) receipt: Option<Receipt>,
    /// ADR-0047: the permanent look, once recorded, and what the launcher may still offer.
    pub(crate) identity: Option<StoredIdentity>,
    pub(crate) identity_setup: IdentitySetup,
}

/// The new explorer's choices; the server validates every one against the catalog.
pub(crate) struct Choice {
    pub(crate) appearance: String,
    pub(crate) mount: String,
    pub(crate) weapon: String,
    /// ADR-0047: the creator's recipe as 96 lowercase hex digits; older launchers send none.
    pub(crate) identity: Option<String>,
}

/// The live session's character; a given id must match it.
pub(super) async fn signed_in(
    tx: &Transaction<'_>,
    session: Hash,
    character: Option<i64>,
) -> Result<Option<i64>, StorageError> {
    let owner = tx
        .query_opt(
            "SELECT character_id FROM tbg_origins.preview_accounts
             WHERE session_digest = $1 AND session_expires > now() FOR UPDATE",
            &[&&session[..]],
        )
        .await
        .map_err(db)?
        .map(|row| row.get::<_, i64>(0));
    Ok(owner.filter(|owner| character.is_none_or(|given| given == *owner)))
}

async fn receipt(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    character: i64,
) -> Result<Option<Receipt>, StorageError> {
    let Some(row) = tx
        .query_opt(
            "SELECT o.starter_instance_id, o.starter_mount, o.starter_weapon, o.appearance_id,
                    m.vitality, m.strength, m.resistance, m.agility
             FROM tbg_origins.character_onboarding o
             JOIN tbg_origins.mount_instances m ON m.instance_id = o.starter_instance_id
             WHERE o.world_id = $1 AND o.character_id = $2",
            &[&WORLD, &character],
        )
        .await
        .map_err(db)?
    else {
        return Ok(None);
    };
    let gene = |index| {
        row.try_get::<_, i16>(index)
            .ok()
            .and_then(|value| u8::try_from(value).ok())
            .ok_or(StorageError::Incompatible)
    };
    let genetics = CreatureGenetics::new(gene(4)?, gene(5)?, gene(6)?, gene(7)?)
        .ok_or(StorageError::Incompatible)?;
    let mount: String = row.try_get(1).map_err(db)?;
    let preview = binding
        .growth()
        .and_then(|growth| growth.preview(&mount, genetics, 0))
        .ok_or(StorageError::Incompatible)?;
    Ok(Some(Receipt {
        instance: row.try_get(0).map_err(db)?,
        mount,
        genetics,
        preview,
        weapon: row.try_get(2).map_err(db)?,
        appearance: row.try_get(3).map_err(db)?,
    }))
}

/// Whether the explorer must still choose, and what it received if it already did.
pub(super) async fn status(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    session: Hash,
    character: Option<i64>,
) -> Result<Reply, StorageError> {
    let Some(character) = signed_in(tx, session, character).await? else {
        return Ok(Reply::Denied);
    };
    let state = tx
        .query_opt(
            "SELECT state FROM tbg_origins.character_onboarding
             WHERE world_id = $1 AND character_id = $2 FOR UPDATE",
            &[&WORLD, &character],
        )
        .await
        .map_err(db)?
        .map(|row| row.get::<_, String>(0));
    let required = state.as_deref() == Some("required");
    let receipt = if required {
        None
    } else {
        receipt(tx, binding, character).await?
    };
    let identity = identity::stored(tx, binding, character).await?;
    let identity_setup = match (required, identity) {
        (true, _) => IdentitySetup::Required,
        (false, Some(_)) => IdentitySetup::Done,
        (false, None) => IdentitySetup::Available,
    };
    Ok(Reply::Onboarding(Onboarding {
        character,
        required,
        receipt,
        identity,
        identity_setup,
    }))
}

/// Complete onboarding once, in one transaction: human, dinosaur, weapon, saddle, receipt.
pub(super) async fn complete(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    session: Hash,
    character: Option<i64>,
    choice: Choice,
) -> Result<Reply, StorageError> {
    let Some(starters) = binding.onboarding() else {
        return Ok(Reply::Denied);
    };
    let Some(character) = signed_in(tx, session, character).await? else {
        return Ok(Reply::Denied);
    };
    let state = tx
        .query_opt(
            "SELECT state FROM tbg_origins.character_onboarding
             WHERE world_id = $1 AND character_id = $2 FOR UPDATE",
            &[&WORLD, &character],
        )
        .await
        .map_err(db)?
        .map(|row| row.get::<_, String>(0));
    if state.as_deref() != Some("required") {
        // A retry, a lost reply or a reopened screen returns the same explorer.
        return status(tx, binding, session, Some(character)).await;
    }
    let weapon = starters
        .weapons
        .iter()
        .find(|(key, _)| *key == choice.weapon)
        .map(|(_, ordinal)| *ordinal);
    // ADR-0047: a recipe, when sent, must satisfy the shipped catalog like every other choice.
    let look = match &choice.identity {
        Some(text) => match identity::chosen(binding, text) {
            Some(recipe) => Some(recipe),
            None => return Ok(Reply::Denied),
        },
        None => None,
    };
    let species = starters
        .mounts
        .iter()
        .find(|(mount, _)| *mount == choice.mount);
    let (Some(_), Some((_, saddle)), true) = (
        weapon,
        species,
        appearance_index(&choice.appearance).is_some(),
    ) else {
        return Ok(Reply::Denied);
    };
    let seed = birth_seed()?;
    let genes = roll_genetics(&seed);
    let instance: i64 = tx
        .query_one(
            "INSERT INTO tbg_origins.mount_instances (world_id, owner_character_id,
                mount_content_id, origin, generation_version, vitality, strength, resistance,
                agility, seed)
             VALUES ($1, $2, $3, 'starter', $4, $5, $6, $7, $8, $9)
             RETURNING instance_id",
            &[
                &WORLD,
                &character,
                &choice.mount,
                &i16::try_from(GENERATION_VERSION).unwrap_or(1),
                &i16::from(genes.vitality),
                &i16::from(genes.strength),
                &i16::from(genes.resistance),
                &i16::from(genes.agility),
                &&seed[..],
            ],
        )
        .await
        .map_err(db)?
        .get(0);
    super::super::roster::record_arrivals(tx, WORLD, character).await?;
    // ECO05: the starter saddle is one bound instance installed on the dinosaur, never a right
    // on the animal; the dinosaur wears exactly one, fitted to its species (ADR-0049).
    if let Some(saddle) = saddle {
        let installed: Option<String> = tx
            .query_one(
                "SELECT tbg_origins.install_mount_gear($1, $2, $3, 'saddle', 'starter', true)::text",
                &[&WORLD, &instance, saddle],
            )
            .await
            .map_err(db)?
            .get(0);
        if installed.is_none() {
            return Err(StorageError::Incompatible);
        }
    }
    // ECO04: the starter weapon is one bound instance in the bag, never a catalog mask.
    tx.execute(
        "INSERT INTO tbg_origins.outpost_vaults (world_id, character_id, carried, entitled)
         VALUES ($1, $2, 0, 0)
         ON CONFLICT (world_id, character_id) DO UPDATE
         SET carried = 0, entitled = 0, revision = tbg_origins.outpost_vaults.revision + 1",
        &[&WORLD, &character],
    )
    .await
    .map_err(db)?;
    let weapon_item = choice.weapon.replace('-', "_");
    let minted = tx
        .execute(
            "WITH slot AS (
                 SELECT min(n)::smallint AS n FROM generate_series(0, 59) n
                 WHERE NOT EXISTS (SELECT 1 FROM tbg_origins.inventory_slots s
                     WHERE s.world_id = $1 AND s.character_id = $2 AND s.slot_index = n)),
             made AS (
                 INSERT INTO tbg_origins.item_instances (instance_id, world_id, item_id,
                     owner_character_id, location_kind, location_ref, durability,
                     max_durability, bound, origin)
                 SELECT gen_random_uuid(), $1, d.item_id, $2, 'Inventory',
                     'char:' || $2 || ':slot:' || slot.n, d.max_durability, d.max_durability,
                     true, 'starter'
                 FROM tbg_origins.item_definitions d, slot
                 WHERE d.item_id = $3 AND d.category = 'Weapon' AND slot.n IS NOT NULL
                 RETURNING instance_id, item_id, location_ref)
             INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index,
                 item_id, quantity, instance_id)
             SELECT $1, $2, slot.n, made.item_id, 1, made.instance_id FROM made, slot",
            &[&WORLD, &character, &weapon_item],
        )
        .await
        .map_err(db)?;
    if minted != 1 {
        return Err(StorageError::Incompatible);
    }
    tx.execute(
        "UPDATE tbg_origins.preview_accounts SET appearance_id = $1 WHERE character_id = $2",
        &[&choice.appearance, &character],
    )
    .await
    .map_err(db)?;
    tx.execute(
        "UPDATE tbg_origins.character_onboarding
         SET state = 'completed', config_version = $3, appearance_id = $4, starter_mount = $5,
             starter_instance_id = $6, starter_weapon = $7, completed_at = clock_timestamp()
         WHERE world_id = $1 AND character_id = $2",
        &[
            &WORLD,
            &character,
            &starters.version,
            &choice.appearance,
            &choice.mount,
            &instance,
            &choice.weapon,
        ],
    )
    .await
    .map_err(db)?;
    if let Some(recipe) = &look {
        identity::record(tx, character, recipe, "onboarding").await?;
    }
    status(tx, binding, session, Some(character)).await
}

/// A new account's character starts with its onboarding open.
pub(super) async fn open(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    character: i64,
) -> Result<(), StorageError> {
    if !binding.has_genetics() {
        return Ok(());
    }
    tx.execute(
        "INSERT INTO tbg_origins.character_onboarding (world_id, character_id, state, config_version)
         VALUES ($1, $2, 'required', 0)",
        &[&WORLD, &character],
    )
    .await
    .map_err(db)?;
    Ok(())
}
