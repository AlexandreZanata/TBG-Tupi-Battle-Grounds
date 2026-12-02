//! Regression tests for Auto-Farm species radar, 28 m area picking, and toggle/cancel state.

use bevy::prelude::*;
use tbg_world_core::content::{Catalog, ContentId, DefinitionKind};
use tbg_world_protocol::EntityLife;

use super::{AutoFarmState, pick_next_target, scan_species};
use crate::game::{GameFrame, RenderEntity, sync::tests::fixture_catalog};

fn entity(id: u64, content_ref: u16, x_cm: f32, z_cm: f32, local: bool) -> RenderEntity {
    RenderEntity {
        id,
        generation: 1,
        content_ref,
        x_cm,
        z_cm,
        draw_x_cm: x_cm,
        draw_z_cm: z_cm,
        facing_radians: 0.0,
        local,
        hp: 100,
        max_hp: 100,
        life: EntityLife::Live,
        action: 0,
        weapon_id: 0,
        action_seq: 0,
    }
}

#[test]
fn radar_deduplicates_sorts_by_distance_and_picks_nearest_in_area() {
    let catalog: Catalog = fixture_catalog();
    let rider_ref = catalog
        .content_ref(ContentId {
            kind: DefinitionKind::Mount,
            key: "starter-mount",
        })
        .unwrap();
    let capy_ref = catalog
        .content_ref(ContentId {
            kind: DefinitionKind::Creature,
            key: "capybara",
        })
        .unwrap();
    let tox_ref = catalog
        .content_ref(ContentId {
            kind: DefinitionKind::Creature,
            key: "toxodon",
        })
        .unwrap();

    let mut dead_tox = entity(4, tox_ref, 300.0, 0.0, false);
    dead_tox.life = EntityLife::Defeated;

    let frame = GameFrame {
        entities: vec![
            entity(1, rider_ref, 0.0, 0.0, true),
            entity(2, capy_ref, 1200.0, 0.0, false),
            entity(3, capy_ref, 800.0, 0.0, false),
            dead_tox,
            entity(5, tox_ref, 1500.0, 0.0, false),
        ],
        ..default()
    };

    let scanned = scan_species(&frame, &catalog);
    assert_eq!(scanned.len(), 2);
    assert_eq!(scanned[0].key, "capybara");
    assert_eq!(scanned[0].count, 2);
    assert_eq!(scanned[0].nearest_entity, (3, 1));
    assert_eq!(scanned[1].key, "toxodon");
    assert_eq!(scanned[1].count, 1);

    let next = pick_next_target(&frame, &catalog, "capybara", Vec3::ZERO, 28.0);
    assert_eq!(next, Some((3, 1)));

    let out_of_area = pick_next_target(
        &frame,
        &catalog,
        "capybara",
        Vec3::new(50.0, 0.0, 0.0),
        10.0,
    );
    assert_eq!(out_of_area, None);
}

#[test]
fn autofarm_toggle_and_cancel_clear_state_cleanly() {
    let mut state = AutoFarmState::default();
    assert!(state.toggle("capybara", Vec3::new(1.0, 0.0, 2.0)));
    assert_eq!(state.active_species.as_deref(), Some("capybara"));
    assert_eq!(state.anchor, Some(Vec3::new(1.0, 0.0, 2.0)));

    assert!(!state.toggle("capybara", Vec3::new(5.0, 0.0, 5.0)));
    assert!(state.active_species.is_none());
    assert!(state.anchor.is_none());
}
