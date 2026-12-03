//! Unit tests for settings JSON roundtrip, corrupt input recovery, and volume clamping.

use super::SettingsState;
use crate::game::i18n::LanguagePreference;

#[test]
fn settings_json_roundtrip_preserves_preferences_and_resets_transient_flags() {
    let original = SettingsState {
        language: LanguagePreference::PtBr,
        appearance: "relic_scout".into(),
        detail: super::quality::Detail::Ultra,
        passage_energy: false,
        camera: crate::game::camera_mode::CameraPreferences {
            mode: crate::game::camera_mode::CameraMode::FirstPerson,
            horizontal_fov_deg: 93.,
            ..Default::default()
        },
        camera_control: 5,
        map_button: super::MapButton::Right,
        master_volume: 0.5,
        ambient_volume: 0.4,
        sfx_volume: 0.8,
        voice_volume: 0.7,
        muted: true,
        periodic_barks: false,
        open: true,
        locale_changed_seq: 9,
    };
    let json = serde_json::to_string(&original).expect("serialize settings");
    let loaded = SettingsState::from_json_str(&json);
    assert_eq!(loaded.language, LanguagePreference::PtBr);
    assert_eq!(loaded.map_button, super::MapButton::Right);
    assert_eq!(loaded.appearance, "relic_scout");
    assert_eq!(loaded.detail, super::quality::Detail::Ultra);
    assert!((loaded.master_volume - 0.5).abs() < 1e-6);
    assert!((loaded.ambient_volume - 0.4).abs() < 1e-6);
    assert!(loaded.muted);
    assert!(!loaded.periodic_barks);
    assert!(!loaded.passage_energy);
    assert_eq!(
        loaded.camera.mode,
        crate::game::camera_mode::CameraMode::FirstPerson
    );
    assert_eq!(loaded.camera.horizontal_fov_deg, 93.);
    assert_eq!(loaded.camera_control, 0);
    assert!(!loaded.open);
    assert_eq!(loaded.locale_changed_seq, 0);
}

#[test]
fn corrupt_json_falls_back_to_defaults_and_out_of_range_volumes_clamp() {
    let fallback = SettingsState::from_json_str("{not-valid-json");
    assert_eq!(fallback, SettingsState::default());

    let extreme = SettingsState::from_json_str(
        r#"{"master_volume": 4.2, "ambient_volume": -1.5, "sfx_volume": 0.6}"#,
    );
    assert_eq!(extreme.master_volume, 1.0);
    assert_eq!(extreme.ambient_volume, 0.0);
    assert!((extreme.sfx_volume - 0.6).abs() < 1e-6);
}
