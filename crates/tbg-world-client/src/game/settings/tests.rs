//! Unit tests for settings JSON roundtrip, corrupt input recovery, and volume clamping.

use super::SettingsState;
use crate::game::i18n::LanguagePreference;

#[test]
fn settings_json_roundtrip_preserves_preferences_and_resets_transient_flags() {
    let original = SettingsState {
        language: LanguagePreference::PtBr,
        appearance: "relic_scout".into(),
        detail: super::quality::Detail::Ultra,
        detail_auto: Some(false),
        auto_adapter: "NVIDIA GeForce RTX 4060 Laptop GPU".into(),
        recommended_detail: super::quality::Detail::Low,
        passage_energy: false,
        camera: crate::game::camera_mode::CameraPreferences {
            mode: crate::game::camera_mode::CameraMode::FirstPerson,
            horizontal_fov_deg: 93.,
            ..Default::default()
        },
        camera_control: 5,
        section: super::panel::Section::Audio,
        map_button: super::MapButton::Right,
        master_volume: 0.5,
        ambient_volume: 0.4,
        sfx_volume: 0.8,
        voice_volume: 0.7,
        dialogue_volume: 0.3,
        dialogue_captions: false,
        muted: true,
        periodic_barks: false,
        open: true,
        locale_changed_seq: 9,
        chronicles: crate::game::chronicles::ChroniclePrefs {
            journal_key: crate::game::chronicles::HotKey::X,
            ..Default::default()
        },
    };
    let json = serde_json::to_string(&original).expect("serialize settings");
    let loaded = SettingsState::from_json_str(&json);
    assert_eq!(loaded.language, LanguagePreference::PtBr);
    assert_eq!(loaded.map_button, super::MapButton::Right);
    assert_eq!(loaded.appearance, "relic_scout");
    assert_eq!(loaded.detail, super::quality::Detail::Ultra);
    assert_eq!(loaded.detail_auto, Some(false));
    assert_eq!(loaded.auto_adapter, "NVIDIA GeForce RTX 4060 Laptop GPU");
    assert_eq!(
        loaded.chronicles.journal_key,
        crate::game::chronicles::HotKey::X
    );
    assert!((loaded.master_volume - 0.5).abs() < 1e-6);
    assert!((loaded.ambient_volume - 0.4).abs() < 1e-6);
    assert!((loaded.dialogue_volume - 0.3).abs() < 1e-6);
    assert!(!loaded.dialogue_captions);
    assert!(loaded.muted);
    assert!(!loaded.periodic_barks);
    assert!(!loaded.passage_energy);
    assert_eq!(
        loaded.camera.mode,
        crate::game::camera_mode::CameraMode::FirstPerson
    );
    assert_eq!(loaded.camera.horizontal_fov_deg, 93.);
    assert_eq!(loaded.camera_control, 0);
    assert_eq!(loaded.section, super::panel::Section::Graphics);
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

#[test]
fn low_and_medium_thin_every_kind_of_walk_through_cover_but_no_shadow_caster() {
    // ENV16: Medium keeps about three quarters of the walk-through cover and Low half; props
    // that cast shadows (trees, sheltered plants) and ranges without an end are never thinned.
    use super::quality::{Detail, dress};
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

#[test]
fn files_from_older_clients_keep_a_chosen_profile_and_automate_the_default() {
    use super::quality::Detail;
    // Older clients stored `High` as the default, so only that value is handed to the hardware.
    let chosen = SettingsState::from_json_str(r#"{"detail":"Low"}"#);
    assert_eq!(
        (chosen.detail, chosen.follows_hardware()),
        (Detail::Low, false)
    );
    let default = SettingsState::from_json_str(r#"{"detail":"High"}"#);
    assert!(default.follows_hardware());
    let pinned = SettingsState::from_json_str(r#"{"detail":"High","detail_auto":false}"#);
    assert_eq!(
        (pinned.detail, pinned.follows_hardware()),
        (Detail::High, false)
    );
    assert!(SettingsState::from_json_str("{").follows_hardware());
}

#[test]
fn the_graphics_cards_pin_a_profile_and_automatic_returns_to_the_hardware() {
    use super::quality::Detail;
    let mut settings = SettingsState {
        detail: Detail::High,
        recommended_detail: Detail::Medium,
        ..Default::default()
    };
    let mut seen = Vec::new();
    for detail in [Detail::Low, Detail::Medium, Detail::High, Detail::Ultra] {
        settings.choose_detail(detail);
        seen.push((settings.follows_hardware(), settings.detail));
    }
    settings.follow_hardware();
    seen.push((settings.follows_hardware(), settings.detail));
    assert_eq!(
        seen,
        [
            (false, Detail::Low),
            (false, Detail::Medium),
            (false, Detail::High),
            (false, Detail::Ultra),
            (true, Detail::Medium),
        ]
    );
}

#[test]
fn high_keeps_the_reference_render_budget() {
    use super::graphics::{Antialiasing, ContactShade};
    use super::quality::Detail;
    // High is the reference look: the values the world camera used before render budgets.
    let high = Detail::High.budget();
    assert_eq!(high.render_scale, 1.0);
    assert_eq!(high.antialiasing, Antialiasing::Temporal);
    assert_eq!(high.contact_shade, ContactShade::Medium);
    assert_eq!(high.sun_shadow_map, 2048);
    assert!(high.light_shadows);
    let low = Detail::Low.budget();
    assert!(low.render_scale < 1.0 && low.antialiasing == Antialiasing::Fxaa);
    assert!(Detail::Ultra.budget().sun_shadow_map > high.sun_shadow_map);
}
