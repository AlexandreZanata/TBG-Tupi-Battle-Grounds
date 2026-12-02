//! Import a short-lived game session dropped on the native launcher.

use super::{Feedback, LauncherOptions};
use crate::game::{i18n::Locale, parse_credential, settings::SettingsState};
use bevy::{prelude::*, window::FileDragAndDrop};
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
    let Some(origin) = endpoint.strip_suffix("/ws") else {
        return false;
    };
    let url = if let Some(public) = origin.strip_prefix("wss://") {
        format!("https://{public}/account/")
    } else if let Some(local) = origin
        .strip_prefix("ws://127.0.0.1:")
        .filter(|port| port.parse::<u16>().ok().is_some_and(|p| p > 0))
    {
        format!("http://127.0.0.1:{local}/account/")
    } else {
        return false;
    };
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

pub(super) fn dropped(
    mut drops: MessageReader<FileDragAndDrop>,
    options: Res<LauncherOptions>,
    settings: Res<SettingsState>,
    mut feedback: Single<&mut Text, With<Feedback>>,
) {
    for event in drops.read() {
        let FileDragAndDrop::DroppedFile { path_buf, .. } = event else {
            continue;
        };
        let locale = settings.active_locale();
        feedback.0 = if import(path_buf, &options.token_file).is_ok() {
            wording(
                locale,
                "Session loaded. Press Enter to enter the world.",
                "Sessão carregada. Pressione Enter para entrar no mundo.",
            )
        } else {
            wording(
                locale,
                "Choose the .token session downloaded from your account.",
                "Escolha o arquivo de sessão .token baixado da sua conta.",
            )
        }
        .to_owned();
    }
}

fn import(source: &Path, destination: &Path) -> std::io::Result<()> {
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
    let dir = destination.parent().ok_or_else(invalid)?;
    fs::create_dir_all(dir)?;
    let mut opts = fs::OpenOptions::new();
    opts.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let temp = destination.with_extension(format!("{}.tmp", std::process::id()));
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
        fs::write(&incoming, "bad input").unwrap();
        assert!(import(&incoming, &saved).is_err());
        assert_eq!(fs::read_to_string(&saved).unwrap().trim(), "a".repeat(64));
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
