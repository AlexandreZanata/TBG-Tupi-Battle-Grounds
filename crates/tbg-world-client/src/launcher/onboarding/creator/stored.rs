//! The signed-in explorer's stored look, cached beside the session token so a saved session
//! shows the player's real look on the main menu before any request. The account service
//! remains the authority: every onboarding or identity reply rewrites or removes this copy.

use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use tbg_world_core::CharacterAppearance;

use crate::{
    appearance::catalog::catalog,
    launcher::api::{Identity, IdentitySetup},
};

/// `<revision> <96 hex digits>` and a newline.
const MAX_BYTES: u64 = 120;

fn path(token_file: &Path) -> PathBuf {
    token_file.with_extension("identity")
}

/// A recorded look read back from disk; anything malformed or outside the catalog is ignored.
pub(in crate::launcher) fn read(token_file: &Path) -> Option<Identity> {
    let mut text = String::new();
    fs::File::open(path(token_file))
        .ok()?
        .take(MAX_BYTES)
        .read_to_string(&mut text)
        .ok()?;
    let (revision, recipe) = text.trim().split_once(' ')?;
    let revision = revision.parse::<u32>().ok().filter(|value| *value > 0)?;
    let recipe = CharacterAppearance::from_hex(recipe, &catalog().limits()).ok()?;
    Some(Identity {
        setup: IdentitySetup::Done,
        stored: Some((revision, recipe)),
    })
}

/// Mirrors a reply: keeps a recorded look, removes the copy when the account has none.
pub(in crate::launcher) fn remember(token_file: &Path, identity: &Identity) {
    // Losing the copy only delays the custom portrait until the next reply.
    let _ = match identity.stored {
        Some((revision, recipe)) => save(token_file, revision, &recipe),
        None => forget(token_file),
    };
}

fn save(token_file: &Path, revision: u32, recipe: &CharacterAppearance) -> io::Result<()> {
    let target = path(token_file);
    let temp = target.with_extension("identity.tmp");
    let line = format!("{revision} {}\n", recipe.to_hex());
    let stored = fs::write(&temp, line).and_then(|_| fs::rename(&temp, &target));
    if stored.is_err() {
        let _ = fs::remove_file(&temp);
    }
    stored
}

/// Forget the copy whenever the session changes hands (sign-out, expiry, an imported token).
pub(in crate::launcher) fn forget(token_file: &Path) -> io::Result<()> {
    match fs::remove_file(path(token_file)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0047_stored_look_survives_a_restart_and_rejects_foreign_values() {
        let dir = std::env::temp_dir().join(format!("tbg-identity-cache-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let token = dir.join("credential.token");
        let recipe = catalog().preset(4);
        let done = Identity {
            setup: IdentitySetup::Done,
            stored: Some((2, recipe)),
        };
        remember(&token, &done);
        assert_eq!(read(&token), Some(done));
        fs::write(path(&token), format!("0 {}\n", recipe.to_hex())).unwrap();
        assert_eq!(read(&token), None, "revisions start at 1");
        fs::write(path(&token), format!("1 {}\n", "f".repeat(96))).unwrap();
        assert_eq!(read(&token), None, "outside the catalog");
        let available = Identity {
            setup: IdentitySetup::Available,
            stored: None,
        };
        remember(&token, &available);
        assert!(!path(&token).exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
