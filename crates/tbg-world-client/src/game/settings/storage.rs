//! Cross-platform persistent JSON storage for player language and audio settings.

use super::SettingsState;

const SETTINGS_FILE: &str = "settings.json";
const STORAGE_KEY: &str = "tbg_origins_settings";

/// Load persisted settings cleanly from disk or `localStorage`, falling back to defaults.
pub fn load() -> SettingsState {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten())
            && let Ok(Some(json)) = storage.get_item(STORAGE_KEY)
        {
            return SettingsState::from_json_str(&json);
        }
        return SettingsState::default();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = STORAGE_KEY;
        let Some(path) = settings_path() else {
            return SettingsState::default();
        };
        let Ok(raw) = std::fs::read_to_string(path) else {
            return SettingsState::default();
        };
        SettingsState::from_json_str(&raw)
    }
}

// Test builds never touch the player's real settings file; they only count the requests.
#[cfg(test)]
thread_local!(pub(crate) static SAVE_REQUESTS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });

/// Persist player settings atomically on disk or cleanly into `localStorage`.
#[cfg_attr(test, allow(unreachable_code))]
pub fn save(settings: &SettingsState) {
    #[cfg(test)]
    {
        SAVE_REQUESTS.with(|count| count.set(count.get() + 1));
        let _ = settings;
        return;
    }
    let Ok(json) = serde_json::to_string_pretty(&*settings.for_storage()) else {
        return;
    };
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = storage.set_item(STORAGE_KEY, &json);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(path) = settings_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, format!("{json}\n")).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn settings_path() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return Some(
            std::path::PathBuf::from(appdata)
                .join("tbg-origins")
                .join(SETTINGS_FILE),
        );
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
        })?;
    Some(base.join("tbg-origins").join(SETTINGS_FILE))
}
