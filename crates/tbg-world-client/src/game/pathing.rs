//! Route planning for click-to-move (ADR-0024).
//!
//! A grid over the region marks where the local character's footprint fits.
//! A* finds a cell path and string pulling keeps only the turns, so a route
//! is a few straight legs walked at any heading. The server still checks
//! every step; this only chooses where to steer.

use std::{cmp::Reverse, collections::BinaryHeap};

use tbg_world_core::{Position, content::RegionDefinition};

const CELL_CM: i32 = 25;
/// Bounded search: a region has about 100,000 cells; routes in the preview
/// regions need far fewer, and a failed search must not stall a frame.
const MAX_EXPANDED: usize = 30_000;
/// A slightly greedy heuristic (weight 5/4) expands far fewer cells.
const HEURISTIC_WEIGHT: u32 = 5;
const HEURISTIC_DIVISOR: u32 = 4;
/// A click on an obstacle walks to the nearest free cell within this ring.
const SNAP_CELLS: i32 = 48;
const LINE_SAMPLE_CM: i64 = 10;

pub(super) struct NavGrid {
    region: String,
    extent: i32,
    origin: Position,
    width: i32,
    height: i32,
    open: Vec<bool>,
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
            open: Vec::with_capacity((width * height) as usize),
        };
        for z in 0..height {
            for x in 0..width {
                let open = region.is_walkable(grid.center((x, z)), extent);
                grid.open.push(open);
            }
        }
        grid
    }

    pub fn matches(&self, region: &RegionDefinition, extent: i32) -> bool {
        self.region == region.key() && self.extent == extent
    }

    /// Straight legs from `from` to `to`, ending at the reachable point nearest `to`.
    pub fn route(
        &self,
        region: &RegionDefinition,
        from: Position,
        to: Position,
    ) -> Option<Vec<Position>> {
        if line_clear(region, self.extent, from, to) {
            return Some(vec![to]);
        }
        let start = self.nearest_open(self.cell(from)?)?;
        let (goal, exact) = match self.cell(to).filter(|cell| self.is_open(*cell)) {
            Some(cell) => (cell, true),
            None => (self.nearest_open(self.clamped_cell(to))?, false),
        };
        // A goal the body cannot occupy (a target against water or rock)
        // usually still has a straight approach to its nearest free cell.
        if !exact && line_clear(region, self.extent, from, self.center(goal)) {
            return Some(vec![self.center(goal)]);
        }
        let cells = self.search(start, goal)?;
        let mut points: Vec<Position> = cells.into_iter().map(|cell| self.center(cell)).collect();
        if exact {
            if let Some(last) = points.last_mut() {
                *last = to;
            }
        }
        Some(pull(region, self.extent, from, &points))
    }

    fn search(&self, start: (i32, i32), goal: (i32, i32)) -> Option<Vec<(i32, i32)>> {
        let count = self.open.len();
        let mut cost = vec![u32::MAX; count];
        let mut parent = vec![u32::MAX; count];
        let mut frontier = BinaryHeap::new();
        let start_index = self.index(start);
        cost[start_index] = 0;
        frontier.push(Reverse((heuristic(start, goal), start_index as u32)));
        let mut expanded = 0;
        while let Some(Reverse((_, index))) = frontier.pop() {
            let index = index as usize;
            let cell = self.cell_of(index);
            if cell == goal {
                return Some(self.unwind(&parent, index));
            }
            expanded += 1;
            if expanded > MAX_EXPANDED {
                return None;
            }
            for (dx, dz, step) in NEIGHBORS {
                let next = (cell.0 + dx, cell.1 + dz);
                // No corner cutting: a diagonal needs both side cells open.
                if !self.is_open(next)
                    || (dx != 0 && dz != 0)
                        && (!self.is_open((cell.0 + dx, cell.1))
                            || !self.is_open((cell.0, cell.1 + dz)))
                {
                    continue;
                }
                let next_index = self.index(next);
                let next_cost = cost[index].saturating_add(step);
                if next_cost < cost[next_index] {
                    cost[next_index] = next_cost;
                    parent[next_index] = index as u32;
                    frontier.push(Reverse((
                        next_cost + heuristic(next, goal),
                        next_index as u32,
                    )));
                }
            }
        }
        None
    }

    fn unwind(&self, parent: &[u32], mut index: usize) -> Vec<(i32, i32)> {
        let mut cells = vec![self.cell_of(index)];
        while parent[index] != u32::MAX {
            index = parent[index] as usize;
            cells.push(self.cell_of(index));
        }
        cells.reverse();
        cells
    }

    fn nearest_open(&self, center: (i32, i32)) -> Option<(i32, i32)> {
        (0..=SNAP_CELLS).find_map(|ring| {
            (-ring..=ring)
                .flat_map(|dx| (-ring..=ring).map(move |dz| (dx, dz)))
                .filter(|(dx, dz)| dx.abs() == ring || dz.abs() == ring)
                .map(|(dx, dz)| (center.0 + dx, center.1 + dz))
                .filter(|cell| self.is_open(*cell))
                .min_by_key(|cell| (cell.0 - center.0).pow(2) + (cell.1 - center.1).pow(2))
        })
    }

    fn cell(&self, position: Position) -> Option<(i32, i32)> {
        let cell = self.clamped_cell(position);
        let inside = (position.x_cm - self.origin.x_cm) / CELL_CM == cell.0
            && (position.z_cm - self.origin.z_cm) / CELL_CM == cell.1;
        inside.then_some(cell)
    }

    fn clamped_cell(&self, position: Position) -> (i32, i32) {
        (
            ((position.x_cm - self.origin.x_cm) / CELL_CM).clamp(0, self.width - 1),
            ((position.z_cm - self.origin.z_cm) / CELL_CM).clamp(0, self.height - 1),
        )
    }

    fn center(&self, (x, z): (i32, i32)) -> Position {
        Position::new(
            self.origin.x_cm + x * CELL_CM + CELL_CM / 2,
            self.origin.z_cm + z * CELL_CM + CELL_CM / 2,
        )
    }

    fn is_open(&self, (x, z): (i32, i32)) -> bool {
        (0..self.width).contains(&x)
            && (0..self.height).contains(&z)
            && self.open[self.index((x, z))]
    }

    fn index(&self, (x, z): (i32, i32)) -> usize {
        (z * self.width + x) as usize
    }

    fn cell_of(&self, index: usize) -> (i32, i32) {
        let index = index as i32;
        (index % self.width, index / self.width)
    }
}

