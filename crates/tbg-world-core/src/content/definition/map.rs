//! Authored atlas places, zone colors and inclusive sanctuary queries.

use super::RegionDefinition;
use crate::Position;
use crate::content::Bounds;
use serde::Deserialize;

pub const MAX_MAP_PLACES: usize = 32;
pub(in crate::content) const MAX_SAFE_ZONES: usize = 16;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPlace {
    pub id: String,
    pub icon: String,
    pub pt_br: String,
    pub en_us: String,
    pub x_cm: i32,
    pub z_cm: i32,
    pub radius_cm: u16,
    pub ink: [u8; 3],
}

impl MapPlace {
    pub fn position(&self) -> Position {
        Position::new(self.x_cm, self.z_cm)
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPalette {
    pub safe: [u8; 3],
    pub pvp: [u8; 3],
}

impl Default for MapPalette {
    fn default() -> Self {
        Self {
            safe: [102, 171, 122],
            pvp: [177, 79, 73],
        }
    }
}

impl RegionDefinition {
    pub fn safe_zones(&self) -> &[Bounds] {
        &self.source.safe_zones
    }
    pub fn is_safe_zone(&self, position: Position) -> bool {
        self.safe_zones().iter().any(|zone| zone.contains(position))
    }
    pub fn map_places(&self) -> &[MapPlace] {
        &self.source.map_places
    }
    pub fn map_palette(&self) -> MapPalette {
        self.source.map_palette
    }
}
