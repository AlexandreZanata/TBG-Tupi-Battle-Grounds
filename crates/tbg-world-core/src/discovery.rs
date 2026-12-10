//! Deterministic spatial map discovery grid and regional survey chart pricing (`ADR-0064`, `C005`).
//! Pure integer math free of I/O, wall clocks, and rendering.

use crate::{
    Position, RiskTier,
    content::{Bounds, RegionDefinition},
};

/// Side length of one discovery cell in centimeters (`8 m`, ADR-0064 Proposed).
pub const DISCOVERY_CELL_CM: i32 = 800;
/// A radius of 28.28 m roughly doubles the area of the original 20 m circle.
pub const DISCOVERY_RADIUS_CM: i32 = 2_828;
/// Hard ceiling on packed bitset bytes per region (`512` bytes = `4,096` cells = `512 m × 512 m`).
pub const MAX_DISCOVERY_BYTES: usize = 512;
/// Hard ceiling on regions tracked in one `DiscoveryView` frame.
pub const MAX_DISCOVERY_REGIONS: usize = 32;

/// Proposed price for buying a region's survey chart at Explorer City's Cartographer counter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChartCost {
    pub tc_cost: u32,
    pub wood_cost: u16,
    pub fiber_cost: u16,
}

/// Deterministic chart pricing for any authored region (ADR-0064 Proposed).
pub fn chart_cost_for(region: &RegionDefinition) -> ChartCost {
    match region.key() {
        "capital" => ChartCost {
            tc_cost: 25,
            wood_cost: 10,
            fiber_cost: 10,
        },
        "beginners-city" => ChartCost {
            tc_cost: 15,
            wood_cost: 6,
            fiber_cost: 6,
        },
        "outer-forest" => ChartCost {
            tc_cost: 40,
            wood_cost: 15,
            fiber_cost: 10,
        },
        "river-basin" => ChartCost {
            tc_cost: 65,
            wood_cost: 25,
            fiber_cost: 20,
        },
        "ancient-highlands" => ChartCost {
            tc_cost: 95,
            wood_cost: 35,
            fiber_cost: 25,
        },
        "trail-forest-1" => ChartCost {
            tc_cost: 45,
            wood_cost: 16,
            fiber_cost: 12,
        },
        "trail-forest-2" => ChartCost {
            tc_cost: 60,
            wood_cost: 22,
            fiber_cost: 16,
        },
        "trail-forest-3" => ChartCost {
            tc_cost: 75,
            wood_cost: 28,
            fiber_cost: 20,
        },
        "trail-forest-4" => ChartCost {
            tc_cost: 90,
            wood_cost: 34,
            fiber_cost: 24,
        },
        "trail-forest-5" => ChartCost {
            tc_cost: 110,
            wood_cost: 40,
            fiber_cost: 30,
        },
        "scorched-lands" => ChartCost {
            tc_cost: 125,
            wood_cost: 45,
            fiber_cost: 35,
        },
        "sand-desert" => ChartCost {
            tc_cost: 135,
            wood_cost: 50,
            fiber_cost: 35,
        },
        "frozen-desert" => ChartCost {
            tc_cost: 150,
            wood_cost: 55,
            fiber_cost: 40,
        },
        "bandit-city" => ChartCost {
            tc_cost: 160,
            wood_cost: 60,
            fiber_cost: 45,
        },
        // ADR-0070: the arena is reached by road from River Basin; intermediate progression.
        "ancestral-arena" => ChartCost {
            tc_cost: 70,
            wood_cost: 25,
            fiber_cost: 20,
        },
        _ => match region.default_risk() {
            RiskTier::Green => ChartCost {
                tc_cost: 25,
                wood_cost: 10,
                fiber_cost: 10,
            },
            RiskTier::Yellow => ChartCost {
                tc_cost: 50,
                wood_cost: 20,
                fiber_cost: 15,
            },
            RiskTier::Red => ChartCost {
                tc_cost: 100,
                wood_cost: 40,
                fiber_cost: 30,
            },
        },
    }
}

/// Per-region walked-cell bitset and chart ownership state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiscoveryGrid {
    min_x_cm: i32,
    min_z_cm: i32,
    cols: u16,
    rows: u16,
    bits: Vec<u8>,
    charted: bool,
}

impl DiscoveryGrid {
    /// Compute canonical grid dimensions for `bounds` using `DISCOVERY_CELL_CM`.
    pub fn dimensions(bounds: Bounds) -> (u16, u16) {
        let span_x = i64::from(bounds.max().x_cm) - i64::from(bounds.min().x_cm);
        let span_z = i64::from(bounds.max().z_cm) - i64::from(bounds.min().z_cm);
        let cell = i64::from(DISCOVERY_CELL_CM);
        let cols = ((span_x.max(1) + cell - 1) / cell).clamp(1, 256) as u16;
        let rows = ((span_z.max(1) + cell - 1) / cell).clamp(1, 256) as u16;
        (cols, rows)
    }

