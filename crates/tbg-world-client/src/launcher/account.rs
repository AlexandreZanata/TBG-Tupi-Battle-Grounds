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

pub(super) fn save(destination: &Path, value: &str) -> std::io::Result<()> {
    let invalid = || std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid session");
    if !valid_token(value) {
        return Err(invalid());
    }
    let dir = destination.parent().ok_or_else(invalid)?;
    fs::create_dir_all(dir)?;
    let mut opts = fs::OpenOptions::new();
    opts.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let temp = destination.with_extension(format!("{}.tmp", &fresh_key()?[..16]));
    let mut output = opts.open(&temp)?;
    let stored = writeln!(output, "{value}").and_then(|_| output.sync_all());
    drop(output);
    let stored = stored.and_then(|_| fs::rename(&temp, destination));
    if stored.is_err() {
        let _ = fs::remove_file(&temp);
    }
    stored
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
