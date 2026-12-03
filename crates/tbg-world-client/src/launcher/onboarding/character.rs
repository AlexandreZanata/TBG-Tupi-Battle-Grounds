//! The signed-in character id, kept beside the session token so a saved session can check onboarding.

use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

fn path(token_file: &Path) -> PathBuf {
    token_file.with_extension("character")
}

/// A positive decimal character id, as the account service sends and expects it.
pub(in crate::launcher) fn valid(id: &str) -> bool {
    (1..=19).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_digit())
        && id.parse::<i64>().is_ok_and(|value| value > 0)
}

pub(in crate::launcher) fn read(token_file: &Path) -> Option<String> {
    let mut text = String::new();
    fs::File::open(path(token_file))
        .ok()?
        .take(22)
        .read_to_string(&mut text)
        .ok()?;
    let id = text.trim();
    valid(id).then(|| id.to_owned())
}

pub(in crate::launcher) fn save(token_file: &Path, id: &str) -> io::Result<()> {
    if !valid(id) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid id"));
    }
    let target = path(token_file);
    let temp = target.with_extension("character.tmp");
    let stored = fs::write(&temp, format!("{id}\n")).and_then(|_| fs::rename(&temp, &target));
    if stored.is_err() {
        let _ = fs::remove_file(&temp);
    }
    stored
}

/// Forget the id whenever the session changes hands (sign-out, expiry, an imported token).
pub(in crate::launcher) fn forget(token_file: &Path) {
    // A leftover id is harmless: the next sign-in rewrites it, and a mismatch is refused by
    // the server, which then asks the player to sign in again.
    let _ = fs::remove_file(path(token_file));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_id_survives_a_restart_and_rejects_foreign_values() {
        let dir = std::env::temp_dir().join(format!("tbg-onboarding-char-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let token = dir.join("credential.token");
        save(&token, "1042").unwrap();
        assert_eq!(read(&token).as_deref(), Some("1042"));
        assert!(save(&token, "-3").is_err() && save(&token, "0").is_err());
        forget(&token);
        assert!(read(&token).is_none());
        assert!(!valid("12a") && !valid("99999999999999999999"));
        fs::remove_dir_all(dir).unwrap();
    }
}
