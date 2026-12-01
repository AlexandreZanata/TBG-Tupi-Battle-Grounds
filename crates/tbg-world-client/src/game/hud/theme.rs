//! Shared Frontier HUD color tokens, form names, and localized entity display labels (`ADR-0030`).

use bevy::prelude::*;
use tbg_world_core::{RegionId, preview_region_key};

pub(super) const PANEL_BG: Color = Color::srgba(0.08, 0.06, 0.05, 0.84);
pub(super) const PANEL_BORDER: Color = Color::srgb(0.64, 0.49, 0.24);
pub(super) const TEXT_IVORY: Color = Color::srgb(0.96, 0.91, 0.78);
pub(super) const TEXT_MUTED: Color = Color::srgb(0.76, 0.72, 0.63);
pub(super) const TEXT_GOLD: Color = Color::srgb(0.98, 0.78, 0.32);
pub(super) const HP_FILL: Color = Color::srgb(0.78, 0.18, 0.16);
pub(super) const HP_BG: Color = Color::srgba(0.22, 0.08, 0.08, 0.85);
pub(super) const READY_FILL: Color = Color::srgb(0.26, 0.76, 0.46);
pub(super) const RELOAD_FILL: Color = Color::srgb(0.94, 0.62, 0.18);
pub(super) const FORM_NAMES: [&str; 4] = ["Juvenile", "Adult", "Alpha", "Elder"];

const NAMES: &[(&str, &str)] = &[
    ("forest-creature", "Criatura da Floresta"),
    ("capybara", "Capivara"),
    ("capybara-juvenile", "Capivara Jovem"),
    ("capybara-elder", "Capivara Ancia"),
    ("toxodon", "Toxodonte"),
    ("toxodon-ancestral", "Toxodonte Ancestral"),
    ("carnotaurus-forest", "Carnotauro Verde"),
    ("carnotaurus-crimson", "Carnotauro Carmesim"),
    ("carnotaurus-obsidian", "Carnotauro Obsidiana"),
    ("ankylosaurus-moss", "Anquilossauro Musgo"),
    ("ankylosaurus-iron", "Anquilossauro Ferro"),
    ("ankylosaurus-ember", "Anquilossauro Brasa"),
];

pub(in crate::game) fn display_name(key: &str) -> String {
    if let Some((_, name)) = NAMES.iter().find(|(known, _)| *known == key) {
        return (*name).to_owned();
    }
    let words = key.replace('-', " ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

pub(super) fn region_name(region: RegionId) -> Option<&'static str> {
    match preview_region_key(region)? {
        "capital" => Some("Explorer Outpost"),
        "outer-forest" => Some("Outer Forest"),
        _ => None,
    }
}
