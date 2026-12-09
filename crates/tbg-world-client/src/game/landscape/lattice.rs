//! The walkable floor as a one-metre height lattice (ADR-0068): sampled with the same triangle
//! split as the ground mesh so a foot, a root and the rendered surface agree exactly, and
//! limited to a maximum slope by a lowering-only chamfer pass.

use bevy::prelude::*;

/// Heights on integer metre coordinates from `min` (inclusive), `size` points per axis.
#[derive(Clone, Debug)]
pub(super) struct Lattice {
    min: IVec2,
    size: IVec2,
    heights: Vec<f32>,
}

impl Lattice {
    /// A lattice that covers `area` with whole metres on every side.
    pub(super) fn covering(area: Rect, mut height: impl FnMut(Vec2) -> f32) -> Self {
        let min = area.min.floor().as_ivec2();
        let max = area.max.ceil().as_ivec2();
        let size = (max - min + 1).max(IVec2::ONE);
        let mut heights = Vec::with_capacity((size.x * size.y) as usize);
        for z in 0..size.y {
            for x in 0..size.x {
                heights.push(height((min + IVec2::new(x, z)).as_vec2()));
            }
        }
        Self { min, size, heights }
    }

    fn index(&self, x: i32, z: i32) -> usize {
        let x = x.clamp(0, self.size.x - 1);
        let z = z.clamp(0, self.size.y - 1);
        (z * self.size.x + x) as usize
    }

    fn get(&self, x: i32, z: i32) -> f32 {
        self.heights[self.index(x, z)]
    }

    /// The rendered surface at `at`: each one-metre cell is split along the diagonal from
    /// its `(1, 0)` to its `(0, 1)` corner, exactly as `world_dressing::ground_mesh` indexes it.
    pub(super) fn sample(&self, at: Vec2) -> f32 {
        let local = at - self.min.as_vec2();
        let cell = local.floor();
        let (x, z) = (cell.x as i32, cell.y as i32);
        let (fx, fz) = (local.x - cell.x, local.y - cell.y);
        let (h00, h10, h01) = (self.get(x, z), self.get(x + 1, z), self.get(x, z + 1));
        if fx + fz <= 1.0 {
            h00 + fx * (h10 - h00) + fz * (h01 - h00)
        } else {
            let h11 = self.get(x + 1, z + 1);
            h11 + (1.0 - fx) * (h01 - h11) + (1.0 - fz) * (h10 - h11)
        }
    }

    /// Lower every point until no lattice neighbour (orthogonal or diagonal) rises faster than
    /// `rise_per_m`. Two chamfer sweeps give the largest such surface below the input, so a
    /// point only moves where a slope was too steep and nothing is ever raised.
    pub(super) fn limit_slope(&mut self, rise_per_m: f32) {
        let (straight, diagonal) = (rise_per_m, rise_per_m * std::f32::consts::SQRT_2);
        let (w, h) = (self.size.x, self.size.y);
        let forward = [
            (-1, 0, straight),
            (-1, -1, diagonal),
            (0, -1, straight),
            (1, -1, diagonal),
        ];
        for z in 0..h {
            for x in 0..w {
                self.relax(x, z, &forward);
            }
        }
        let backward = [
            (1, 0, straight),
            (1, 1, diagonal),
            (0, 1, straight),
            (-1, 1, diagonal),
        ];
        for z in (0..h).rev() {
            for x in (0..w).rev() {
                self.relax(x, z, &backward);
            }
        }
    }

