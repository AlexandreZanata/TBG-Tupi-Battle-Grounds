//! English (US) localization table.

use super::TextKey;

pub(super) const fn str_for(key: TextKey) -> &'static str {
    match key {
        TextKey::GameTitle => "TBG Origins",
        TextKey::CompassForest => "Forest",
        TextKey::CompassOutpost => "Outpost",
        TextKey::StatusConnecting => "Connecting",
        TextKey::StatusAwaitingRegion => "Waiting for region",
        TextKey::StatusAwaitingBaseline => "Synchronizing",
        TextKey::StatusConnected => "Connected",
        TextKey::StatusRecovering => "Recovering view",
        TextKey::ClosePeerClosed => "Connection closed",
        TextKey::CloseSuperseded => "Another connection took over this character",
        TextKey::CloseCredentialExpired => "Development credential expired",
        TextKey::CloseDetached => "Character disconnected",
        TextKey::CloseDraining => "Server shutting down",
        TextKey::CloseTimedOut => "Connection timed out",
        TextKey::CloseVersionMismatch => "Client/server version mismatch",
        TextKey::CloseProtocol => "Invalid server message",
        TextKey::CloseBufferFull => "Connection queue full",
        TextKey::CloseUnavailable => "Server unavailable",
        TextKey::AlertReconnect => "Press R to reconnect",
        TextKey::AlertOutOfRange => "Target out of range",
        TextKey::AlertLoadingModels => "Loading 3D models...",
        TextKey::AlertRegistryFailed => "Asset registry unavailable",
        TextKey::AlertFallbackActive => "Warning: fallback model active",
        TextKey::AlertPassageUnavailable => "Passage unavailable",
        TextKey::AlertPassageAborted => "Passage interrupted",
        TextKey::AlertTravelingPrefix => "Traveling to",
        TextKey::DefeatedRespawning => "Defeated - Respawning...",
        TextKey::ReloadingSuffix => "Reloading",
        TextKey::RosterButton => "Character [J]",
        TextKey::HelpButton => "H",
        TextKey::SettingsButton => "O",
        TextKey::BagButtonKey => "B",
        TextKey::ControlsHelpBody => {
            "Controls\nWASD / Right Click: Move\nLeft Click: Target / Follow Player  |  Shift+Click: PvP\nSpace: Shoot  |  E: Bite\nF: Mount / Dismount\nB: Bag  |  1–6: Weapons\nM: Tactical map  |  G: Mount Stable  |  O: Settings\nTab / Shift+Tab: Menu focus  |  Enter: Choose\nF6: Auto-Farm focus\nF8: Motion Lab  |  F11: Fullscreen"
        }
        TextKey::TargetFallback => "Target",
        TextKey::FormJuvenile => "Juvenile",
        TextKey::FormAdult => "Adult",
        TextKey::FormAlpha => "Alpha",
        TextKey::FormElder => "Elder",
        TextKey::FormMax => "Max",
        TextKey::ProgressOnFoot => "On foot (mount waits)",
        TextKey::BagTitleHunter => "Hunter's Bag",
        TextKey::BagTitleExplorer => "Explorer's Pack",
        TextKey::BagSlotsSuffix => "slots",
        TextKey::BagEquippedHeader => "EQUIPPED WEAPON (1/1)",
        TextKey::BagWeaponsPrompt => "Bag Arsenal (click or 1–6 to equip)",
        TextKey::BagEmptySlot => "Empty",
        TextKey::BagDamageLabel => "Damage",
        TextKey::BagRangeLabel => "Range",
        TextKey::BagReloadLabel => "Reload",
        TextKey::StablePrompt => "[G] Mount Stable - Swap Dinosaur",
        TextKey::StableTitle => "MOUNT STABLE - OUTPOST PADDOCK",
        TextKey::StableSubtitle => {
            "Park your current mount in the paddock and pick any unlocked dinosaur for testing."
        }
        TextKey::StableCloseButton => "Close [G]",
        TextKey::StableRoleAgile => "Agile | Evolves",
        TextKey::StableRoleHeavy => "Heavy Brawler",
        TextKey::StableRoleTank => "Armored Tank",
        TextKey::StableSpeedPrefix => "Spd",
        TextKey::AutoFarmHeader => "AUTO FARM",
        TextKey::AutoFarmActivePrefix => "AUTO:",
        TextKey::SettingsTitle => "SETTINGS",
        TextKey::SettingsClose => "Close [Esc]",
        TextKey::SettingsLanguage => "Language / Idioma",
        TextKey::SettingsLangAuto => "Auto",
        TextKey::SettingsLangPt => "Português",
        TextKey::SettingsLangEn => "English",
        TextKey::SettingsMasterVolume => "Master Volume",
        TextKey::SettingsAmbientVolume => "Ambient Loop",
        TextKey::SettingsSfxVolume => "SFX & Creatures",
        TextKey::SettingsVoiceVolume => "Character Voices",
        TextKey::SettingsMuted => "Mute All",
        TextKey::SettingsPeriodicBarks => "Periodic Barks",
        TextKey::SettingsOn => "On",
        TextKey::SettingsOff => "Off",
        TextKey::SettingsSavedHint => "Saved automatically for future sessions.",
        TextKey::ExplorerPrefix => "Explorer",
        TextKey::ParkedMountPrefix => "Mount",
        TextKey::OnFootTag => "On foot",
        TextKey::FollowingHint => "Following · WASD / Esc to stop",
        TextKey::NearbyPlayersSuffix => "online nearby",
        TextKey::LauncherSubtitle => "Explorer Outpost · Ancestral Forest",
        TextKey::LauncherPlayOnline => "Enter world",
        TextKey::LauncherOfflineTraining => "Offline raptor training",
        TextKey::LauncherQuit => "Quit",
        TextKey::LauncherCredentialFound => "Game session found. Press Enter to play.",
        TextKey::LauncherNoCredential => {
            "Open Explorer account [A], download a game session and drop the file here."
        }
        TextKey::LauncherNeedCredentialToPlay => {
            "Download a game session from Explorer account [A] and drop it here."
        }
        TextKey::LauncherServerPrefix => "Server",
        TextKey::LauncherFailedStart => "Could not start the selected mode.",
    }
}
