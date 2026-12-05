//! The permanent character appearance (ADR-0047): recorded once, at onboarding or as an
//! existing explorer's first customization, and read back unchanged ever after.

use tbg_world_core::{AppearanceLimits, CharacterAppearance};
use tokio_postgres::{GenericClient, Transaction};

use super::super::schema::CatalogBinding;
use super::onboarding::{WORLD, signed_in, status};
use super::{Hash, Reply, db};
use crate::persistence::StorageError;

/// Every recorded look starts at this revision; only a future grooming rule may raise it.
const FIRST_REVISION: i32 = 1;

/// The stored recipe and its revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StoredIdentity {
    pub(crate) recipe: CharacterAppearance,
    pub(crate) revision: u32,
}

/// Whether an explorer still has to choose, may customize once, or already has its identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IdentitySetup {
    Required,
    Available,
    Done,
}

impl IdentitySetup {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Required => "required",
            Self::Available => "available",
            Self::Done => "done",
        }
    }
}

/// A stored recipe must still satisfy the shipped catalog; catalogs only append, so a refusal
/// means the database does not belong to this build.
fn read_recipe(bytes: &[u8], limits: Option<&AppearanceLimits>) -> Option<CharacterAppearance> {
    match limits {
        Some(limits) => CharacterAppearance::parse(bytes, limits).ok(),
        None => CharacterAppearance::decode(bytes).ok(),
    }
}

/// The character's stored identity, if it has one.
pub(in crate::persistence) async fn stored(
    client: &(impl GenericClient + Sync),
    binding: &CatalogBinding,
    character: i64,
) -> Result<Option<StoredIdentity>, StorageError> {
    let Some(row) = client
        .query_opt(
            "SELECT recipe, revision FROM tbg_origins.character_appearance
             WHERE world_id = $1 AND character_id = $2",
            &[&WORLD, &character],
        )
        .await
        .map_err(db)?
    else {
        return Ok(None);
    };
    let recipe = row
        .try_get::<_, &[u8]>(0)
        .ok()
        .and_then(|bytes| read_recipe(bytes, binding.appearance_limits()))
        .ok_or(StorageError::Incompatible)?;
    let revision = row
        .try_get::<_, i32>(1)
        .ok()
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0)
        .ok_or(StorageError::Incompatible)?;
    Ok(Some(StoredIdentity { recipe, revision }))
}

/// Validates an account request's recipe against the shipped catalog. `None` refuses it.
pub(super) fn chosen(binding: &CatalogBinding, text: &str) -> Option<CharacterAppearance> {
    CharacterAppearance::from_hex(text, binding.appearance_limits()?).ok()
}

/// Record the identity once; an existing row wins and is never rewritten.
pub(super) async fn record(
    tx: &Transaction<'_>,
    character: i64,
    recipe: &CharacterAppearance,
    origin: &str,
) -> Result<(), StorageError> {
    let bytes = recipe.encode();
    tx.execute(
        "INSERT INTO tbg_origins.character_appearance
             (world_id, character_id, recipe, revision, origin)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (world_id, character_id) DO NOTHING",
        &[&WORLD, &character, &&bytes[..], &FIRST_REVISION, &origin],
    )
    .await
    .map_err(db)?;
    Ok(())
}

/// An existing explorer's one first customization. It writes only the appearance row: kit,
/// genes, mounts, inventory, experience, coins and the account stay as they are. A retry, or
/// a second request with another look, returns the stored row unchanged.
pub(super) async fn first_customization(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    session: Hash,
    character: Option<i64>,
    text: &str,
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
    // A new explorer chooses its identity with its starters, in `onboard`.
    if state.as_deref() == Some("required") {
        return Ok(Reply::Denied);
    }
    let Some(recipe) = chosen(binding, text) else {
        return Ok(Reply::Denied);
    };
    if stored(tx, binding, character).await?.is_none() {
        record(tx, character, &recipe, "first_customization").await?;
    }
    status(tx, binding, session, Some(character)).await
}
