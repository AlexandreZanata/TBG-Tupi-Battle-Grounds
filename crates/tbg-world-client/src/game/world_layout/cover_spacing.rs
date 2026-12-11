//! Exact local spacing queries over cover positions accepted by the layout builder.

use std::collections::HashMap;

use bevy::prelude::{IVec2, Vec2};

const CELL_M: f32 = 2.0;

/// Kept only while building a region; the finished layout stores its placements.
#[derive(Default)]
pub(super) struct CoverSpacing {
    cells: HashMap<IVec2, Vec<Vec2>>,
}

impl CoverSpacing {
    pub(super) fn insert(&mut self, at: Vec2) {
        self.cells.entry(cell(at)).or_default().push(at);
    }

    pub(super) fn has_within(&self, at: Vec2, distance_squared: f32) -> bool {
        self.candidates(at, distance_squared)
            .any(|other| other.distance_squared(at) < distance_squared)
    }

    fn candidates(&self, at: Vec2, distance_squared: f32) -> impl Iterator<Item = &Vec2> {
        let center = cell(at);
        // Round out to whole cells and retain a border when the reach lies exactly
        // on a cell boundary. The original strict distance test decides membership.
        let reach = distance_squared.sqrt().next_up();
        let extent = (reach / CELL_M).floor() as i32 + 1;
        (center.y - extent..=center.y + extent)
            .flat_map(move |y| {
                (center.x - extent..=center.x + extent).map(move |x| IVec2::new(x, y))
            })
            .filter_map(|key| self.cells.get(&key))
            .flatten()
    }
}

fn cell(at: Vec2) -> IVec2 {
    (at / CELL_M).floor().as_ivec2()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_strict_linear_spacing_across_cell_edges() {
        let points = [
            Vec2::new(-4.0, -2.0),
            Vec2::new(-2.0, -0.001),
            Vec2::new(-0.001, 0.0),
            Vec2::new(0.001, 2.0),
            Vec2::new(2.0, 1.999),
            Vec2::new(4.0, -2.0),
        ];
        let mut grid = CoverSpacing::default();
        for at in points {
            grid.insert(at);
        }
        for at in points.into_iter().chain([
            Vec2::new(-4.0, 0.0),
            Vec2::new(-2.0, 0.001),
            Vec2::new(2.0, 0.0),
            Vec2::new(6.4, -2.0),
            Vec2::new(20.0, 20.0),
        ]) {
            let nearest = points
                .iter()
                .map(|point| point.distance_squared(at))
                .fold(f32::MAX, f32::min);
            for limit in [
                0.0,
                0.12,
                0.36,
                2.4_f32 * 2.4,
                nearest.next_down().max(0.0),
                nearest,
                nearest.next_up(),
            ] {
                let expected = points
                    .iter()
                    .any(|point| point.distance_squared(at) < limit);
                assert_eq!(grid.has_within(at, limit), expected, "{at:?}, {limit}");
            }
        }
    }

    #[test]
    fn sequential_scatter_matches_linear() {
        for (seed, width, height) in [(1_u64, 180.0, 180.0), (2, 104.0, 104.0), (3, 132.0, 140.0)] {
            let area = width * height;
            let attempts = (area / 5.5) as usize + (area / 26.0) as usize;
            let mut random = seed;
            let mut unit = || {
                random = random
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                (random >> 40) as f32 / (1_u32 << 24) as f32
            };
            let mut grid = CoverSpacing::default();
            let mut points: Vec<Vec2> = Vec::new();
            for _ in 0..attempts {
                let at = (Vec2::new(unit(), unit()) - 0.5) * Vec2::new(width, height);
                let expected = points.iter().any(|point| point.distance_squared(at) < 0.12);
                assert_eq!(grid.has_within(at, 0.12), expected);
                if !expected {
                    grid.insert(at);
                    points.push(at);
                    // The placement consumes a random scale before the next candidate.
                    let _ = unit();
                }
            }
        }
    }
}
