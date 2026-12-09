//! Low-poly primitives of the MID-layer far clusters (ADR-0068): flat-shaded faces, tapered
//! prisms, jittered lumps and blocks with vertex colours in linear light and no texture. The
//! per-kind recipes that assemble them live in `far_kinds`.

use std::f32::consts::TAU;

use bevy::prelude::*;

/// Triangles in model space: positions, normals and linear vertex colours, three per face.
#[derive(Default)]
pub(super) struct Shape {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub colors: Vec<[f32; 4]>,
}

/// A tiny deterministic stream for per-object variation.
pub(super) struct Dice(pub u64);

impl Dice {
    pub(super) fn unit(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / (1_u64 << 24) as f32
    }

    pub(super) fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

pub(super) fn rgb(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(r, g, b)
}

impl Shape {
    pub(super) fn face(&mut self, a: Vec3, b: Vec3, c: Vec3, color: impl Fn(Vec3, Vec3) -> Vec3) {
        let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
        for p in [a, b, c] {
            self.positions.push(p);
            self.normals.push(normal);
            self.colors.push(color(p, normal).extend(1.0).to_array());
        }
    }

    /// A face with per-corner normals, for rounded masses that should not read as facets.
    fn smooth(&mut self, corners: [(Vec3, Vec3); 3], color: impl Fn(Vec3, Vec3) -> Vec3) {
        for (p, normal) in corners {
            self.positions.push(p);
            self.normals.push(normal);
            self.colors.push(color(p, normal).extend(1.0).to_array());
        }
    }

    /// A tapered prism with `sides` faces from `base` up `height`, open at the bottom.
    pub(super) fn prism(
        &mut self,
        base: Vec3,
        radii: (f32, f32),
        height: f32,
        sides: usize,
        color: impl Fn(Vec3, Vec3) -> Vec3 + Copy,
    ) {
        let ring = |radius: f32, y: f32, i: usize| {
            let angle = i as f32 / sides as f32 * TAU;
            base + Vec3::new(angle.cos() * radius, y, angle.sin() * radius)
        };
        let top = base + Vec3::Y * height;
        for i in 0..sides {
            let (a, b) = (ring(radii.0, 0.0, i), ring(radii.0, 0.0, i + 1));
            let (c, d) = (ring(radii.1, height, i), ring(radii.1, height, i + 1));
            self.face(a, c, b, color);
            if radii.1 > 0.01 {
                self.face(b, c, d, color);
                self.face(c, top, d, color);
            }
        }
    }

    /// A lumpy crown: an icosahedron with jittered radii, flattened by `squash`.
    pub(super) fn lump(
        &mut self,
        center: Vec3,
        radius: f32,
        squash: f32,
        dice: &mut Dice,
        color: impl Fn(Vec3, Vec3) -> Vec3 + Copy,
    ) {
        let t = (1.0 + 5.0_f32.sqrt()) * 0.5;
        let raw = [
            (-1.0, t, 0.0),
            (1.0, t, 0.0),
            (-1.0, -t, 0.0),
            (1.0, -t, 0.0),
            (0.0, -1.0, t),
            (0.0, 1.0, t),
            (0.0, -1.0, -t),
            (0.0, 1.0, -t),
            (t, 0.0, -1.0),
            (t, 0.0, 1.0),
            (-t, 0.0, -1.0),
            (-t, 0.0, 1.0),
        ];
        let points: Vec<Vec3> = raw
            .iter()
            .map(|&(x, y, z)| {
                let unit = Vec3::new(x, y, z).normalize();
                let r = radius * dice.range(0.78, 1.18);
                center + Vec3::new(unit.x * r, unit.y * r * squash, unit.z * r)
            })
            .collect();
        const FACES: [[usize; 3]; 20] = [
            [0, 11, 5],
            [0, 5, 1],
            [0, 1, 7],
            [0, 7, 10],
            [0, 10, 11],
            [1, 5, 9],
            [5, 11, 4],
            [11, 10, 2],
            [10, 7, 6],
            [7, 1, 8],
            [3, 9, 4],
            [3, 4, 2],
            [3, 2, 6],
            [3, 6, 8],
            [3, 8, 9],
            [4, 9, 5],
            [2, 4, 11],
            [6, 2, 10],
            [8, 6, 7],
            [9, 8, 1],
        ];
        // Normals of the unjittered ellipsoid: crowns and stones shade as soft masses.
        let normal =
            |p: Vec3| ((p - center) * Vec3::new(squash, 1.0, squash)).normalize_or(Vec3::Y);
        for [a, b, c] in FACES {
            let (a, b, c) = (points[a], points[b], points[c]);
            // Jitter can tip a face; keep every winding facing away from the centre.
            let corners = if (b - a).cross(c - a).dot((a + b + c) / 3.0 - center) < 0.0 {
                [a, c, b]
            } else {
                [a, b, c]
            };
            self.smooth(corners.map(|p| (p, normal(p))), color);
        }
    }

