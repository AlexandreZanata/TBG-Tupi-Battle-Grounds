//! Translate validated regional cartography from centimeters to chart meters.

use crate::game::i18n::Locale;
use bevy::prelude::*;
use tbg_world_core::content::{MapPlace, RegionDefinition};

pub(super) struct Landmark {
    pub data: MapPlace,
    pub at: Vec2,
    pub radius: f32,
    pub service: bool,
}

impl Landmark {
    pub(super) fn name(&self, locale: Locale) -> &str {
        match locale {
            Locale::PtBr => &self.data.pt_br,
            Locale::EnUs => &self.data.en_us,
        }
    }
    pub(super) fn color(&self) -> Color {
        let [r, g, b] = self.data.ink;
        Color::srgb_u8(r, g, b)
    }
}

pub(super) fn landmarks(region: &RegionDefinition) -> Vec<Landmark> {
    region
        .map_places()
        .iter()
        .map(|place| Landmark {
            at: Vec2::new(place.x_cm as f32, place.z_cm as f32) * 0.01,
            radius: f32::from(place.radius_cm) * 0.01,
            service: region
                .settlement_services()
                .iter()
                .any(|s| s.marker_id == place.id),
            data: place.clone(),
        })
        .collect()
}
