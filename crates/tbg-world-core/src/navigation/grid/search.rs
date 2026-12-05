//! Weighted octile A* cell search, open-cell snapping, and string-pulling (`ADR-0026`).

use std::{cmp::Reverse, collections::BinaryHeap};

use crate::Position;

use super::{CELL_CM, NavGrid};

/// Bounded search: the Outer Forest has about 300,000 cells; a failed or
/// partial search must not stall a frame.
const MAX_EXPANDED: usize = 30_000;
/// A greedy heuristic (weight 2) expands far fewer cells; string pulling
/// straightens the slightly longer cell paths it finds.
const HEURISTIC_WEIGHT: u32 = 2;
const HEURISTIC_DIVISOR: u32 = 1;
/// A goal on an obstacle snaps to the nearest open cell within this ring.
const SNAP_CELLS: i32 = 48;

/// Extra cost of entering a cell a yielding body covers (ADR-0044): three straight
/// steps, so a short detour around a body is preferred but a crowd that closes a
/// passage is pushed through instead of treated as a wall.
const YIELDING_CELL_COST: u32 = 30;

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

/// Per-cell search state reused between searches; a cell's entries are
/// valid only when its stamp matches the current search.
#[derive(Default)]
pub(in crate::navigation) struct SearchBuffers {
    cost: Vec<u32>,
    parent: Vec<u32>,
    stamp: Vec<u32>,
    closed: Vec<bool>,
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
                closed: vec![false; cells],
                search: 0,
                frontier: BinaryHeap::new(),
            };
        }
        self.search += 1;
        self.frontier.clear();
    }

    fn parent(&self, index: usize) -> Option<usize> {
        (self.stamp[index] == self.search && self.parent[index] != u32::MAX)
            .then_some(self.parent[index] as usize)
    }

    fn improve(&mut self, index: usize, cost: u32, parent: u32) -> bool {
        if self.stamp[index] == self.search && (self.closed[index] || self.cost[index] <= cost) {
            return false;
        }
        self.closed[index] = false;
        self.stamp[index] = self.search;
        self.cost[index] = cost;
        self.parent[index] = parent;
        true
    }
}

/// The result of one search: cells from start to the goal, or to the
/// reachable cell nearest the goal when it is cut off or too far.
pub(in crate::navigation) struct CellPath {
    pub cells: Vec<(i32, i32)>,
    /// The goal cell was reached.
    pub complete: bool,
    /// The search budget ran out before the goal or the whole reachable area.
    pub partial: bool,
}

impl NavGrid {
    /// The cell to search toward: `to`'s own cell when open, else among the
    /// open cells nearest it (within one cell of the nearest), the one
    /// closest to `start`: a click in the middle of a pond ends on the near
    /// shore, not across it. Distances run from the click itself, not from
    /// its cell: counted in whole cells, the half-cell offsets let the far
    /// side of a pen pass as "one cell" from its near side (N2).
    pub(in crate::navigation) fn goal_cell(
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
        let reach = |cell: (i32, i32)| {
            let at = self.center(cell);
            i64::from(at.x_cm - to.x_cm).pow(2) + i64::from(at.z_cm - to.z_cm).pow(2)
        };
        let limit = (reach(nearest).isqrt() + i64::from(CELL_CM)).pow(2);
        let rings = i32::try_from(limit.isqrt() / i64::from(CELL_CM)).unwrap_or(SNAP_CELLS) + 2;
        self.open_near(center, rings, blocked)
            .into_iter()
            .filter(|cell| reach(*cell) <= limit)
            .min_by_key(|cell| (octile(*cell, start), *cell))
    }

    pub(in crate::navigation) fn search(
        &self,
        start: (i32, i32),
        goal: (i32, i32),
        blocked: &[u32],
        yielding: &[u32],
        buffers: &mut SearchBuffers,
    ) -> CellPath {
        buffers.begin(self.open.len());
        let start_index = self.index(start);
        buffers.improve(start_index, 0, u32::MAX);
        buffers
            .frontier
            .push(Reverse((heuristic(start, goal), start_index as u32)));
        let mut best = (octile(start, goal), start_index);
        let mut expanded = 0;
        let mut partial = false;
        while let Some(Reverse((_, index))) = buffers.frontier.pop() {
            let index = index as usize;
            // A cheaper route can enqueue an open cell again. Only its first pop
            // expands neighbors and spends budget, even along a long fence.
            if buffers.closed[index] {
                continue;
            }
            buffers.closed[index] = true;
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
                let toll = if yielding.binary_search(&(next_index as u32)).is_ok() {
                    YIELDING_CELL_COST
                } else {
                    0
                };
                let next_cost = buffers.cost[index].saturating_add(step + toll);
                if buffers.improve(next_index, next_cost, index as u32) {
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
    pub(in crate::navigation) fn open_near(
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

    pub(super) fn nearest_open(&self, center: (i32, i32), blocked: &[u32]) -> Option<(i32, i32)> {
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
}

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
pub(in crate::navigation) fn pull(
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