    pub fn byte_len(cols: u16, rows: u16) -> usize {
        (usize::from(cols) * usize::from(rows)).div_ceil(8)
    }

    /// Create an empty (all-fogged) grid for a region's authored bounds.
    pub fn for_bounds(bounds: Bounds) -> Self {
        let (cols, rows) = Self::dimensions(bounds);
        Self {
            min_x_cm: bounds.min().x_cm,
            min_z_cm: bounds.min().z_cm,
            cols,
            rows,
            bits: vec![0; Self::byte_len(cols, rows)],
            charted: false,
        }
    }

    /// Reconstruct from persisted storage; safely adapts if region bounds changed across revisions
    /// while preserving chart ownership.
    pub fn from_stored(
        bounds: Bounds,
        stored_cols: u16,
        stored_rows: u16,
        stored_bits: &[u8],
        charted: bool,
    ) -> Self {
        let mut grid = Self::for_bounds(bounds);
        grid.charted = charted;
        if stored_cols == grid.cols
            && stored_rows == grid.rows
            && stored_bits.len() == grid.bits.len()
        {
            grid.bits.copy_from_slice(stored_bits);
        }
        grid
    }

    pub fn cols(&self) -> u16 {
        self.cols
    }

    pub fn rows(&self) -> u16 {
        self.rows
    }

    pub fn bits(&self) -> &[u8] {
        &self.bits
    }

    pub fn charted(&self) -> bool {
        self.charted
    }

    pub fn set_charted(&mut self, charted: bool) {
        self.charted = charted;
    }

    /// Reveal every cell whose center lies within `radius_cm` of `pos`.
    /// Returns `true` strictly when at least one previously hidden cell flipped `0 -> 1`.
    pub fn reveal_circle(&mut self, pos: Position, radius_cm: i32) -> bool {
        if radius_cm <= 0 {
            return false;
        }
        let cell = i64::from(DISCOVERY_CELL_CM);
        let half = cell / 2;
        let r = i64::from(radius_cm);
        let r_sq = r * r;
        let min_c = ((i64::from(pos.x_cm) - r - i64::from(self.min_x_cm)).div_euclid(cell))
            .clamp(0, i64::from(self.cols) - 1) as u16;
        let max_c = ((i64::from(pos.x_cm) + r - i64::from(self.min_x_cm)).div_euclid(cell))
            .clamp(0, i64::from(self.cols) - 1) as u16;
        let min_r = ((i64::from(pos.z_cm) - r - i64::from(self.min_z_cm)).div_euclid(cell))
            .clamp(0, i64::from(self.rows) - 1) as u16;
        let max_r = ((i64::from(pos.z_cm) + r - i64::from(self.min_z_cm)).div_euclid(cell))
            .clamp(0, i64::from(self.rows) - 1) as u16;

        let mut changed = false;
        // Always reveal the explorer's own occupied cell even near corners.
        if let Some((occ_c, occ_r)) = self.cell_at(pos) {
            changed |= self.set_cell(occ_c, occ_r);
        }
        for row in min_r..=max_r {
            let cz = i64::from(self.min_z_cm) + i64::from(row) * cell + half;
            let dz = cz - i64::from(pos.z_cm);
            let dz_sq = dz * dz;
            if dz_sq > r_sq {
                continue;
            }
            for col in min_c..=max_c {
                let cx = i64::from(self.min_x_cm) + i64::from(col) * cell + half;
                let dx = cx - i64::from(pos.x_cm);
                if dx * dx + dz_sq <= r_sq {
                    changed |= self.set_cell(col, row);
                }
            }
        }
        changed
    }

    pub fn cell_at(&self, pos: Position) -> Option<(u16, u16)> {
        let cell = i64::from(DISCOVERY_CELL_CM);
        let col = (i64::from(pos.x_cm) - i64::from(self.min_x_cm)).div_euclid(cell);
        let row = (i64::from(pos.z_cm) - i64::from(self.min_z_cm)).div_euclid(cell);
        if (0..i64::from(self.cols)).contains(&col) && (0..i64::from(self.rows)).contains(&row) {
            Some((col as u16, row as u16))
        } else {
            None
        }
    }

    pub fn cell_visited(&self, col: u16, row: u16) -> bool {
        if col >= self.cols || row >= self.rows {
            return false;
        }
        let idx = usize::from(row) * usize::from(self.cols) + usize::from(col);
        (self.bits[idx / 8] & (1 << (idx & 7))) != 0
    }

