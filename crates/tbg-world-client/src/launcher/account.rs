//! Import a short-lived game session dropped on the native launcher.

use crate::game::{i18n::Locale, parse_credential};

use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::Command,
};

pub(super) fn wording(
    locale: Locale,
    english: &'static str,
    portuguese: &'static str,
) -> &'static str {
    match locale {
        Locale::PtBr => portuguese,
        Locale::EnUs => english,
    }
}

pub(super) fn open(endpoint: &str) -> bool {
    let Some(origin) = super::api::origin(endpoint) else {
        return false;
    };
    open_url(&format!("{origin}/account/"))
}

pub(super) fn open_url(url: &str) -> bool {
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut cmd = Command::new("rundll32");
        cmd.arg("url.dll,FileProtocolHandler");
        cmd
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = Command::new("xdg-open");
    cmd.arg(url).spawn().is_ok()
}

pub(super) fn valid_token(value: &str) -> bool {
    value.len() == 64 && parse_credential(value).is_some()
}

pub(super) fn read(path: &Path) -> Option<String> {
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(67)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() <= 66 && valid_token(text.trim())).then(|| text.trim().to_ascii_lowercase())
}

pub(super) fn fresh_key() -> std::io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| std::io::Error::other("random source unavailable"))?;
    use std::fmt::Write as _;
    let mut value = String::with_capacity(64);
    for byte in bytes {
        let _ = write!(value, "{byte:02x}");
    }
    Ok(value)
}

pub(super) fn import(source: &Path, destination: &Path) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    let invalid = || Error::new(ErrorKind::InvalidData, "invalid session file");
    if source.extension().and_then(|ext| ext.to_str()) != Some("token") {
        return Err(invalid());
    }
    let input = fs::File::open(source)?;
    let metadata = input.metadata()?;
    if !metadata.is_file() || metadata.len() > 66 {
        return Err(invalid());
    }
    let mut text = String::new();
    input.take(67).read_to_string(&mut text)?;
    let value = text.trim();
    if parse_credential(value).is_none() {
        return Err(invalid());
    }
    save(destination, value)
}

/// Store the session privately: a new file beside the old one, then an atomic replace. If the
/// replace keeps failing, the session is written in place so signing in still works; the
/// failure is logged with the operating system's reason.
pub(super) fn save(destination: &Path, value: &str) -> std::io::Result<()> {
    let invalid = || std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid session");
    if !valid_token(value) {
        return Err(invalid());
    }
    let dir = destination.parent().ok_or_else(invalid)?;
    fs::create_dir_all(dir)?;
    make_writable(destination);
    // The process id is enough to keep two launchers apart; no random source is needed.
    let temp = destination.with_extension(format!("{}.tmp", std::process::id()));
    let atomic = write_private(&temp, value, true).and_then(|_| replace(&temp, destination));
    let Err(error) = atomic else {
        return Ok(());
    };
    let _ = fs::remove_file(&temp);
    bevy::log::warn!(
        "session file {} could not be replaced atomically: {error}",
        destination.display()
    );
    write_private(destination, value, false).inspect_err(|error| {
        bevy::log::error!(
            "session file {} could not be written: {error}",
            destination.display()
        );
    })
}

fn write_private(path: &Path, value: &str, fresh: bool) -> std::io::Result<()> {
    let mut opts = fs::OpenOptions::new();
    if fresh {
        opts.create_new(true);
    } else {
        opts.create(true).truncate(true);
    }
    opts.write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut output = opts.open(path)?;
    writeln!(output, "{value}").and_then(|_| output.sync_all())
}

/// Windows refuses to replace, truncate or delete a read-only file, which a copied profile, a
/// backup restore or a cautious player can leave behind. Elsewhere the mode is left alone: the
/// session file stays owner-only (0600).
pub(super) fn make_writable(path: &Path) {
    if !cfg!(windows) {
        return;
    }
    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    let mut permissions = metadata.permissions();
    if permissions.readonly() {
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        if let Err(error) = fs::set_permissions(path, permissions) {
            bevy::log::warn!("session file {} stays read-only: {error}", path.display());
        }
    }
}

/// Windows antivirus, backup and indexing services often open a file they just saw being
/// written; replacing it then fails with access denied or a sharing violation for a moment.
fn replace(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut attempt = 0u32;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(error) if attempt < 8 && transient(&error) => {
                std::thread::sleep(std::time::Duration::from_millis(20 << attempt.min(4)));
                attempt += 1;
            }
            Err(error) => return Err(error),
        }
    }
}

fn transient(error: &std::io::Error) -> bool {
    // 5 access denied, 32 sharing violation, 33 lock violation (Windows).
    error.kind() == std::io::ErrorKind::PermissionDenied
        || matches!(error.raw_os_error(), Some(5 | 32 | 33))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_import_preserves_the_existing_session() {
        let dir = std::env::temp_dir().join(format!("tbg-account-import-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let incoming = dir.join("download.token");
        let saved = dir.join("credential.token");
        fs::write(&incoming, "a".repeat(64)).unwrap();
        import(&incoming, &saved).unwrap();
        fs::write(&incoming, "b".repeat(64)).unwrap();
        import(&incoming, &saved).unwrap();
        fs::write(&incoming, "bad input").unwrap();
        assert!(import(&incoming, &saved).is_err());
        assert_eq!(fs::read_to_string(&saved).unwrap().trim(), "b".repeat(64));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&saved).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