    /// Stacked rings of jittered radius (`rings` holds height and radius pairs from the foot
    /// up), closed by a jittered cap: a weathered rock mass instead of a machined prism.
    pub(super) fn crag(
        &mut self,
        rings: &[(f32, f32)],
        sides: usize,
        dice: &mut Dice,
        color: impl Fn(Vec3, Vec3) -> Vec3 + Copy,
    ) {
        let lobes: Vec<f32> = (0..sides).map(|_| dice.range(0.82, 1.16)).collect();
        let point = |(y, radius): (f32, f32), i: usize, wobble: f32| {
            let angle = (i % sides) as f32 / sides as f32 * TAU;
            let r = radius * lobes[i % sides] * wobble;
            Vec3::new(angle.cos() * r, y, angle.sin() * r)
        };
        let wobbles: Vec<f32> = rings.iter().map(|_| dice.range(0.92, 1.08)).collect();
        for (k, pair) in rings.windows(2).enumerate() {
            for i in 0..sides {
                let (a, b) = (
                    point(pair[0], i, wobbles[k]),
                    point(pair[0], i + 1, wobbles[k]),
                );
                let (c, d) = (
                    point(pair[1], i, wobbles[k + 1]),
                    point(pair[1], i + 1, wobbles[k + 1]),
                );
                self.face(a, c, b, color);
                self.face(b, c, d, color);
            }
        }
        let Some(&last) = rings.last() else {
            return;
        };
        let top = Vec3::Y * (last.0 + last.1 * dice.range(0.02, 0.12));
        let rim = wobbles[rings.len() - 1];
        for i in 0..sides {
            self.face(point(last, i, rim), top, point(last, i + 1, rim), color);
        }
    }

    pub(super) fn block(
        &mut self,
        min: Vec3,
        max: Vec3,
        color: impl Fn(Vec3, Vec3) -> Vec3 + Copy,
    ) {
        let corner = |x: bool, y: bool, z: bool| {
            Vec3::new(
                if x { max.x } else { min.x },
                if y { max.y } else { min.y },
                if z { max.z } else { min.z },
            )
        };
        let quads = [
            [
                corner(false, false, true),
                corner(true, false, true),
                corner(true, true, true),
                corner(false, true, true),
            ],
            [
                corner(true, false, false),
                corner(false, false, false),
                corner(false, true, false),
                corner(true, true, false),
            ],
            [
                corner(true, false, true),
                corner(true, false, false),
                corner(true, true, false),
                corner(true, true, true),
            ],
            [
                corner(false, false, false),
                corner(false, false, true),
                corner(false, true, true),
                corner(false, true, false),
            ],
            [
                corner(false, true, true),
                corner(true, true, true),
                corner(true, true, false),
                corner(false, true, false),
            ],
        ];
        for [a, b, c, d] in quads {
            self.face(a, b, c, color);
            self.face(a, c, d, color);
        }
    }
}
