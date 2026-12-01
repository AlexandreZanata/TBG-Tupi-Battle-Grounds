//! Route planning over a region grid (ADR-0024, ADR-0026).
//!
//! A grid marks where a footprint fits. A* finds a cell path and string
//! pulling keeps only the turns, so a route is a few straight legs. Animal
//! bodies can be stamped over the grid for one search. When the goal
//! cannot be reached, the search ends at the reachable cell nearest it.

use std::{cmp::Reverse, collections::BinaryHeap};

use super::{body::Body, walk::line_clear};
use crate::{Position, content::RegionDefinition};

pub(super) const CELL_CM: i32 = 25;
/// Bounded search: the Outer Forest has about 300,000 cells; a failed or
/// partial search must not stall a frame.
const MAX_EXPANDED: usize = 30_000;
/// A greedy heuristic (weight 2) expands far fewer cells; string pulling
/// straightens the slightly longer cell paths it finds.
const HEURISTIC_WEIGHT: u32 = 2;
const HEURISTIC_DIVISOR: u32 = 1;
/// A goal on an obstacle snaps to the nearest open cell within this ring.
const SNAP_CELLS: i32 = 48;

pub struct NavGrid {
    region: String,
    extent: i32,
    origin: Position,
    width: i32,
    height: i32,
    open: Vec<bool>,
}

/// Per-cell search state reused between searches; a cell's entries are
/// valid only when its stamp matches the current search.
#[derive(Default)]
pub(super) struct SearchBuffers {
    cost: Vec<u32>,
    parent: Vec<u32>,
    stamp: Vec<u32>,
    search: u32,
    frontier: BinaryHeap<Reverse<(u32, u32)>>,
}

impl SearchBuffers {
    fn begin(&mut self, cells: usize) {
        if self.stamp.len() != cells || self.search == u32::MAX {
            *self = Self {
                cost: vec![0; cells],
                parent: vec![0; cells],
                stamp: vec![0; cells],
                search: 0,
                frontier: BinaryHeap::new(),
            };
        }
        self.search += 1;
        self.frontier.clear();
    }

    fn cost(&self, index: usize) -> u32 {
        if self.stamp[index] == self.search {
            self.cost[index]
        } else {
            u32::MAX
        }
    }

    fn parent(&self, index: usize) -> Option<usize> {
        (self.stamp[index] == self.search && self.parent[index] != u32::MAX)
            .then_some(self.parent[index] as usize)
    }

    fn set(&mut self, index: usize, cost: u32, parent: u32) {
        self.stamp[index] = self.search;
        self.cost[index] = cost;
        self.parent[index] = parent;
    }
}

/// The result of one search: cells from start to the goal, or to the
/// reachable cell nearest the goal when it is cut off or too far.
pub(super) struct CellPath {
    pub cells: Vec<(i32, i32)>,
    /// The goal cell was reached.
    pub complete: bool,
    /// The search budget ran out before the goal or the whole reachable area.
    pub partial: bool,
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
        let path = self.search(start, goal, &[], &mut SearchBuffers::default());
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

    /// The cell to search toward: `to`'s own cell when open, else among the
    /// open cells nearest it (within one cell of the nearest), the one
    /// closest to `start`: a click in the middle of a pond ends on the near
    /// shore, not across it.
    pub(super) fn goal_cell(
        &self,
        to: Position,
        start: (i32, i32),
        blocked: &[u32],
    ) -> Option<(i32, i32)> {
        if let Some(cell) = self.cell(to).filter(|cell| self.is_free(*cell, blocked)) {
            return Some(cell);
        }
        let center = self.clamped_cell(to);
        let nearest = self.nearest_open(center, blocked)?;
        let reach = |cell: (i32, i32)| (cell.0 - center.0).pow(2) + (cell.1 - center.1).pow(2);
        let limit = (reach(nearest).isqrt() + 1).pow(2);
        let rings = limit.isqrt() + 1;
        self.open_near(center, rings, blocked)
            .into_iter()
            .filter(|cell| reach(*cell) <= limit)
            .min_by_key(|cell| (octile(*cell, start), *cell))
    }

    pub(super) fn search(
        &self,
        start: (i32, i32),
        goal: (i32, i32),
        blocked: &[u32],
        buffers: &mut SearchBuffers,
    ) -> CellPath {
        buffers.begin(self.open.len());
        let start_index = self.index(start);
        buffers.set(start_index, 0, u32::MAX);
        buffers
            .frontier
            .push(Reverse((heuristic(start, goal), start_index as u32)));
        let mut best = (octile(start, goal), start_index);
        let mut expanded = 0;
        let mut partial = false;
        while let Some(Reverse((_, index))) = buffers.frontier.pop() {
            let index = index as usize;
            let cell = self.cell_of(index);
            if cell == goal {
                return CellPath {
                    cells: self.unwind(buffers, index),
                    complete: true,
                    partial: false,
                };
            }
            best = best.min((octile(cell, goal), index));
            expanded += 1;
            if expanded > MAX_EXPANDED {
                partial = true;
                break;
            }
            for (dx, dz, step) in NEIGHBORS {
                let next = (cell.0 + dx, cell.1 + dz);
                // No corner cutting: a diagonal needs both side cells free.
                if !self.is_free(next, blocked)
                    || (dx != 0 && dz != 0)
                        && (!self.is_free((cell.0 + dx, cell.1), blocked)
                            || !self.is_free((cell.0, cell.1 + dz), blocked))
                {
                    continue;
                }
                let next_index = self.index(next);
                let next_cost = buffers.cost(index).saturating_add(step);
                if next_cost < buffers.cost(next_index) {
                    buffers.set(next_index, next_cost, index as u32);
                    buffers.frontier.push(Reverse((
                        next_cost + heuristic(next, goal),
                        next_index as u32,
                    )));
                }
            }
        }
        CellPath {
            cells: self.unwind(buffers, best.1),
            complete: false,
            partial,
        }
    }

