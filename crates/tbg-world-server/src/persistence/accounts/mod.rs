//! Atomic account enrollment, password verification proofs and game-session ownership.

mod enroll;
mod identity;
mod onboarding;
mod profile;
#[cfg(test)]
mod profile_tests;
mod sessions;

pub(crate) use identity::StoredIdentity;
pub(in crate::persistence) use identity::stored as stored_identity;
pub(crate) use onboarding::{Choice, Onboarding};

use super::{StorageError, commit_failure, schema::CatalogBinding};
use serde::Deserialize;
use std::sync::LazyLock;
use tbg_world_core::PlayerIdentity;
use tokio_postgres::{Client, Row, Transaction};

type Hash = [u8; 32];
#[derive(Deserialize)]
struct Roster {
    appearances: Vec<Appearance>,
}
#[derive(serde::Serialize, Deserialize)]
pub(crate) struct Appearance {
    id: String,
    name: std::collections::BTreeMap<String, String>,
    description: std::collections::BTreeMap<String, String>,
}
static ROSTER: LazyLock<Option<Roster>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../../content/appearances.json")).ok()
});

pub(crate) fn portal_roster() -> &'static [Appearance] {
    ROSTER
        .as_ref()
        .map_or(&[], |roster| roster.appearances.as_slice())
}

pub(crate) fn appearance_id(ordinal: u8) -> Option<&'static str> {
    Some(
        ROSTER
            .as_ref()?
            .appearances
            .get(usize::from(ordinal))?
            .id
            .as_str(),
    )
}

pub(crate) fn appearance_index(id: &str) -> Option<u8> {
    ROSTER
        .as_ref()?
        .appearances
        .iter()
        .position(|row| row.id == id)?
        .try_into()
        .ok()
}

