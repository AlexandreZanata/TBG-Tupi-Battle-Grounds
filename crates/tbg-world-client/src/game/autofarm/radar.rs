//! Nearest huntable creature species radar for the Auto-Farm strip, in a click-stable order.

use std::collections::{BTreeMap, BTreeSet};

use bevy::{prelude::*, ui::RelativeCursorPosition};
use tbg_world_core::content::{Catalog, DefinitionKind};

use super::{AutoFarmState, MAX_SPECIES_CARDS, NearbySpecies, panel::AutoFarmPanel};
use crate::game::{GameCatalog, GameFrame, sync::huntable_life};

pub(super) const SPECIES_ICON_PATHS: [&str; 38] = [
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
    "ui/icons/species_gasparinisaura.png",
    "ui/icons/species_jakapil.png",
    "ui/icons/species_buitreraptor.png",
    "ui/icons/species_mussaurus.png",
    "ui/icons/species_bauruemys.png",
    "ui/icons/species_campinasuchus.png",
    "ui/icons/species_austroraptor.png",
    "ui/icons/species_stegouros.png",
    "ui/icons/species_secernosaurus.png",
    "ui/icons/species_aucasaurus.png",
    "ui/icons/species_aucasaurus_alpha.png",
    // Creature Lab expansion (ADR-0071): the released species, in public ordinal order.
    "ui/icons/species_ubirajara.png",
    "ui/icons/species_protocyon.png",
    "ui/icons/species_hippidion.png",
    "ui/icons/species_macrauchenia.png",
    "ui/icons/species_unenlagia.png",
    "ui/icons/species_thylacosmilus.png",
    "ui/icons/species_saltasaurus.png",
    "ui/icons/species_glyptodon.png",
    "ui/icons/species_doedicurus.png",
    "ui/icons/species_amargasaurus.png",
    "ui/icons/species_arctotherium.png",
    "ui/icons/species_notiomastodon.png",
    "ui/icons/species_smilodon_populator.png",
];

pub(in crate::game) fn species_icon_path(key: &str) -> Option<&'static str> {
    let (_, idx) = species_presentation(key);
    let trimmed = SPECIES_ICON_PATHS.get(idx)?;
    if key == "forest-creature" || !matches!(idx, 5) {
        Some(*trimmed)
    } else {
        None
    }
}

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
        "gasparinisaura" => ("Gasparinisaura", 14),
        "jakapil" => ("Jakapil", 15),
        "buitreraptor" => ("Buitreraptor", 16),
        "mussaurus" => ("Mussaurus", 17),
        "bauruemys" => ("Bauruemys", 18),
        "campinasuchus" => ("Campinasuchus", 19),
        "austroraptor" => ("Austroraptor", 20),
        "stegouros" => ("Stegouros", 21),
        "secernosaurus" => ("Secernosaurus", 22),
        "aucasaurus" => ("Aucasaurus", 23),
        "aucasaurus-alpha" => ("Alpha Aucasaurus", 24),
        "bandit-raider" => ("Bandit Raider", 5),
        "bandit-raider-alpha" => ("Alpha Raider", 24),
        "bandit-pillager" => ("Bandit Pillager", 23),
        "bandit-pillager-alpha" => ("Alpha Pillager", 24),
        "bandit-marauder" => ("Bandit Marauder", 23),
        "bandit-marauder-alpha" => ("Alpha Marauder", 24),
        "ubirajara" => ("Ubirajara", 25),
        "protocyon" => ("Protocyon", 26),
        "hippidion" => ("Hippidion", 27),
        "macrauchenia" => ("Macrauchenia", 28),
        "unenlagia" => ("Unenlagia", 29),
        "thylacosmilus" => ("Thylacosmilus", 30),
        "saltasaurus" => ("Saltasaurus", 31),
        "glyptodon" => ("Glyptodon", 32),
        "doedicurus" => ("Doedicurus", 33),
        "amargasaurus" => ("Amargasaurus", 34),
        "arctotherium" => ("Short-faced Bear", 35),
        "notiomastodon" => ("Notiomastodon", 36),
        "smilodon-populator" => ("Sabertooth", 37),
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
        // A passive herd fleeing home stays on the strip: it can still be hunted (ADR-0025).
        if entity.local || !huntable_life(catalog, entity.content_ref, entity.life) {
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
    list
}

/// A shown card passes the one before it only when nearer by this much, so two animals at
/// almost the same distance do not swap cards every frame.
const REORDER_LEAD_M: f32 = 2.0;

/// The cards to show, nearest first (ADR-0049). Hunted species stay on the strip, and the order
/// holds while the pointer is over it, so a click lands on the card that was aimed at.
pub(in crate::game) fn arrange(
    shown: &[NearbySpecies],
    mut fresh: Vec<NearbySpecies>,
    hunted: &BTreeSet<String>,
    hovered: bool,
) -> Vec<NearbySpecies> {
    if hovered && !shown.is_empty() {
        return shown
            .iter()
            .map(|card| {
                let found = fresh.iter().find(|f| f.key == card.key);
                found.unwrap_or(card).clone()
            })
            .collect();
    }
    let rank = |key: &str| shown.iter().position(|card| card.key == key);
    // Start from the shown order (new species after it, nearest first), then let a card pass
    // its neighbour when clearly nearer; a newcomer needs no lead.
    fresh.sort_by_key(|card| rank(&card.key).unwrap_or(usize::MAX));
    for i in 1..fresh.len() {
        let mut j = i;
        while j > 0 {
            let lead = if rank(&fresh[j].key).is_some() && rank(&fresh[j - 1].key).is_some() {
                REORDER_LEAD_M
            } else {
                0.0
            };
            if fresh[j].nearest_dist_m + lead >= fresh[j - 1].nearest_dist_m {
                break;
            }
            fresh.swap(j, j - 1);
            j -= 1;
        }
    }
    let rest = fresh.split_off(fresh.len().min(MAX_SPECIES_CARDS));
    for card in rest.into_iter().filter(|card| hunted.contains(&card.key)) {
        if let Some(slot) = fresh.iter().rposition(|c| !hunted.contains(&c.key)) {
            fresh[slot] = card;
        }
    }
    fresh
}

pub(in crate::game) fn scan_nearby(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    strip: Query<(&RelativeCursorPosition, &Node), With<AutoFarmPanel>>,
    mut state: ResMut<AutoFarmState>,
) {
    let hovered = strip
        .iter()
        .any(|(cursor, node)| node.display != Display::None && cursor.cursor_over());
    let fresh = scan_species(&frame, &catalog.0);
    state.nearby = arrange(&state.nearby, fresh, &state.species, hovered);
}