const NEIGHBORS: [(i32, i32, u32); 8] = [
    (1, 0, 10),
    (-1, 0, 10),
    (0, 1, 10),
    (0, -1, 10),
    (1, 1, 14),
    (1, -1, 14),
    (-1, 1, 14),
    (-1, -1, 14),
];

fn heuristic(from: (i32, i32), to: (i32, i32)) -> u32 {
    octile(from, to) * HEURISTIC_WEIGHT / HEURISTIC_DIVISOR
}

fn octile(from: (i32, i32), to: (i32, i32)) -> u32 {
    let dx = from.0.abs_diff(to.0);
    let dz = from.1.abs_diff(to.1);
    10 * dx.max(dz) + 4 * dx.min(dz)
}

/// Keep only the points needed to walk straight legs.
fn pull(
    region: &RegionDefinition,
    extent: i32,
    from: Position,
    points: &[Position],
) -> Vec<Position> {
    let mut route = Vec::new();
    let mut anchor = from;
    let mut index = 0;
    while index < points.len() {
        let mut furthest = index;
        for candidate in (index..points.len()).rev() {
            if line_clear(region, extent, anchor, points[candidate]) {
                furthest = candidate;
                break;
            }
        }
        route.push(points[furthest]);
        anchor = points[furthest];
        index = furthest + 1;
    }
    route
}

/// The footprint fits at every sample along the segment.
pub(super) fn line_clear(
    region: &RegionDefinition,
    extent: i32,
    from: Position,
    to: Position,
) -> bool {
    let dx = i64::from(to.x_cm) - i64::from(from.x_cm);
    let dz = i64::from(to.z_cm) - i64::from(from.z_cm);
    let samples = (dx.abs().max(dz.abs()) / LINE_SAMPLE_CM).max(1);
    (0..=samples).all(|step| {
        let point = Position::new(
            (i64::from(from.x_cm) + dx * step / samples) as i32,
            (i64::from(from.z_cm) + dz * step / samples) as i32,
        );
        region.is_walkable(point, extent)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_around_an_obstacle_with_straight_legs() {
        let catalog = crate::game::catalog::load().unwrap();
        let forest = catalog.region("outer-forest").unwrap();
        let extent = catalog.mount().footprint_half_extent_cm();
        let grid = NavGrid::build(forest, extent);
        // The first authored obstacle spans x -2500..-1950, z 800..1550.
        let from = Position::new(-2900, 1150);
        let to = Position::new(-1500, 1150);
        assert!(!line_clear(forest, extent, from, to));
        let route = grid.route(forest, from, to).unwrap();
        assert_eq!(route.last(), Some(&to));
        assert!(route.len() >= 2, "the route turns around the obstacle");
        let mut anchor = from;
        for point in route {
            assert!(line_clear(forest, extent, anchor, point));
            anchor = point;
        }
    }
}