    /// Raise the ground around the `seed` points into embankments no steeper than
    /// `rise_per_m`, so a following [`Self::limit_slope`] never has to lower a seed: a level
    /// tread on a hillside gets a fill bank on its downhill side instead of a tilted surface.
    /// Points where `fixed` holds keep their height.
    pub(super) fn embank(
        &mut self,
        seed: impl Fn(Vec2) -> bool,
        fixed: impl Fn(Vec2) -> bool,
        rise_per_m: f32,
    ) {
        let (straight, diagonal) = (rise_per_m, rise_per_m * std::f32::consts::SQRT_2);
        let (w, h) = (self.size.x, self.size.y);
        let at = |x: i32, z: i32| (self.min + IVec2::new(x, z)).as_vec2();
        let mut cone: Vec<f32> = (0..h)
            .flat_map(|z| (0..w).map(move |x| (x, z)))
            .map(|(x, z)| {
                if seed(at(x, z)) {
                    self.get(x, z)
                } else {
                    f32::MIN
                }
            })
            .collect();
        let sweeps = [
            [
                (-1, 0, straight),
                (-1, -1, diagonal),
                (0, -1, straight),
                (1, -1, diagonal),
            ],
            [
                (1, 0, straight),
                (1, 1, diagonal),
                (0, 1, straight),
                (-1, 1, diagonal),
            ],
        ];
        for (pass, neighbours) in sweeps.iter().enumerate() {
            for step in 0..w * h {
                let index = if pass == 0 { step } else { w * h - 1 - step };
                let (x, z) = (index % w, index / w);
                for &(dx, dz, cost) in neighbours {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx >= 0 && nz >= 0 && nx < w && nz < h {
                        let from = cone[(nz * w + nx) as usize] - cost;
                        let here = &mut cone[index as usize];
                        *here = here.max(from);
                    }
                }
            }
        }
        for z in 0..h {
            for x in 0..w {
                let index = (z * w + x) as usize;
                if !fixed(at(x, z)) {
                    self.heights[index] = self.heights[index].max(cone[index]);
                }
            }
        }
    }

    fn relax(&mut self, x: i32, z: i32, neighbours: &[(i32, i32, f32); 4]) {
        let here = self.index(x, z);
        let mut value = self.heights[here];
        for &(dx, dz, cost) in neighbours {
            let (nx, nz) = (x + dx, z + dz);
            if nx < 0 || nz < 0 || nx >= self.size.x || nz >= self.size.y {
                continue;
            }
            value = value.min(self.get(nx, nz) + cost);
        }
        self.heights[here] = value;
    }

    /// The steepest rise between lattice neighbours inside `area`, per metre.
    #[cfg(test)]
    pub(super) fn steepest(&self, area: Rect) -> f32 {
        let mut worst = 0.0_f32;
        for z in 0..self.size.y {
            for x in 0..self.size.x {
                let at = (self.min + IVec2::new(x, z)).as_vec2();
                if !area.contains(at) {
                    continue;
                }
                for (dx, dz, run) in [(1, 0, 1.0), (0, 1, 1.0), (1, 1, std::f32::consts::SQRT_2)] {
                    let next = (self.min + IVec2::new(x + dx, z + dz)).as_vec2();
                    if area.contains(next) {
                        let rise = (self.get(x + dx, z + dz) - self.get(x, z)).abs();
                        worst = worst.max(rise / run);
                    }
                }
            }
        }
        worst
    }

    #[cfg(test)]
    pub(super) fn range(&self) -> (f32, f32) {
        self.heights
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), h| (lo.min(*h), hi.max(*h)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_matches_the_lattice_points_and_the_mesh_diagonal() {
        let lattice = Lattice::covering(
            Rect::from_corners(Vec2::splat(-3.0), Vec2::splat(3.0)),
            |at| at.x * 0.3 + at.y * at.y * 0.1,
        );
        for x in -3..=3 {
            for z in -3..=3 {
                let at = Vec2::new(x as f32, z as f32);
                assert!((lattice.sample(at) - (at.x * 0.3 + at.y * at.y * 0.1)).abs() < 1e-5);
            }
        }
        // On the diagonal both triangles give the mean of the two shared corners.
        let mid = lattice.sample(Vec2::new(0.5, 0.5));
        let corners = (lattice.get(4, 3) + lattice.get(3, 4)) * 0.5;
        assert!((mid - corners).abs() < 1e-5);
    }

    #[test]
    fn the_limiter_only_lowers_and_bounds_every_neighbour_slope() {
        let spike = |at: Vec2| if at.length() < 0.5 { 3.0 } else { 0.0 };
        let mut lattice = Lattice::covering(
            Rect::from_corners(Vec2::splat(-6.0), Vec2::splat(6.0)),
            spike,
        );
        lattice.limit_slope(0.1);
        assert!(
            lattice.steepest(Rect::from_corners(Vec2::splat(-6.0), Vec2::splat(6.0))) <= 0.1 + 1e-5
        );
        let (lo, hi) = lattice.range();
        assert!(lo >= 0.0 && hi <= 0.1 + 1e-5, "{lo} {hi}");
    }
}
