//! Contact broad-phase: a short-lived uniform grid over swept body bounds (ADR-0044).
//!
//! The region's 32 m `SpatialIndex` stays the AOI and replication index. This grid is
//! rebuilt every tick from the bodies' swept bounds in reusable buffers, so a pair is
//! found only when the two bodies share a cell, and it is reported once: by the single
//! cell holding the low corner of the two bounds' intersection.

use super::shape::Bounds;

/// Counters of one broad-phase pass, for benchmarks and capacity metrics.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GridStats {
    pub bodies: u32,
    pub occupied_cells: u32,
    /// Cell-mates tested, duplicates included.
    pub candidate_pairs: u32,
    /// Overlapping pairs met again in a second shared cell and skipped.
    pub duplicate_pairs: u32,
    /// Unique pairs whose bounds overlap, handed to the narrow phase.
    pub pairs: u32,
}

#[derive(Default)]
pub struct ContactGrid {
    /// (cell x, cell z, body) entries, sorted every build.
    entries: Vec<(i64, i64, u16)>,
    pairs: Vec<(u16, u16)>,
    stats: GridStats,
}

impl ContactGrid {
    /// Index `bounds` (one per body, in the caller's deterministic order) in square cells.
    pub fn build(&mut self, bounds: &[Bounds], cell_cm: i64) {
        self.build_filtered(bounds, |_| true, cell_cm);
    }

    /// Index only active (non-ghost) bodies in square cells, preventing O(k^2) broad-phase
    /// pair generation among crowded ghosts on anti-blocking pads.
    pub fn build_filtered(
        &mut self,
        bounds: &[Bounds],
        mut include: impl FnMut(usize) -> bool,
        cell_cm: i64,
    ) {
        self.entries.clear();
        self.pairs.clear();
        let cell_cm = cell_cm.max(1);
        let cell = |value: i64| value.div_euclid(cell_cm);
        let mut active_bodies = 0_u32;
        for (body, area) in bounds.iter().enumerate().take(usize::from(u16::MAX)) {
            if !include(body) {
                continue;
            }
            active_bodies += 1;
            for x in cell(area.min_x)..=cell(area.max_x) {
                for z in cell(area.min_z)..=cell(area.max_z) {
                    self.entries.push((x, z, body as u16));
                }
            }
        }
        self.entries.sort_unstable();
        let mut stats = GridStats {
            bodies: active_bodies,
            ..GridStats::default()
        };
        let mut start = 0;
        while start < self.entries.len() {
            let (x, z, _) = self.entries[start];
            let end = start
                + self.entries[start..]
                    .iter()
                    .take_while(|entry| entry.0 == x && entry.1 == z)
                    .count();
            stats.occupied_cells += 1;
            for first in start..end {
                for second in first + 1..end {
                    let (i, j) = (self.entries[first].2, self.entries[second].2);
                    stats.candidate_pairs += 1;
                    let (a, b) = (bounds[usize::from(i)], bounds[usize::from(j)]);
                    if !a.overlaps(b) {
                        continue;
                    }
                    let owner = (cell(a.min_x.max(b.min_x)), cell(a.min_z.max(b.min_z)));
                    if owner == (x, z) {
                        self.pairs.push((i.min(j), i.max(j)));
                    } else {
                        stats.duplicate_pairs += 1;
                    }
                }
            }
            start = end;
        }
        self.pairs.sort_unstable();
        stats.pairs = self.pairs.len() as u32;
        self.stats = stats;
    }

    /// Unique overlapping pairs `(i, j)` with `i < j`, sorted.
    pub fn pairs(&self) -> &[(u16, u16)] {
        &self.pairs
    }

    pub fn stats(&self) -> GridStats {
        self.stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: i64, z: i64, half: i64) -> Bounds {
        Bounds {
            min_x: x - half,
            min_z: z - half,
            max_x: x + half,
            max_z: z + half,
        }
    }

    #[test]
    fn pairs_across_cell_edges_and_negative_coordinates_are_found_once() {
        let mut grid = ContactGrid::default();
        let bodies = [
            square(-1, -1, 20),     // straddles four cells around the origin
            square(5, 5, 20),       // overlaps it in all four of them
            square(-300, -300, 20), // a negative cell, alone
            square(255, 0, 30),     // straddles x = 256
            square(258, 10, 10),    // overlaps the previous one
        ];
        grid.build(&bodies, 256);
        assert_eq!(grid.pairs(), &[(0, 1), (3, 4)]);
        let stats = grid.stats();
        assert_eq!(stats.pairs, 2);
        // Three of the first pair's four shared cells, one of the second pair's two.
        assert_eq!(stats.duplicate_pairs, 4, "{stats:?}");
        assert_eq!(stats.bodies, 5);
    }

    #[test]
    fn a_swept_fast_body_meets_what_lies_across_its_path() {
        let mut grid = ContactGrid::default();
        // A charge spans 600 cm in one tick and crosses two cells to reach a small body.
        let charge = Bounds {
            min_x: -50,
            min_z: -50,
            max_x: 600,
            max_z: 50,
        };
        grid.build(&[charge, square(520, 0, 15), square(520, 400, 15)], 256);
        assert_eq!(grid.pairs(), &[(0, 1)]);
    }

    #[test]
    fn the_same_bodies_give_the_same_pairs_in_any_input_order() {
        let mut grid = ContactGrid::default();
        let a = [square(0, 0, 40), square(50, 0, 40), square(100, 0, 40)];
        grid.build(&a, 200);
        let first = grid.pairs().to_vec();
        grid.build(&a, 400);
        assert_eq!(grid.pairs(), first.as_slice());
        assert_eq!(first, vec![(0, 1), (1, 2)]);
    }
}
