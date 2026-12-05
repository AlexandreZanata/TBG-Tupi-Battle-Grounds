//! Validate and canonicalize account requests before spending database or Argon2 capacity.

use super::Failure;
use crate::persistence::credential_digest;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tbg_world_core::{PlayerIdentity, PlayerIdentityError};
pub(super) type Hash = [u8; 32];

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Form {
    Register {
        #[serde(default = "default_appearance")]
        appearance: String,
        email: String,
        password: String,
        display_name: Option<String>,
        player_id: Option<String>,
    },
    Verify {
        token: String,
        password: String,
    },
    /// The emailed link alone confirms a registration: owning the mailbox is the proof, and
    /// the password chosen at registration becomes the account's.
    Confirm {
        token: String,
    },
    Forgot {
        email: String,
    },
    Reset {
        token: String,
        password: String,
    },
    Login {
        email: String,
        password: String,
    },
    KeyRegister {
        #[serde(default = "default_appearance")]
        appearance: String,
        key: String,
        display_name: Option<String>,
        player_id: Option<String>,
    },
    KeyLogin {
        key: String,
    },
    KeyRotate {
        session: String,
        key: String,
    },
    KeyRevoke {
        session: String,
    },
    CheckSession {
        session: String,
    },
    GetIdentity {
        session: String,
        character: Option<String>,
    },
    SetIdentity {
        session: String,
        character: Option<String>,
        display_name: String,
        player_id: String,
    },
    Logout {
        session: String,
    },
    Appearance {
        session: String,
        character: String,
        appearance: String,
    },
    /// ADR-0035: read the onboarding state and receipt.
    Onboarding {
        session: String,
        #[serde(default)]
        character: Option<String>,
    },
    /// ADR-0035: confirm the permanent human, starter dinosaur and starter weapon; ADR-0047:
    /// with the creator's recipe when the launcher has one.
    Onboard {
        session: String,
        #[serde(default)]
        character: Option<String>,
        appearance: String,
        mount: String,
        weapon: String,
        #[serde(default)]
        identity: Option<String>,
    },
    /// ADR-0047: an existing explorer's one first customization.
    Identity {
        session: String,
        #[serde(default)]
        character: Option<String>,
        identity: String,
    },
}
fn default_appearance() -> String {
    "human_base".into()
}

impl Form {
    pub(super) fn validate(&mut self) -> Result<Hash, Failure> {
        if let Self::Register { appearance, .. } | Self::KeyRegister { appearance, .. } = self {
            crate::persistence::accounts::appearance_index(appearance).ok_or(Failure::Invalid)?;
        }
        match self {
            Self::Login { email, password }
            | Self::Register {
                email, password, ..
            } => {
                validate_password(password)?;
                canonical_email(email)
            }
            Self::Forgot { email } => canonical_email(email),
            Self::Confirm { token } => proof(token),
            Self::Verify { token, password } | Self::Reset { token, password } => {
                validate_password(password)?;
                proof(token)
            }
            Self::KeyRegister { key, .. } | Self::KeyLogin { key } => key_hash(key),
            Self::KeyRotate { session, key } => {
                key_hash(key)?;
                session_hash(session)
            }
            Self::Appearance {
                session,
                character,
                appearance,
            } => {
                character
                    .parse::<i64>()
                    .ok()
                    .filter(|id| *id > 0)
                    .ok_or(Failure::Invalid)?;
                crate::persistence::accounts::appearance_index(appearance)
                    .ok_or(Failure::Invalid)?;
                session_hash(session)
            }
            Self::Onboarding { session, character }
            | Self::GetIdentity { session, character }
            | Self::SetIdentity {
                session, character, ..
            } => {
                character.as_deref().map(positive_id).transpose()?;
                session_hash(session)
            }
            Self::Onboard {
                session,
                character,
                appearance,
                mount,
                weapon,
                identity,
            } => {
                character.as_deref().map(positive_id).transpose()?;
                crate::persistence::accounts::appearance_index(appearance)
                    .ok_or(Failure::Invalid)?;
                if !catalog_key(mount)
                    || !catalog_key(weapon)
                    || identity.as_deref().is_some_and(|text| !recipe_hex(text))
                {
                    return Err(Failure::Invalid);
                }
                session_hash(session)
            }
            Self::Identity {
                session,
                character,
                identity,
            } => {
                character.as_deref().map(positive_id).transpose()?;
                if !recipe_hex(identity) {
                    return Err(Failure::Invalid);
                }
                session_hash(session)
            }
            Self::CheckSession { session }
            | Self::KeyRevoke { session }
            | Self::Logout { session } => session_hash(session),
        }
    }
}

