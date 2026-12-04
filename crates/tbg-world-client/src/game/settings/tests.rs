//! Unit tests for settings JSON roundtrip, corrupt input recovery, and volume clamping.

use super::SettingsState;
use crate::game::i18n::LanguagePreference;

#[test]
fn settings_json_roundtrip_preserves_preferences_and_resets_transient_flags() {
    let original = SettingsState {
        language: LanguagePreference::PtBr,
        appearance: "relic_scout".into(),
        detail: super::graphics::Detail::ExtraHigh,
        display: Default::default(),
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
        window_trial: None,
        locale_changed_seq: 9,
    };
    let json = serde_json::to_string(&original).expect("serialize settings");
    let loaded = SettingsState::from_json_str(&json);
    assert_eq!(loaded.language, LanguagePreference::PtBr);
    assert_eq!(loaded.map_button, super::MapButton::Right);
    assert_eq!(loaded.appearance, "relic_scout");
    assert_eq!(loaded.detail, super::graphics::Detail::ExtraHigh);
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
fn legacy_ultra_migrates_without_resetting_other_persisted_preferences() {
    let json = r#"{
        "detail": "Ultra",
        "language": "PtBr",
        "appearance": "relic_scout",
        "camera": {"horizontal_fov_deg": 93},
        "master_volume": 0.5,
        "passage_energy": false
    }"#;
    let loaded = SettingsState::from_json_str(json);
    assert_eq!(loaded.detail, super::graphics::Detail::ExtraHigh);
    assert_eq!(loaded.language, LanguagePreference::PtBr);
    assert_eq!(loaded.appearance, "relic_scout");
    assert_eq!(loaded.camera.horizontal_fov_deg, 93.0);
    assert_eq!(loaded.master_volume, 0.5);
    assert!(!loaded.passage_energy);
    assert_eq!(loaded.display, Default::default());
    let saved = serde_json::to_value(loaded).unwrap();
    assert_eq!(
        saved["detail"], "Ultra",
        "the previous client only knows this spelling"
    );
}

/// The previous client's shape: `Ultra` is the only top tier and unknown keys such as `display`
/// are ignored. Any parse failure makes it reset the whole file.
#[derive(serde::Deserialize)]
#[serde(default)]
struct PreviousClientSettings {
    detail: PreviousDetail,
    language: LanguagePreference,
    master_volume: f32,
    passage_energy: bool,
}

impl Default for PreviousClientSettings {
    fn default() -> Self {
        Self {
            detail: PreviousDetail::High,
            language: LanguagePreference::Auto,
            master_volume: 0.85,
            passage_energy: true,
        }
    }
}

#[derive(Debug, PartialEq, serde::Deserialize)]
enum PreviousDetail {
    Low,
    Medium,
    High,
    Ultra,
}

#[test]
fn every_preset_can_be_read_back_by_the_previous_client_for_a_rollback() {
    for (preset, expected) in [
        (super::graphics::Detail::Low, PreviousDetail::Low),
        (super::graphics::Detail::Medium, PreviousDetail::Medium),
        (super::graphics::Detail::High, PreviousDetail::High),
        (super::graphics::Detail::ExtraHigh, PreviousDetail::Ultra),
    ] {
        let current = SettingsState {
            detail: preset,
            language: LanguagePreference::PtBr,
            master_volume: 0.3,
            passage_energy: false,
            ..SettingsState::default()
        };
        let json = serde_json::to_string_pretty(&current).unwrap();
        let previous: PreviousClientSettings =
            serde_json::from_str(&json).expect("the previous client must not reject the file");
        assert_eq!(previous.detail, expected);
        assert_eq!(previous.language, LanguagePreference::PtBr);
        assert!((previous.master_volume - 0.3).abs() < 1e-6);
        assert!(!previous.passage_energy);
        assert_eq!(SettingsState::from_json_str(&json).detail, preset);
    }
}

#[test]
fn the_new_spellings_still_load_after_the_rename() {
    for spelling in ["Ultra", "ExtraHigh", "Extra-High"] {
        let loaded = SettingsState::from_json_str(&format!(r#"{{"detail": "{spelling}"}}"#));
        assert_eq!(loaded.detail, super::graphics::Detail::ExtraHigh);
    }
}

#[test]
fn an_invalid_field_keeps_the_other_stored_preferences() {
    let loaded = SettingsState::from_json_str(
        r#"{
            "language": "PtBr",
            "appearance": "relic_scout",
            "detail": "Overdrive",
            "master_volume": "loud",
            "passage_energy": false,
            "muted": true,
            "display": {"fullscreen": true, "frame_limit": "Fps999", "vsync": "Off"},
            "camera": {"mode": "FirstPerson", "horizontal_fov_deg": "wide"}
        }"#,
    );
    assert_eq!(
        loaded.detail,
        super::graphics::Detail::High,
        "invalid preset falls back"
    );
    assert_eq!(loaded.master_volume, SettingsState::default().master_volume);
    assert_eq!(loaded.language, LanguagePreference::PtBr);
    assert_eq!(loaded.appearance, "relic_scout");
    assert!(!loaded.passage_energy);
    assert!(loaded.muted);
    assert!(
        loaded.display.fullscreen,
        "valid sibling of a bad display field survives"
    );
    assert_eq!(loaded.display.vsync, crate::display::Vsync::Off);
    assert_eq!(
        loaded.display.frame_limit,
        crate::display::FrameLimit::Unlimited
    );
    assert_eq!(
        loaded.camera.mode,
        crate::game::camera_mode::CameraMode::FirstPerson
    );
    assert_eq!(
        loaded.camera.horizontal_fov_deg,
        crate::game::camera_mode::CameraPreferences::default().horizontal_fov_deg
    );
}

#[test]
fn a_file_that_is_not_a_settings_object_falls_back_to_defaults() {
    for raw in ["[1, 2]", "42", "null", "", "{\"detail\": "] {
        assert_eq!(SettingsState::from_json_str(raw), SettingsState::default());
    }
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

#[test]
fn low_and_medium_thin_every_kind_of_walk_through_cover_but_no_shadow_caster() {
    // ENV16: Medium keeps about three quarters of the walk-through cover and Low half; props
    // that cast shadows (trees, sheltered plants) and ranges without an end are never thinned.
    use super::{graphics::Detail, quality::dress};
    use crate::scenery::statics::{Placement, PropPresentation};
    use bevy::prelude::Transform;
    let placements = |id: &str, shadows: bool| -> Vec<Placement> {
        (0..400)
            .map(|i| Placement {
                id: crate::assets::AssetId::parse(id).unwrap(),
                transform: Transform::from_xyz(i as f32 * 0.37, 0.0, (i % 23) as f32 * 1.9),
                presentation: PropPresentation {
                    shadows,
                    visible_until: Some(58.0),
                },
            })
            .collect()
    };
    for id in ["forest_fern_a", "forest_reed_a", "flora_cladophlebis_a"] {
        let kept = |detail| {
            let mut cover = placements(id, false);
            dress(detail, &mut cover);
            cover.len()
        };
        assert_eq!(kept(Detail::High), 400, "{id}");
        assert!((260..340).contains(&kept(Detail::Medium)), "{id}");
        assert!((160..240).contains(&kept(Detail::Low)), "{id}");
    }
    let mut sheltered = placements("flora_nilssonia_a", true);
    dress(Detail::Low, &mut sheltered);
    assert_eq!(sheltered.len(), 400);
    assert!(
        sheltered
            .iter()
            .all(|p| p.presentation.visible_until == Some(58.0 * 0.55))
    );
}
