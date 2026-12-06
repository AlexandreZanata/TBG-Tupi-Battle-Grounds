//! Authored atlas places, zone colors and inclusive sanctuary queries.

use super::RegionDefinition;
use crate::Position;
use crate::content::{Bounds, RiskTier};
use serde::Deserialize;

pub const MAX_MAP_PLACES: usize = 32;
pub(in crate::content) const MAX_SAFE_ZONES: usize = 16;
pub(in crate::content) const MAX_RED_ZONES: usize = 16;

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

fn default_frontier_rgb() -> [u8; 3] {
    [208, 162, 74]
}

fn default_lawless_rgb() -> [u8; 3] {
    [176, 56, 54]
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPalette {
    pub safe: [u8; 3],
    pub pvp: [u8; 3],
    #[serde(default = "default_frontier_rgb")]
    pub frontier: [u8; 3],
    #[serde(default = "default_lawless_rgb")]
    pub lawless: [u8; 3],
}

impl Default for MapPalette {
    fn default() -> Self {
        Self {
            safe: [102, 171, 122],
            pvp: [177, 79, 73],
            frontier: default_frontier_rgb(),
            lawless: default_lawless_rgb(),
        }
    }
}

impl RegionDefinition {
    pub fn safe_zones(&self) -> &[Bounds] {
        &self.source.safe_zones
    }
    pub fn arrival_sanctuaries(&self) -> &[Bounds] {
        &self.source.arrival_sanctuaries
    }
    pub fn red_zones(&self) -> &[Bounds] {
        &self.source.red_zones
    }
    pub fn default_risk(&self) -> RiskTier {
        self.source.default_risk
    }
    pub fn is_safe_zone(&self, position: Position) -> bool {
        self.safe_zones().iter().any(|zone| zone.contains(position))
    }
    pub fn is_arrival_sanctuary(&self, position: Position) -> bool {
        self.arrival_sanctuaries()
            .iter()
            .any(|zone| zone.contains(position))
    }
    /// True inside any Green territory: permanent sanctuaries, 100% Green capital, or arrival corridors.
    pub fn is_protected_zone(&self, position: Position) -> bool {
        self.risk_tier(position) == RiskTier::Green
    }
    /// Canonical O(1) spatial risk tier classification shared by combat, justice, loot,
    /// rewards, events, caravans, HUD, minimap, and full map (`ADR-0057`).
    pub fn risk_tier(&self, position: Position) -> RiskTier {
        if self.is_safe_zone(position) || self.is_arrival_sanctuary(position) {
            RiskTier::Green
        } else if self.red_zones().iter().any(|zone| zone.contains(position)) {
            RiskTier::Red
        } else {
            self.source.default_risk
        }
    }
    /// Resolve risk tier honoring dynamic feature flags (maps Red -> Yellow when disabled).
    pub fn risk_tier_with_flags(&self, position: Position, red_zones_enabled: bool) -> RiskTier {
        match self.risk_tier(position) {
            RiskTier::Red if !red_zones_enabled => RiskTier::Yellow,
            other => other,
        }
    }
    pub fn map_places(&self) -> &[MapPlace] {
        &self.source.map_places
    }
    pub fn map_palette(&self) -> MapPalette {
        self.source.map_palette
    }
}
