//! Authored hunting grounds and landmarks projected from the loaded region.

use bevy::prelude::*;
use tbg_world_core::content::RegionDefinition;

use crate::game::{i18n::Locale, world_layout::rect};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Place {
    Farm,
    Lagoon,
    Wallow,
    Roost,
    Den,
    Stable,
    Passage,
}

impl Place {
    pub(super) fn name(self, locale: Locale) -> &'static str {
        let (pt, en) = match self {
            Self::Farm => ("Fazenda de Caça", "Hunting Farm"),
            Self::Lagoon => ("Lagoa das Capivaras", "Capybara Lagoon"),
            Self::Wallow => ("Lamaçal dos Toxodontes", "Toxodon Wallow"),
            Self::Roost => ("Clareira das Aves do Terror", "Terror Bird Roost"),
            Self::Den => ("Covil do Predador", "Predator Den"),
            Self::Stable => ("Casa da Montaria", "Mount Stable"),
            Self::Passage => ("Passagem", "Passage"),
        };
        match locale {
            Locale::PtBr => pt,
            Locale::EnUs => en,
        }
    }

    pub(super) fn symbol(self) -> &'static str {
        match self {
            Self::Farm => "≡",
            Self::Lagoon => "≈",
            Self::Wallow => "~",
            Self::Roost => "∆",
            Self::Den => "♦",
            Self::Stable => "⌂",
            Self::Passage => "↔",
        }
    }

    pub(super) fn ink(self) -> [u8; 3] {
        match self {
            Self::Farm => [176, 199, 134],
            Self::Lagoon => [127, 217, 195],
            Self::Wallow => [211, 167, 110],
            Self::Roost => [244, 169, 96],
            Self::Den => [221, 132, 133],
            Self::Stable => [233, 204, 145],
            Self::Passage => [120, 218, 233],
        }
    }

    pub(super) fn color(self) -> Color {
        let [r, g, b] = self.ink();
        Color::srgb_u8(r, g, b)
    }
}

pub(super) struct Landmark {
    pub kind: Place,
    pub at: Vec2,
    pub radius: f32,
}

pub(super) fn landmarks(region: &RegionDefinition) -> Vec<Landmark> {
    let mut places = vec![];
    for territory in region.territories() {
        let kind = match territory.key() {
            "outpost-capybara-pen" => Place::Farm,
            "capybara-meadow" => Place::Lagoon,
            "toxodon-wallow" => Place::Wallow,
            "terror-bird-roost" => Place::Roost,
            _ => continue,
        };
        if let Some(at) = region.spawn_pad_position(territory.home_pad_key()) {
            places.push(Landmark {
                kind,
                at: Vec2::new(at.x_cm as f32, at.z_cm as f32) * 0.01,
                radius: territory.habitat_half_extent_cm() as f32 * 0.01,
            });
        }
    }
    if let Some(at) = region.spawn_pad_position("creature-home") {
        places.push(Landmark {
            kind: Place::Den,
            at: Vec2::new(at.x_cm as f32, at.z_cm as f32) * 0.01,
            radius: 8.0,
        });
    }
    if let Some(stable) = region.stable() {
        places.push(Landmark {
            kind: Place::Stable,
            at: rect(stable).center(),
            radius: 2.0,
        });
    }
    for passage in region.passages() {
        places.push(Landmark {
            kind: Place::Passage,
            at: rect(passage.trigger()).center(),
            radius: 2.4,
        });
    }
    places
}
