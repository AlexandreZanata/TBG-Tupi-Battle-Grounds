//! ADR-0052 ranch stock in client terms: the listed individual standing in a slot, a coat's
//! model, portrait and name, a board family's species, and the shared animal sheet (genes,
//! stats, price) the exhibit card and the counter both draw. Every value is the authority's.

use bevy::prelude::*;
use tbg_world_core::content::{Catalog, ExhibitFamily};
use tbg_world_protocol::{RanchBoard, RanchFamily, RanchOffer};

use crate::frontier_ui as theme;
use crate::game::{
    catalog::line_forms,
    counter_kit::{CARD, GOLD, MUTED, PAPER, Ui},
    hunter_bag::tr,
    i18n::{self, Locale},
    mount_profile::STABLE_MOUNTS,
    mount_status::{rarity_color, rarity_name},
};

/// Stock is seeded at the start of the rolled level (ADR-0052), so the advertised level
/// selects the same form that a purchased individual will have in Casa da Montaria.
pub(super) fn offer_form<'a>(catalog: &'a Catalog, offer: &'a RanchOffer) -> &'a str {
    let stages = line_forms(catalog, &offer.coat);
    if stages.is_empty() {
        return &offer.coat;
    }
    let Some(genetics) = catalog.genetics() else {
        return &offer.coat;
    };
    let ladder = genetics.mounts().ladder();
    stages
        .iter()
        .rev()
        .find(|stage| {
            let (level, earned) = ladder.level_for(stage.experience());
            offer.level > level || (offer.level == level && earned == 0)
        })
        .map_or(offer.coat.as_str(), |stage| stage.key())
}

pub(super) fn offer_icon(catalog: &Catalog, offer: &RanchOffer) -> &'static str {
    match offer_form(catalog, offer) {
        "parasaurolophus-adult" => "ui/icons/parasaurolophus_adult.png",
        "parasaurolophus-alpha" => "ui/icons/parasaurolophus_alpha.png",
        "triceratops-adult" => "ui/icons/triceratops_adult.png",
        "triceratops-alpha" => "ui/icons/triceratops_alpha.png",
        _ => coat_icon(&offer.coat),
    }
}

/// The portrait rendered from the coat's own model.
pub(in crate::game) fn coat_icon(coat: &str) -> &'static str {
    STABLE_MOUNTS
        .iter()
        .find(|m| m.catalog_key == coat)
        .map_or("ui/icons/raptor_forest.png", |m| m.icon_path)
}

pub(super) fn offer_name(l: Locale, catalog: &Catalog, offer: &RanchOffer) -> String {
    let form = offer_form(catalog, offer);
    if offer.coat == "starter-mount" {
        return coat_name(l, &offer.coat);
    }
    coat_name(l, form)
}

pub(in crate::game) fn coat_name(l: Locale, coat: &str) -> String {
    if coat == "starter-mount" {
        tr(l, "Raptor da Floresta", "Forest Raptor").to_owned()
    } else {
        i18n::display_name(l, coat)
    }
}

pub(in crate::game) fn family(key: &str) -> Option<ExhibitFamily> {
    ExhibitFamily::from_key(key)
}

/// The listed individual standing in exhibit slot `slot`.
pub(in crate::game) fn in_slot<'a>(board: &'a RanchBoard, slot: &str) -> Option<&'a RanchOffer> {
    board.offers.iter().find(|o| o.slot == slot)
}

pub(in crate::game) fn family_of<'a>(
    board: &'a RanchBoard,
    offer: &RanchOffer,
) -> Option<&'a RanchFamily> {
    board.families.get(usize::from(offer.family))
}

pub(in crate::game) fn rarity(l: Locale, rarity: u8) -> &'static str {
    rarity_name(l == Locale::PtBr, rarity)
}

/// "12 min", "1 h 05 min": a wait the board announced.
pub(in crate::game) fn wait(seconds: u32) -> String {
    let minutes = seconds.div_ceil(60);
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {:02} min", minutes / 60, minutes % 60)
    }
}

/// The bundle units' goods for `units` units: the board's quantities times the units.
pub(in crate::game) fn bundle_goods(board: &RanchBoard, units: u16) -> Vec<(String, u32)> {
    board
        .bundle
        .iter()
        .map(|g| (g.item_id.clone(), u32::from(g.quantity) * u32::from(units)))
        .collect()
}

const GENES: [(&str, &str); 4] = [
    ("Vitalidade", "Vitality"),
    ("Força", "Strength"),
    ("Resistência", "Resistance"),
    ("Agilidade", "Agility"),
];

