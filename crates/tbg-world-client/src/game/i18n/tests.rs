//! Unit tests for locale tag detection and exhaustive bilingual text translations.

use super::{
    Locale, TextKey, bag_name, parse_locale_tag, short_species_label, stable_role, tr, weapon_name,
};

#[test]
fn locale_tag_parser_maps_portuguese_and_defaults_to_english() {
    assert_eq!(parse_locale_tag("pt_BR.UTF-8"), Locale::PtBr);
    assert_eq!(parse_locale_tag("pt-BR"), Locale::PtBr);
    assert_eq!(parse_locale_tag("pt-PT"), Locale::PtBr);
    assert_eq!(parse_locale_tag("PT"), Locale::PtBr);
    assert_eq!(parse_locale_tag("en_US.UTF-8"), Locale::EnUs);
    assert_eq!(parse_locale_tag("en-GB"), Locale::EnUs);
    assert_eq!(parse_locale_tag("C"), Locale::EnUs);
    assert_eq!(parse_locale_tag(""), Locale::EnUs);
}

#[test]
fn all_text_keys_are_non_empty_in_both_locales() {
    let all_keys = [
        TextKey::GameTitle,
        TextKey::RegionCapital,
        TextKey::RegionOuterForest,
        TextKey::CompassForest,
        TextKey::CompassOutpost,
        TextKey::StatusConnecting,
        TextKey::StatusAwaitingRegion,
        TextKey::StatusAwaitingBaseline,
        TextKey::StatusConnected,
        TextKey::StatusRecovering,
        TextKey::ClosePeerClosed,
        TextKey::CloseSuperseded,
        TextKey::CloseCredentialExpired,
        TextKey::CloseDetached,
        TextKey::CloseDraining,
        TextKey::CloseTimedOut,
        TextKey::CloseVersionMismatch,
        TextKey::CloseProtocol,
        TextKey::CloseBufferFull,
        TextKey::CloseUnavailable,
        TextKey::AlertReconnect,
        TextKey::AlertOutOfRange,
        TextKey::AlertLoadingModels,
        TextKey::AlertRegistryFailed,
        TextKey::AlertFallbackActive,
        TextKey::AlertPassageUnavailable,
        TextKey::AlertPassageAborted,
        TextKey::AlertTravelingPrefix,
        TextKey::DefeatedRespawning,
        TextKey::ReloadingSuffix,
        TextKey::HelpButton,
        TextKey::SettingsButton,
        TextKey::BagButtonKey,
        TextKey::ControlsHelpBody,
        TextKey::TargetFallback,
        TextKey::FormJuvenile,
        TextKey::FormAdult,
        TextKey::FormAlpha,
        TextKey::FormElder,
        TextKey::FormMax,
        TextKey::ProgressOnFoot,
        TextKey::BagTitleHunter,
        TextKey::BagTitleExplorer,
        TextKey::BagSlotsSuffix,
        TextKey::BagEquippedHeader,
        TextKey::BagWeaponsPrompt,
        TextKey::BagEmptySlot,
        TextKey::BagDamageLabel,
        TextKey::BagRangeLabel,
        TextKey::BagReloadLabel,
        TextKey::StablePrompt,
        TextKey::StableTitle,
        TextKey::StableSubtitle,
        TextKey::StableCloseButton,
        TextKey::StableRoleAgile,
        TextKey::StableRoleHeavy,
        TextKey::StableRoleTank,
        TextKey::StableSpeedPrefix,
        TextKey::AutoFarmHeader,
        TextKey::AutoFarmActivePrefix,
        TextKey::SettingsTitle,
        TextKey::SettingsClose,
        TextKey::SettingsLanguage,
        TextKey::SettingsLangAuto,
        TextKey::SettingsLangPt,
        TextKey::SettingsLangEn,
        TextKey::SettingsMasterVolume,
        TextKey::SettingsAmbientVolume,
        TextKey::SettingsSfxVolume,
        TextKey::SettingsVoiceVolume,
        TextKey::SettingsMuted,
        TextKey::SettingsPeriodicBarks,
        TextKey::SettingsOn,
        TextKey::SettingsOff,
        TextKey::SettingsSavedHint,
        TextKey::ExplorerPrefix,
        TextKey::ParkedMountPrefix,
        TextKey::OnFootTag,
        TextKey::FollowingHint,
        TextKey::NearbyPlayersSuffix,
        TextKey::LauncherSubtitle,
        TextKey::LauncherPlayOnline,
        TextKey::LauncherOfflineTraining,
        TextKey::LauncherQuit,
        TextKey::LauncherCredentialFound,
        TextKey::LauncherNoCredential,
        TextKey::LauncherNeedCredentialToPlay,
        TextKey::LauncherServerPrefix,
        TextKey::LauncherFailedStart,
    ];
    for key in all_keys {
        assert!(
            !tr(Locale::PtBr, key).trim().is_empty(),
            "{key:?} empty in pt-BR"
        );
        assert!(
            !tr(Locale::EnUs, key).trim().is_empty(),
            "{key:?} empty in en-US"
        );
    }
    assert_ne!(weapon_name(Locale::PtBr, 1), weapon_name(Locale::EnUs, 1));
    assert_ne!(bag_name(Locale::PtBr, 0), bag_name(Locale::EnUs, 0));
    assert_ne!(stable_role(Locale::PtBr, 0), stable_role(Locale::EnUs, 0));
    assert_ne!(
        short_species_label(Locale::PtBr, "capybara"),
        short_species_label(Locale::EnUs, "capybara")
    );
    assert_ne!(
        tr(Locale::PtBr, TextKey::ExplorerPrefix),
        tr(Locale::EnUs, TextKey::ExplorerPrefix)
    );
    assert_ne!(
        tr(Locale::PtBr, TextKey::FollowingHint),
        tr(Locale::EnUs, TextKey::FollowingHint)
    );
    assert_ne!(
        tr(Locale::PtBr, TextKey::NearbyPlayersSuffix),
        tr(Locale::EnUs, TextKey::NearbyPlayersSuffix)
    );
    assert_eq!(
        super::display_name(Locale::PtBr, "starter-mount"),
        "Raptor da Floresta"
    );
    assert_eq!(
        super::display_name(Locale::EnUs, "starter-mount"),
        "Forest Raptor"
    );
}