pub(super) fn registration_identity(
    display_name: Option<&str>,
    player_id: Option<&str>,
) -> Result<Option<PlayerIdentity>, Failure> {
    match (display_name, player_id) {
        (None, None) => Ok(None),
        (Some(name), Some(id)) => player_identity(name, id).map(Some),
        (None, Some(_)) => Err(Failure::Identity(PlayerIdentityError::DisplayName)),
        (Some(_), None) => Err(Failure::Identity(PlayerIdentityError::PlayerId)),
    }
}

pub(super) fn player_identity(name: &str, id: &str) -> Result<PlayerIdentity, Failure> {
    PlayerIdentity::new(name, id).map_err(Failure::Identity)
}
fn validate_password(password: &str) -> Result<(), Failure> {
    (password.chars().count() >= 12 && password.len() <= 128 && !password.contains('\0'))
        .then_some(())
        .ok_or(Failure::Invalid)
}
fn canonical_email(email: &mut String) -> Result<Hash, Failure> {
    let value = email.trim();
    let (local, domain) = value.split_once('@').ok_or(Failure::Invalid)?;
    let local_ok = !local.is_empty()
        && local.len() <= 64
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && local
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".!#$%&'*+-/=?^_`{|}~".contains(&b));
    let domain_ok = domain.contains('.')
        && domain.split('.').all(|s| {
            !s.is_empty()
                && s.len() <= 63
                && !s.starts_with('-')
                && !s.ends_with('-')
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        });
    if value.len() > 254 || !local_ok || !domain_ok {
        return Err(Failure::Invalid);
    }
    *email = value.to_ascii_lowercase();
    Ok(digest(b"email", email.as_bytes()))
}
pub(super) fn digest(label: &[u8], value: &[u8]) -> Hash {
    let mut hash = Sha256::new();
    hash.update(b"TBG-ORIGINS-ACCOUNT-v1\0");
    hash.update(label);
    hash.update([0]);
    hash.update(value);
    hash.finalize().into()
}
pub(super) fn key_hash(value: &str) -> Result<Hash, Failure> {
    Ok(digest(b"key", &decode(value)?))
}
pub(super) fn proof(value: &str) -> Result<Hash, Failure> {
    Ok(digest(b"proof", &decode(value)?))
}
pub(super) fn session_hash(value: &str) -> Result<Hash, Failure> {
    Ok(credential_digest(&decode(value)?))
}
pub(super) fn decode(value: &str) -> Result<Hash, Failure> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(Failure::Invalid);
    }
    let mut bytes = [0; 32];
    for (out, pair) in bytes.iter_mut().zip(value.as_bytes().chunks_exact(2)) {
        *out = (nibble(pair[0]) << 4) | nibble(pair[1]);
    }
    Ok(bytes)
}
fn nibble(b: u8) -> u8 {
    if b <= b'9' { b - b'0' } else { b - b'a' + 10 }
}
pub(super) fn fresh() -> Result<String, Failure> {
    let mut random = [0u8; 32];
    getrandom::fill(&mut random).map_err(|_| Failure::Unavailable)?;
    use std::fmt::Write;
    let mut value = String::with_capacity(64);
    for b in random {
        write!(&mut value, "{b:02x}").map_err(|_| Failure::Unavailable)?;
    }
    Ok(value)
}

fn positive_id(character: &str) -> Result<i64, Failure> {
    character
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or(Failure::Invalid)
}

/// ADR-0047: a recipe is exactly 96 lowercase hex digits; the catalog check happens with the
/// stored catalog binding, inside the account transaction.
fn recipe_hex(text: &str) -> bool {
    text.len() == 2 * tbg_world_core::APPEARANCE_BYTES
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Catalog keys are short lowercase identifiers; the server resolves them itself.
fn catalog_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}