/// A 0..=100 gene as a labelled brass bar, with an optional comparison delta.
fn gene(ui: &mut Ui, parent: Entity, index: usize, value: u8, other: Option<u8>) {
    let l = ui.l;
    let row = ui.row(parent, 8.);
    let (pt, en) = GENES[index];
    let label = ui.node(
        row,
        Node {
            width: px(92),
            ..default()
        },
        Color::NONE,
    );
    ui.label(label, tr(l, pt, en), 12., MUTED);
    let track = ui.node(
        row,
        Node {
            width: px(150),
            height: px(8),
            ..default()
        },
        CARD,
    );
    ui.node(
        track,
        Node {
            width: percent(f32::from(value.min(100))),
            height: percent(100),
            ..default()
        },
        GOLD,
    );
    ui.label(row, format!("{value}/100"), 12., PAPER);
    if let Some(other) = other.filter(|o| *o != value) {
        let delta = i16::from(value) - i16::from(other);
        delta_label(ui, row, delta);
    }
}

fn delta_label(ui: &mut Ui, parent: Entity, delta: i16) {
    let (text, color) = if delta > 0 {
        (format!("+{delta}"), theme::SUCCESS)
    } else {
        (delta.to_string(), theme::DANGER)
    };
    ui.label(parent, text, 12., color);
}

/// The authority's numbers for one listed individual: rarity, quality, genes and stats.
/// `other` is a pinned individual to compare against.
pub(in crate::game) fn sheet(
    ui: &mut Ui,
    parent: Entity,
    offer: &RanchOffer,
    other: Option<&RanchOffer>,
) {
    let l = ui.l;
    let col = ui.col(parent, 4., Val::Auto);
    let quality = f32::from(offer.quality_bps) / 100.0;
    let facts = ui.row(col, 8.);
    ui.label(
        facts,
        format!("{} {}", tr(l, "Nível", "Level"), offer.level),
        14.,
        PAPER,
    );
    ui.label(
        facts,
        rarity(l, offer.rarity),
        14.,
        rarity_color(offer.rarity),
    );
    ui.label(
        facts,
        format!(
            "{} {quality:.1}%",
            tr(l, "Qualidade genética", "Genetic quality")
        ),
        13.,
        MUTED,
    );
    for (i, value) in offer.genes.iter().enumerate() {
        gene(ui, col, i, *value, other.map(|o| o.genes[i]));
    }
    let stats = ui.row(col, 10.);
    let speed = |o: &RanchOffer| f32::from(o.step_cm) * 20.0 / 100.0;
    let numbers: [(&str, &str, i32, Option<i32>); 3] = [
        (
            "Vida",
            "Health",
            i32::from(offer.max_hp),
            other.map(|o| i32::from(o.max_hp)),
        ),
        (
            "Dano",
            "Damage",
            i32::from(offer.damage),
            other.map(|o| i32::from(o.damage)),
        ),
        (
            "Defesa",
            "Defense",
            i32::from(offer.defense),
            other.map(|o| i32::from(o.defense)),
        ),
    ];
    for (pt, en, value, compare) in numbers {
        let cell = ui.row(stats, 4.);
        ui.label(cell, format!("{} {value}", tr(l, pt, en)), 13., PAPER);
        if let Some(compare) = compare.filter(|c| *c != value) {
            delta_label(ui, cell, i16::try_from(value - compare).unwrap_or(0));
        }
    }
    ui.label(stats, format!("{:.1} m/s", speed(offer)), 13., PAPER);
}

#[cfg(test)]
mod tests {
    use std::{fs::File, io::Read, path::Path};

    use super::*;
    use crate::assets::Registry;

    #[test]
    fn ranch_a1_all_offered_mount_forms_resolve_to_shipped_models() {
        let catalog = Catalog::shipped().unwrap();
        let registry = Registry::parse(include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/registry.json"
        )))
        .unwrap();
        let ranches: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/backend/ranch/grand_ranch.json"
        )))
        .unwrap();
        let asset_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for ranch in ranches["ranches"].as_array().unwrap() {
            for family in ranch["families"].as_array().unwrap() {
                if family["status"] != "open" {
                    continue;
                }
                for coat in family["coats"].as_array().unwrap() {
                    let coat = coat.as_str().unwrap();
                    let forms = std::iter::once(coat)
                        .chain(line_forms(&catalog, coat).iter().map(|stage| stage.key()));
                    for form in forms {
                        let id = registry
                            .presenting("mount", form)
                            .unwrap_or_else(|| panic!("RANCH-A1: {form} has no mount model"));
                        let asset = registry.get(id).unwrap();
                        assert!(!asset.placeholder, "RANCH-A1: {form} uses a placeholder");
                        for socket in ["rider", "saddle"] {
                            assert!(asset.sockets.contains_key(socket), "{form} needs {socket}");
                        }
                        for lod in &asset.lods {
                            let path = asset_root.join(&lod.path);
                            let mut file = File::open(&path).unwrap_or_else(|error| {
                                panic!("{form} {}: {error}", path.display())
                            });
                            let mut magic = [0; 4];
                            file.read_exact(&mut magic).unwrap();
                            assert_eq!(&magic, b"glTF", "{form} {}", path.display());
                        }
                    }
                }
            }
        }
    }
}
