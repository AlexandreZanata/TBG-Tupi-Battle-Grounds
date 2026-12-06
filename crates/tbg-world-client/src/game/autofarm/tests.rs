//! Regression tests for the Auto-Farm radar, nearest-first picking around the explorer, the
//! click-stable card order and multi-species toggling (ADR-0049).

use bevy::prelude::*;
use tbg_world_core::content::{Catalog, ContentId, DefinitionKind};
use tbg_world_protocol::EntityLife;

use std::collections::BTreeSet;

use super::{AutoFarmState, pick_next_target, radar::arrange, scan_species};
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
        travel: default(),
        facing_radians: 0.0,
        local,
        hp: 100,
        max_hp: 100,
        life: EntityLife::Live,
        action: 0,
        weapon_id: 0,
        action_seq: 0,
        confirmed_shot: None,
        rider: Default::default(),
        pvp_flags: 0,
        appearance: 0,
        level: 0,
        standing: 0,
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

    let next = |species: &[&str], radius: f32| {
        let species: BTreeSet<String> = species.iter().map(|s| (*s).to_owned()).collect();
        pick_next_target(&frame, &catalog, &species, radius, |_| true).map(|prey| prey.key)
    };
    assert_eq!(next(&["capybara"], 28.0), Some((3, 1)));
    // Around the explorer, not a fixed anchor: nothing within 5 m.
    assert_eq!(next(&["capybara"], 5.0), None);
    // Several species: the nearest live animal of any of them goes first.
    assert_eq!(next(&["capybara", "toxodon"], 28.0), Some((3, 1)));
    assert_eq!(next(&["toxodon"], 28.0), Some((5, 1)));
    // A set-aside (or refused) animal is skipped for the next nearest.
    let species: BTreeSet<String> = ["capybara".to_owned()].into();
    let skipped = pick_next_target(&frame, &catalog, &species, 28.0, |key| key != (3, 1));
    assert_eq!(skipped.map(|prey| prey.key), Some((2, 1)));
}

/// ADR-0025: a frightened herd walking home stays on the strip and in the hunt, since the
/// authority still accepts strikes and shots on a passive animal; a returning combatant does not
/// (C013-I04). The hunt used to stand idle beside a herd that had turned home.
#[test]
fn autofarm_keeps_hunting_a_passive_herd_walking_home() {
    let catalog: Catalog = fixture_catalog();
    let content = |key| {
        catalog
            .content_ref(ContentId {
                kind: DefinitionKind::Creature,
                key,
            })
            .unwrap()
    };
    let rider_ref = catalog
        .content_ref(ContentId {
            kind: DefinitionKind::Mount,
            key: "starter-mount",
        })
        .unwrap();
    let returning = |id, key, x_cm| RenderEntity {
        life: EntityLife::Returning,
        ..entity(id, content(key), x_cm, 0.0, false)
    };
    let frame = GameFrame {
        entities: vec![
            entity(1, rider_ref, 0.0, 0.0, true),
            returning(2, "capybara", 900.0),
            returning(3, "toxodon", 400.0),
        ],
        ..default()
    };
    let scanned = scan_species(&frame, &catalog);
    assert_eq!(scanned.len(), 1, "{scanned:?}");
    assert_eq!(scanned[0].key, "capybara");
    let species: BTreeSet<String> = ["capybara".to_owned(), "toxodon".to_owned()].into();
    let prey = pick_next_target(&frame, &catalog, &species, 40.0, |_| true);
    assert_eq!(prey.map(|prey| prey.key), Some((2, 1)));
}

#[test]
fn autofarm_hunts_several_species_and_cancel_clears_them() {
    let mut state = AutoFarmState::default();
    assert!(state.toggle("capybara"));
    assert!(state.toggle("toxodon"));
    assert_eq!(state.species.len(), 2);
    assert!(state.toggle("capybara"), "one species is still hunted");
    assert!(!state.toggle("toxodon"));
    assert!(!state.hunting());
    state.toggle("capybara");
    state.cancel();
    assert!(state.species.is_empty());
}

#[test]
fn autofarm_cards_stay_put_for_small_leads_and_while_pointed_at() {
    let card = |key: &str, metres: f32| super::NearbySpecies {
        key: key.to_owned(),
        label: key.to_owned(),
        icon_index: 0,
        nearest_entity: (1, 1),
        nearest_dist_m: metres,
        count: 1,
    };
    let keys = |cards: &[super::NearbySpecies]| -> Vec<String> {
        cards.iter().map(|c| c.key.clone()).collect()
    };
    let none = BTreeSet::new();
    let shown = arrange(&[], vec![card("a", 5.0), card("b", 6.0)], &none, false);
    assert_eq!(keys(&shown), ["a", "b"]);
    // b leads by one metre: no swap. By three: nearest first again.
    let held = arrange(&shown, vec![card("b", 5.0), card("a", 6.0)], &none, false);
    assert_eq!(keys(&held), ["a", "b"]);
    let swapped = arrange(&shown, vec![card("b", 3.0), card("a", 6.0)], &none, false);
    assert_eq!(keys(&swapped), ["b", "a"]);
    // While the pointer is on the strip nothing moves, even a clear lead.
    let pointed = arrange(&shown, vec![card("b", 1.0), card("a", 9.0)], &none, true);
    assert_eq!(keys(&pointed), ["a", "b"]);
    // A hunted species beyond the four nearest keeps a card.
    let hunted: BTreeSet<String> = ["far".to_owned()].into();
    let many = vec![
        card("a", 1.0),
        card("b", 2.0),
        card("c", 3.0),
        card("d", 4.0),
        card("far", 30.0),
    ];
    assert!(keys(&arrange(&[], many, &hunted, false)).contains(&"far".to_owned()));
}

#[test]
fn frontier_radar_identifies_all_registered_hunting_models_and_portraits() {
    use super::radar::SPECIES_ICON_PATHS;
    use crate::assets::Registry;
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let registry = Registry::parse(&std::fs::read(assets.join("registry.json")).unwrap()).unwrap();
    let catalog = fixture_catalog();
    for family in ["terror-bird", "irritator", "megatherium", "aucasaurus"] {
        let mut entities = vec![entity(1, 2, 0., 0., true)];
        let variants = [family.to_owned(), format!("{family}-alpha")];
        for (i, key) in variants.iter().enumerate() {
            let content_ref = catalog
                .content_ref(ContentId {
                    kind: DefinitionKind::Creature,
                    key,
                })
                .unwrap();
            entities.push(entity(
                i as u64 + 2,
                content_ref,
                245. + i as f32 * 110.,
                0.,
                false,
            ));
        }
        let frame = GameFrame {
            entities,
            ..default()
        };
        let radar = scan_species(&frame, &catalog);
        assert_eq!(radar.len(), 2);
        for (card, key) in radar.iter().zip(variants) {
            let model = key.replace('-', "_");
            assert_eq!(
                registry.presenting("creature", &card.key).unwrap().as_str(),
                model
            );
            assert_eq!(
                SPECIES_ICON_PATHS[card.icon_index],
                format!("ui/icons/species_{model}.png")
            );
            assert!(assets.join(SPECIES_ICON_PATHS[card.icon_index]).is_file());
            let species: BTreeSet<String> = [card.key.clone()].into();
            assert_eq!(
                pick_next_target(&frame, &catalog, &species, 28., |_| true).map(|p| p.key),
                Some(card.nearest_entity)
            );
        }
    }
}
