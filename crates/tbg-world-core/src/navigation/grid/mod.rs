//! Route planning grid construction and string-pulled corridor queries (ADR-0024, ADR-0026).

mod search;

#[cfg(test)]
mod tests;

pub(super) use search::{SearchBuffers, pull};

use super::{body::Body, walk::line_clear};
use crate::{Position, content::RegionDefinition};

pub(super) const CELL_CM: i32 = 25;

pub struct NavGrid {
    region: String,
    extent: i32,
    origin: Position,
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) open: Vec<bool>,
}

impl NavGrid {
    pub fn build(region: &RegionDefinition, extent: i32) -> Self {
        let bounds = region.bounds();
        let (min, max) = (bounds.min(), bounds.max());
        let width = (max.x_cm - min.x_cm) / CELL_CM + 1;
        let height = (max.z_cm - min.z_cm) / CELL_CM + 1;
        let mut grid = Self {
            region: region.key().to_owned(),
            extent,
            origin: min,
            width,
            height,
            open: vec![true; (width * height) as usize],
        };
        // A footprint only fails near an edge, an obstacle or water, so the
        // exact test runs only there (a full pass took about 20 ms).
        let reach = extent + CELL_CM;
        let edges = [
            (min, Position::new(max.x_cm, min.z_cm + reach)),
            (Position::new(min.x_cm, max.z_cm - reach), max),
            (min, Position::new(min.x_cm + reach, max.z_cm)),
            (Position::new(max.x_cm - reach, min.z_cm), max),
        ];
        let areas = region.obstacles().iter().chain(region.water()).map(|area| {
            (
                Position::new(area.min().x_cm - reach, area.min().z_cm - reach),
                Position::new(area.max().x_cm + reach, area.max().z_cm + reach),
            )
        });
        for (low, high) in edges.into_iter().chain(areas) {
            let (low, high) = (grid.clamped_cell(low), grid.clamped_cell(high));
            for z in low.1..=high.1 {
                for x in low.0..=high.0 {
                    let index = grid.index((x, z));
                    grid.open[index] = region.is_walkable(grid.center((x, z)), extent);
                }
            }
        }
        grid
    }

    pub fn matches(&self, region: &RegionDefinition, extent: i32) -> bool {
        self.region == region.key() && self.extent == extent
    }

    /// Straight legs from `from` to `to` around static geometry, ending at
    /// the reachable point nearest `to` (scenery trails use this).
    pub fn route(
        &self,
        region: &RegionDefinition,
        from: Position,
        to: Position,
    ) -> Option<Vec<Position>> {
        if line_clear(region, self.extent, from, to, &[], 0) {
            return Some(vec![to]);
        }
        let start = self.nearest_open(self.clamped_cell(from), &[])?;
        let goal = self.goal_cell(to, start, &[])?;
        let path = self.search(start, goal, &[], &[], &mut SearchBuffers::default());
        let mut points: Vec<Position> = path.cells.iter().map(|cell| self.center(*cell)).collect();
        if path.complete
            && self.cell(to) == Some(goal)
            && let Some(last) = points.last_mut()
        {
            *last = to;
        }
        Some(pull(from, &points, |a, b| {
            line_clear(region, self.extent, a, b, &[], 0)
        }))
    }

    /// Cells whose centers a body covers, sorted, for one search.
    pub(super) fn stamp(&self, bodies: &[Body], radius: i32) -> Vec<u32> {
        let mut blocked = Vec::new();
        for body in bodies {
            let reach = body.reach_cm() + radius;
            let low = self.clamped_cell(Position::new(
                body.center().x_cm - reach,
                body.center().z_cm - reach,
            ));
            let high = self.clamped_cell(Position::new(
                body.center().x_cm + reach,
                body.center().z_cm + reach,
            ));
            for z in low.1..=high.1 {
                for x in low.0..=high.0 {
                    if body.touches(self.center((x, z)), radius) {
                        blocked.push(self.index((x, z)) as u32);
                    }
                }
            }
        }
        blocked.sort_unstable();
        blocked.dedup();
        blocked
    }

    pub(super) fn cell(&self, position: Position) -> Option<(i32, i32)> {
        let cell = self.clamped_cell(position);
        let inside = (position.x_cm - self.origin.x_cm).div_euclid(CELL_CM) == cell.0
            && (position.z_cm - self.origin.z_cm).div_euclid(CELL_CM) == cell.1;
        inside.then_some(cell)
    }

    pub(super) fn clamped_cell(&self, position: Position) -> (i32, i32) {
        (
            (position.x_cm - self.origin.x_cm)
                .div_euclid(CELL_CM)
                .clamp(0, self.width - 1),
            (position.z_cm - self.origin.z_cm)
                .div_euclid(CELL_CM)
                .clamp(0, self.height - 1),
        )
    }

    pub(super) fn center(&self, (x, z): (i32, i32)) -> Position {
        Position::new(
            self.origin.x_cm + x * CELL_CM + CELL_CM / 2,
            self.origin.z_cm + z * CELL_CM + CELL_CM / 2,
        )
    }

    pub(super) fn is_free(&self, (x, z): (i32, i32), blocked: &[u32]) -> bool {
        (0..self.width).contains(&x)
            && (0..self.height).contains(&z)
            && self.open[self.index((x, z))]
            && blocked.binary_search(&(self.index((x, z)) as u32)).is_err()
    }

    pub(super) fn index(&self, (x, z): (i32, i32)) -> usize {
        (z * self.width + x) as usize
    }

    pub(super) fn cell_of(&self, index: usize) -> (i32, i32) {
        let index = index as i32;
        (index % self.width, index / self.width)
    }
}
