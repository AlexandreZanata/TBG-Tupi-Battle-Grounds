//! Where the session logs live: beside the settings on Windows, in the XDG state directory on
//! Linux. `TBG_ORIGINS_LOG_DIR` moves them (capture rigs, support).

use std::{ffi::OsString, path::PathBuf};

pub(super) const LOG_DIR_ENV: &str = "TBG_ORIGINS_LOG_DIR";

/// The directory for this machine, if the environment names one.
pub fn log_dir() -> Option<PathBuf> {
    resolve(|name| std::env::var_os(name), cfg!(target_os = "windows"))
}

pub(super) fn resolve(var: impl Fn(&str) -> Option<OsString>, windows: bool) -> Option<PathBuf> {
    let set = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if let Some(dir) = set(LOG_DIR_ENV) {
        return Some(dir);
    }
    if windows && let Some(appdata) = set("APPDATA") {
        return Some(appdata.join("tbg-origins").join("logs"));
    }
    let state = set("XDG_STATE_HOME")
        .filter(|dir| dir.is_absolute())
        .or_else(|| set("HOME").map(|home| home.join(".local").join("state")))?;
    Some(state.join("tbg-origins").join("logs"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), OsString::from(v)))
            .collect();
        move |name| map.get(name).cloned()
    }

    #[test]
    fn windows_keeps_logs_beside_the_settings() {
        let dir = resolve(env(&[("APPDATA", r"C:\Users\p\AppData\Roaming")]), true).unwrap();
        assert_eq!(
            dir,
            PathBuf::from(r"C:\Users\p\AppData\Roaming")
                .join("tbg-origins")
                .join("logs")
        );
    }

    #[test]
    fn linux_uses_the_state_directory_then_home() {
        let state = resolve(env(&[("XDG_STATE_HOME", "/s"), ("HOME", "/h")]), false);
        assert_eq!(state, Some(PathBuf::from("/s/tbg-origins/logs")));
        // A relative XDG path is invalid by the specification and ignored.
        let home = resolve(env(&[("XDG_STATE_HOME", "rel"), ("HOME", "/h")]), false);
        assert_eq!(
            home,
            Some(PathBuf::from("/h/.local/state/tbg-origins/logs"))
        );
        assert_eq!(resolve(env(&[]), false), None);
    }

    #[test]
    fn the_override_wins_and_empty_values_are_unset() {
        let dir = resolve(env(&[(LOG_DIR_ENV, "/qa"), ("APPDATA", "/a")]), true);
        assert_eq!(dir, Some(PathBuf::from("/qa")));
        let dir = resolve(env(&[(LOG_DIR_ENV, ""), ("HOME", "/h")]), false);
        assert_eq!(dir, Some(PathBuf::from("/h/.local/state/tbg-origins/logs")));
    }
}