    fn unwind(&self, buffers: &SearchBuffers, mut index: usize) -> Vec<(i32, i32)> {
        let mut cells = vec![self.cell_of(index)];
        while let Some(parent) = buffers.parent(index) {
            index = parent;
            cells.push(self.cell_of(index));
        }
        cells.reverse();
        cells
    }

    /// Open cells by increasing distance from `center`, ring by ring.
    pub(super) fn open_near(
        &self,
        center: (i32, i32),
        rings: i32,
        blocked: &[u32],
    ) -> Vec<(i32, i32)> {
        let mut cells: Vec<(i32, i32)> = (-rings..=rings)
            .flat_map(|dx| (-rings..=rings).map(move |dz| (center.0 + dx, center.1 + dz)))
            .filter(|cell| self.is_free(*cell, blocked))
            .collect();
        cells.sort_by_key(|cell| {
            (
                (cell.0 - center.0).pow(2) + (cell.1 - center.1).pow(2),
                *cell,
            )
        });
        cells
    }

    fn nearest_open(&self, center: (i32, i32), blocked: &[u32]) -> Option<(i32, i32)> {
        (0..=SNAP_CELLS).find_map(|ring| {
            (-ring..=ring)
                .flat_map(|dx| (-ring..=ring).map(move |dz| (dx, dz)))
                .filter(|(dx, dz)| dx.abs() == ring || dz.abs() == ring)
                .map(|(dx, dz)| (center.0 + dx, center.1 + dz))
                .filter(|cell| self.is_free(*cell, blocked))
                .min_by_key(|cell| {
                    (
                        (cell.0 - center.0).pow(2) + (cell.1 - center.1).pow(2),
                        *cell,
                    )
                })
        })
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

/// Keep only the points needed to walk straight legs: from each anchor,
/// jump to a far point the leg test accepts, found by galloping ahead and
/// then bisecting, so a long path costs a few line tests per leg instead of
/// one per cell. Neighboring cells always pass, so no needed turn is skipped.
pub(super) fn pull(
    from: Position,
    points: &[Position],
    mut clear: impl FnMut(Position, Position) -> bool,
) -> Vec<Position> {
    let mut route = Vec::new();
    let mut anchor = from;
    let mut index = 0;
    let last = points.len().saturating_sub(1);
    while index < points.len() {
        let furthest = if clear(anchor, points[last]) {
            last
        } else {
            // `low` is accepted (or the neighbor), `high` is refused.
            let (mut low, mut high, mut stride) = (index, last, 1);
            while index + stride < high {
                if clear(anchor, points[index + stride]) {
                    low = index + stride;
                    stride *= 2;
                } else {
                    high = index + stride;
                }
            }
            while high - low > 1 {
                let middle = (low + high) / 2;
                if clear(anchor, points[middle]) {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            low
        };
        route.push(points[furthest]);
        anchor = points[furthest];
        index = furthest + 1;
    }
    route
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_matches_the_exact_footprint_test_everywhere() {
        let catalog = crate::navigation::tests::catalog();
        for key in ["outer-forest", "capital"] {
            let region = catalog.region(key).unwrap();
            for extent in [40, 67, 150] {
                let grid = NavGrid::build(region, extent);
                for z in 0..grid.height {
                    for x in 0..grid.width {
                        let exact = region.is_walkable(grid.center((x, z)), extent);
                        assert_eq!(grid.is_free((x, z), &[]), exact, "{key} {extent} {x} {z}");
                    }
                }
            }
        }
    }

    #[test]
    fn routes_around_an_obstacle_with_straight_legs() {
        let catalog = crate::navigation::tests::catalog();
        let forest = catalog.region("outer-forest").unwrap();
        let extent = catalog.mount().footprint_half_extent_cm();
        let grid = NavGrid::build(forest, extent);
        // The first authored obstacle spans x -2500..-1950, z 800..1550.
        let from = Position::new(-2900, 1150);
        let to = Position::new(-1500, 1150);
        assert!(!line_clear(forest, extent, from, to, &[], 0));
        let route = grid.route(forest, from, to).unwrap();
        assert_eq!(route.last(), Some(&to));
        assert!(route.len() >= 2, "the route turns around the obstacle");
        let mut anchor = from;
        for point in route {
            assert!(line_clear(forest, extent, anchor, point, &[], 0));
            anchor = point;
        }
    }
}
