//! Nearest huntable creature species radar for the Auto-Farm strip.

use std::collections::BTreeMap;

use bevy::prelude::*;
use tbg_world_core::content::{Catalog, DefinitionKind};
use tbg_world_protocol::EntityLife;

use super::{AutoFarmState, MAX_SPECIES_CARDS, NearbySpecies};
use crate::game::{GameCatalog, GameFrame};

pub(super) const SPECIES_ICON_PATHS: [&str; 14] = [
    "ui/icons/species_capybara_juvenile.png",
    "ui/icons/species_capybara.png",
    "ui/icons/species_capybara_elder.png",
    "ui/icons/species_toxodon.png",
    "ui/icons/species_toxodon_ancestral.png",
    "ui/icons/species_forest_creature.png",
    "ui/icons/species_terror_bird.png",
    "ui/icons/species_terror_bird_alpha.png",
    "ui/icons/species_irritator.png",
    "ui/icons/species_irritator_alpha.png",
    "ui/icons/species_megatherium.png",
    "ui/icons/species_megatherium_alpha.png",
    "ui/icons/species_ancestral_brontosaurus.png",
    "ui/icons/species_tyrannosaurus_rex.png",
];

pub(super) fn species_presentation(key: &str) -> (&'static str, usize) {
    match key {
        "capybara-juvenile" => ("Capybara Jr.", 0),
        "capybara" => ("Capybara", 1),
        "capybara-elder" => ("Elder Capy", 2),
        "toxodon" => ("Toxodon", 3),
        "toxodon-ancestral" => ("Ancestral", 4),
        "terror-bird" => ("Terror Bird", 6),
        "terror-bird-alpha" => ("Alpha Bird", 7),
        "irritator" => ("Irritator", 8),
        "irritator-alpha" => ("Alpha Irritator", 9),
        "megatherium" => ("Megatherium", 10),
        "megatherium-alpha" => ("Alpha Megatherium", 11),
        "ancestral-brontosaurus" => ("Brontosaurus", 12),
        "tyrannosaurus-rex" => ("Tyrannosaurus Rex", 13),
        _ => ("Creature", 5),
    }
}

pub(in crate::game) fn scan_species(frame: &GameFrame, catalog: &Catalog) -> Vec<NearbySpecies> {
    let Some(local) = frame.entities.iter().find(|entity| entity.local) else {
        return Vec::new();
    };
    let origin = Vec3::new(local.draw_x_cm, 0.0, local.draw_z_cm) * 0.01;
    let mut grouped: BTreeMap<&str, NearbySpecies> = BTreeMap::new();

    for entity in &frame.entities {
        if entity.local || entity.life != EntityLife::Live {
            continue;
        }
        let Some(def) = catalog.definition_id(entity.content_ref) else {
            continue;
        };
        if def.kind != DefinitionKind::Creature {
            continue;
        }
        let pos = Vec3::new(entity.draw_x_cm, 0.0, entity.draw_z_cm) * 0.01;
        let dist = origin.distance(pos);
        let key = (entity.id, entity.generation);

        if let Some(entry) = grouped.get_mut(def.key) {
            entry.count += 1;
            if dist < entry.nearest_dist_m {
                entry.nearest_dist_m = dist;
                entry.nearest_entity = key;
            }
        } else {
            let (label, icon_index) = species_presentation(def.key);
            grouped.insert(
                def.key,
                NearbySpecies {
                    key: def.key.to_owned(),
                    label: label.to_owned(),
                    icon_index,
                    nearest_entity: key,
                    nearest_dist_m: dist,
                    count: 1,
                },
            );
        }
    }

    let mut list: Vec<NearbySpecies> = grouped.into_values().collect();
    list.sort_by(|a, b| {
        a.nearest_dist_m
            .total_cmp(&b.nearest_dist_m)
            .then_with(|| a.key.cmp(&b.key))
    });
    list.truncate(MAX_SPECIES_CARDS);
    list
}

pub(in crate::game) fn scan_nearby(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut state: ResMut<AutoFarmState>,
) {
    state.nearby = scan_species(&frame, &catalog.0);
}