pub(crate) enum Request {
    Register {
        appearance: String,
        email: String,
        phc: String,
        proof: Hash,
        identity: Option<PlayerIdentity>,
    },
    PendingHash(Hash),
    Verify {
        proof: Hash,
        phc: String,
    },
    /// Confirm a registration from its emailed link, with the password chosen at sign-up.
    Confirm {
        proof: Hash,
    },
    Forgot {
        email: String,
        proof: Hash,
    },
    Reset {
        proof: Hash,
        phc: String,
    },
    LoginHash(String),
    Login {
        email: String,
        phc: String,
        session: Hash,
    },
    KeyRegister {
        appearance: String,
        key: Hash,
        session: Hash,
        identity: Option<PlayerIdentity>,
    },
    KeyLogin {
        key: Hash,
        session: Hash,
    },
    GetIdentity {
        session: Hash,
        character: Option<i64>,
    },
    SetIdentity {
        session: Hash,
        character: Option<i64>,
        identity: PlayerIdentity,
    },
    Appearance {
        session: Hash,
        character: i64,
        appearance: String,
    },
    KeyRotate {
        session: Hash,
        key: Hash,
    },
    KeyRevoke(Hash),
    Logout(Hash),
    /// ADR-0035: whether the explorer must still choose, and its receipt once it has.
    Onboarding {
        session: Hash,
        character: Option<i64>,
    },
    Onboard {
        session: Hash,
        character: Option<i64>,
        choice: Choice,
    },
    /// ADR-0047: an existing explorer's one first customization (96 lowercase hex digits).
    Identity {
        session: Hash,
        character: Option<i64>,
        identity: String,
    },
}
pub(crate) enum Reply {
    Done,
    Denied,
    PlayerIdTaken,
    Identity {
        identity: Option<PlayerIdentity>,
        character: i64,
        revision: u64,
    },
    Mail(bool),
    Password(Option<String>),
    SignedIn {
        character: i64,
        appearance: String,
        /// ADR-0047: the explorer has a permanent recipe; the legacy preset no longer applies.
        custom_look: bool,
        previous: Option<Hash>,
    },
    Revoked(Option<Hash>),
    Onboarding(Onboarding),
}
pub(super) async fn perform(
    client: &mut Client,
    binding: &CatalogBinding,
    request: Request,
) -> Result<Reply, StorageError> {
    let tx = client.transaction().await.map_err(db)?;
    let reply = match request {
        Request::Register {
            email,
            phc,
            proof,
            appearance,
            identity,
        } => enroll::register(&tx, &email, &phc, proof, &appearance, identity.as_ref()).await?,
        Request::PendingHash(proof) => enroll::pending(&tx, proof).await?,
        Request::Verify { proof, phc } => enroll::verify(&tx, binding, proof, &phc).await?,
        Request::Confirm { proof } => enroll::confirm(&tx, binding, proof).await?,
        Request::Forgot { email, proof } => enroll::forgot(&tx, &email, proof).await?,
        Request::Reset { proof, phc } => enroll::reset(&tx, proof, &phc).await?,
        Request::KeyRegister {
            key,
            session,
            appearance,
            identity,
        } => enroll::key(&tx, binding, key, session, &appearance, identity.as_ref()).await?,
        Request::GetIdentity { session, character } => {
            profile::read(&tx, session, character).await?
        }
        Request::SetIdentity {
            session,
            character,
            identity,
        } => profile::set(&tx, session, character, identity).await?,
        Request::Onboarding { session, character } => {
            onboarding::status(&tx, binding, session, character).await?
        }
        Request::Onboard {
            session,
            character,
            choice,
        } => onboarding::complete(&tx, binding, session, character, choice).await?,
        Request::Identity {
            session,
            character,
            identity,
        } => identity::first_customization(&tx, binding, session, character, &identity).await?,
        operation => sessions::apply(&tx, operation).await?,
    };
    // Roll back all side effects of a rejected operation, including a provisional character.
    if matches!(reply, Reply::Denied | Reply::PlayerIdTaken) {
        tx.rollback().await.map_err(db)?;
    } else {
        tx.commit().await.map_err(commit_failure)?;
    }
    Ok(reply)
}
fn db(_: tokio_postgres::Error) -> StorageError {
    StorageError::Unavailable
}
fn previous(row: &Row) -> Result<Option<Hash>, StorageError> {
    row.try_get::<_, Option<&[u8]>>("session_digest")
        .map_err(db)?
        .map(|value| value.try_into().map_err(|_| StorageError::Incompatible))
        .transpose()
}
pub(in crate::persistence) async fn create_character(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
) -> Result<i64, StorageError> {
    let row = tx
        .query_one(
            "INSERT INTO tbg_origins.characters (world_id,mount_content_id)
        VALUES (1,$1) RETURNING character_id",
            &[&binding.mount_key],
        )
        .await
        .map_err(db)?;
    let id: i64 = row.try_get(0).map_err(db)?;
    let character = u64::try_from(id)
        .ok()
        .and_then(tbg_world_core::CharacterId::new)
        .ok_or(StorageError::Incompatible)?;
    // ADR-0067 C-E01: only accounts created from now on start in the beginners' city with the
    // campaign pending; existing explorers are never moved or re-onboarded.
    let (region, position) = binding
        .beginners_spawn_for(character)
        .unwrap_or((1, binding.capital_spawn_for(character)));
    super::identity::initialize_character_in(tx, id, region, position).await?;
    super::chronicles::open_campaign(tx, id).await?;
    onboarding::open(tx, binding, id).await?;
    Ok(id)
}

pub(super) async fn reserve_key(
    tx: &Transaction<'_>,
    id: i64,
    hash: Hash,
) -> Result<bool, StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.preview_key_history(key_digest,character_id)
        VALUES ($1,$2) ON CONFLICT(key_digest) DO NOTHING",
        &[&&hash[..], &id],
    )
    .await
    .map(|n| n == 1)
    .map_err(db)
}