    fn set_cell(&mut self, col: u16, row: u16) -> bool {
        let idx = usize::from(row) * usize::from(self.cols) + usize::from(col);
        let mask = 1u8 << (idx & 7);
        let slot = &mut self.bits[idx / 8];
        if (*slot & mask) != 0 {
            false
        } else {
            *slot |= mask;
            true
        }
    }

    /// True if the explorer has walked within reveal radius of `pos`.
    pub fn is_walked(&self, pos: Position) -> bool {
        self.cell_at(pos)
            .is_some_and(|(col, row)| self.cell_visited(col, row))
    }

    /// True if `pos` has terrain/roads/landmarks revealed (either walked or region chart purchased).
    pub fn is_surveyed(&self, pos: Position) -> bool {
        self.charted || self.is_walked(pos)
    }

    /// Percentage of cells in this region revealed on foot (`0..=100`).
    pub fn revealed_percent(&self) -> u8 {
        let total = usize::from(self.cols) * usize::from(self.rows);
        if total == 0 {
            return 0;
        }
        let count: usize = self.bits.iter().map(|b| b.count_ones() as usize).sum();
        ((count.min(total) * 100) / total) as u8
    }

    /// Merge another bitset of identical dimensions into this grid (bitwise OR).
    pub fn merge_bits(&mut self, other: &[u8]) {
        if other.len() == self.bits.len() {
            for (dst, src) in self.bits.iter_mut().zip(other) {
                *dst |= *src;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Catalog;

    #[test]
    fn adr0064_c005_discovery_grid_reveals_bounded_circle_and_is_idempotent() {
        let catalog = Catalog::shipped().unwrap();
        let forest = catalog.region("outer-forest").unwrap();
        let mut grid = DiscoveryGrid::for_bounds(forest.bounds());
        assert!(grid.bits().len() <= MAX_DISCOVERY_BYTES);
        assert_eq!(grid.revealed_percent(), 0);

        let origin = Position::new(0, 0);
        assert!(!grid.is_walked(origin));
        assert!(!grid.is_surveyed(origin));

        // Repeating the reveal at the same position cannot uncover any new cells.
        assert!(grid.reveal_circle(origin, DISCOVERY_RADIUS_CM));
        assert!(!grid.reveal_circle(origin, DISCOVERY_RADIUS_CM));
        assert!(grid.is_walked(origin));
        assert!(grid.is_walked(Position::new(1_200, 0)));
        assert!(!grid.is_walked(Position::new(3_500, 0)));
        assert!(grid.revealed_percent() > 0 && grid.revealed_percent() < 50);

        // Buying the chart marks unwalked points surveyed without forging walked status.
        grid.set_charted(true);
        assert!(grid.is_surveyed(Position::new(3_500, 0)));
        assert!(!grid.is_walked(Position::new(3_500, 0)));
    }

    #[test]
    fn adr0064_c005_larger_radius_keeps_saved_exploration_and_chart_ownership() {
        let catalog = Catalog::shipped().unwrap();
        let bounds = catalog.region("outer-forest").unwrap().bounds();
        let origin = Position::new(0, 0);
        let previous_trail = Position::new(-2_200, -4_200);
        let outer_ring = Position::new(2_600, -200);
        let still_hidden = Position::new(3_400, -200);
        let mut saved = DiscoveryGrid::for_bounds(bounds);
        saved.reveal_circle(previous_trail, 2_000);
        saved.reveal_circle(origin, 2_000);
        saved.set_charted(true);
        assert!(!saved.is_walked(outer_ring));

        let mut restored = DiscoveryGrid::from_stored(
            bounds,
            saved.cols(),
            saved.rows(),
            saved.bits(),
            saved.charted(),
        );
        assert_eq!(restored.bits(), saved.bits());
        assert!(restored.charted());
        assert!(restored.reveal_circle(origin, DISCOVERY_RADIUS_CM));
        assert!(restored.is_walked(previous_trail));
        assert!(restored.is_walked(outer_ring));
        assert!(!restored.is_walked(still_hidden));
        assert!(!restored.reveal_circle(origin, DISCOVERY_RADIUS_CM));
    }

    #[test]
    fn adr0064_all_shipped_regions_fit_wire_bitset_and_have_positive_chart_costs() {
        let catalog = Catalog::shipped().unwrap();
        for region in catalog.regions() {
            let grid = DiscoveryGrid::for_bounds(region.bounds());
            assert!(
                grid.bits().len() <= MAX_DISCOVERY_BYTES,
                "region {} grid exceeds MAX_DISCOVERY_BYTES",
                region.key()
            );
            let cost = chart_cost_for(region);
            assert!(cost.tc_cost > 0 && cost.wood_cost > 0 && cost.fiber_cost > 0);
        }
    }
}
