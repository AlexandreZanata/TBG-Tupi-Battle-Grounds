//! Low-poly forest surfaces and five reusable prop meshes with vertex color.

use std::f32::consts::TAU;

use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};

use super::{Forest, Kind, Seed};

type Tint = [f32; 4];

struct Faces {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<Tint>,
}

impl Faces {
    fn with_triangles(count: usize) -> Self {
        Self {
            points: Vec::with_capacity(count * 3),
            normals: Vec::with_capacity(count * 3),
            colors: Vec::with_capacity(count * 3),
        }
    }

    fn triangle(&mut self, points: [Vec3; 3], colors: [Tint; 3]) {
        let normal = (points[1] - points[0]).cross(points[2] - points[0]);
        if normal.length_squared() < 0.000_001 {
            return;
        }
        self.points.extend(points.map(|point| point.to_array()));
        self.normals.extend([normal.normalize().to_array(); 3]);
        self.colors.extend(colors);
    }

    fn face(&mut self, a: Vec3, b: Vec3, c: Vec3, tint: Tint) {
        self.triangle([a, b, c], [tint; 3]);
    }

    fn top_quad(&mut self, points: [Vec3; 4], colors: [Tint; 4]) {
        let [a, b, c, d] = points;
        let [ca, cb, cc, cd] = colors;
        if (b - a).cross(c - a).y < 0.0 {
            self.triangle([a, c, b], [ca, cc, cb]);
            self.triangle([a, d, c], [ca, cd, cc]);
        } else {
            self.triangle([a, b, c], [ca, cb, cc]);
            self.triangle([a, c, d], [ca, cc, cd]);
        }
    }

    fn tapered(&mut self, start: Vec3, end: Vec3, radii: [f32; 2], sides: usize, color: Tint) {
        let axis = (end - start).normalize();
        let reference = if axis.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let u = reference.cross(axis).normalize();
        let v = axis.cross(u);
        let ring = |i: usize| {
            let angle = TAU * i as f32 / sides as f32;
            u * angle.cos() + v * angle.sin()
        };
        for index in 0..sides {
            let a = ring(index);
            let b = ring(index + 1);
            let low_a = start + radii[0] * a;
            let low_b = start + radii[0] * b;
            let high_a = end + radii[1] * a;
            let high_b = end + radii[1] * b;
            let tint = shade(color, 0.88 + 0.17 * (index % 3) as f32 / 2.0);
            self.face(low_a, low_b, high_b, tint);
            self.face(low_a, high_b, high_a, tint);
            self.face(start, low_b, low_a, shade(tint, 0.7));
            self.face(end, high_a, high_b, shade(tint, 1.12));
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
    }
}

fn tint(rgb: [u8; 3]) -> Tint {
    let [r, g, b] = rgb.map(|v| f32::from(v) / 255.0);
    let linear = Color::srgb(r, g, b).to_linear();
    [linear.red, linear.green, linear.blue, 1.0]
}

fn shade(color: Tint, brightness: f32) -> Tint {
    let [r, g, b, a] = color;
    [r * brightness, g * brightness, b * brightness, a]
}

fn mix(a: Tint, b: Tint, amount: f32) -> Tint {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * amount)
}

fn terrain_point(forest: &Forest, at: Vec2, offset: f32) -> Vec3 {
    Vec3::new(at.x, forest.height(at.x, at.y) + offset, at.y)
}

fn ground_tint(forest: &Forest) -> impl Fn(Vec2) -> Tint + '_ {
    let moss = tint([61, 91, 54]);
    let sunlit_grass = tint([125, 136, 68]);
    let rock = tint([98, 92, 73]);
    move |at: Vec2| {
        let grass = (0.53
            + 0.21 * (at.x * 0.23 + at.y * 0.17).sin()
            + 0.14 * (at.x * 0.83 - at.y * 0.48).sin())
        .clamp(0.0, 1.0);
        let border =
            super::ease((at.abs().max_element() - forest.layout.half_extent_m + 4.0) / 8.0);
        mix(mix(moss, sunlit_grass, grass), rock, border * 0.85)
    }
}

pub(super) fn ground(forest: &Forest) -> Mesh {
    let divisions = 66;
    let mut surface = Faces::with_triangles(2 * divisions * divisions);
    let range = forest.layout.half_extent_m + 8.0;
    let step = 2.0 * range / divisions as f32;
    let color = ground_tint(forest);
    for z in 0..divisions {
        for x in 0..divisions {
            let a = Vec2::new(-range + x as f32 * step, -range + z as f32 * step);
            let corners = [
                a,
                a + Vec2::Y * step,
                a + Vec2::splat(step),
                a + Vec2::X * step,
            ];
            surface.top_quad(
                corners.map(|at| terrain_point(forest, at, 0.0)),
                corners.map(&color),
            );
        }
    }
    surface.mesh()
}

pub(super) fn path(forest: &Forest) -> Mesh {
    let edge = tint([112, 121, 68]);
    let shoulder = tint([171, 136, 78]);
    let soil = tint([213, 163, 96]);
    let compact = tint([183, 131, 73]);
    let rows = [-1.0, -0.84, -0.42, 0.0, 0.39, 0.82, 1.0];
    let center = [edge, shoulder, soil, compact, soil, shoulder, edge];
    let points = &forest.trail;
    let mut surface = Faces::with_triangles(points.len() * (rows.len() - 1) * 2);
    let slice = |index: usize| {
        let a = points[index.saturating_sub(1)];
        let b = points[(index + 1).min(points.len() - 1)];
        let along = (b - a).normalize_or_zero();
        let side = Vec2::new(-along.y, along.x);
        let width =
            forest.layout.trail_half_width_m * (1.0 + 0.10 * (points[index].y * 0.54).sin());
        rows.map(|band| points[index] + side * width * band)
    };
    for index in 0..points.len() - 1 {
        let left = slice(index);
        let right = slice(index + 1);
        for band in 0..rows.len() - 1 {
            let corners = [left[band], left[band + 1], right[band + 1], right[band]];
            let start = 1.0 + 0.07 * (index as f32 * 1.9).sin();
            let end = 1.0 + 0.07 * ((index + 1) as f32 * 1.9).sin();
            surface.top_quad(
                corners.map(|at| terrain_point(forest, at, 0.037)),
                [
                    shade(center[band], start),
                    shade(center[band + 1], start),
                    shade(center[band + 1], end),
                    shade(center[band], end),
                ],
            );
        }
    }
    surface.mesh()
}

pub(super) fn training_pad(forest: &Forest) -> Mesh {
    let center = Vec2::from_array(forest.layout.clearing.center);
    let radius = forest.layout.clearing.radius_m;
    let grass = ground_tint(forest);
    let loam = tint([143, 115, 75]);
    let dry_soil = tint([170, 145, 105]);
    let sides = 28;
    let rings = [0.22, 0.46, 0.71, 1.0];
    let mut surface = Faces::with_triangles(sides * (2 * rings.len() - 1));
    let vertex = |index: usize, fraction: f32| {
        let angle = (index % sides) as f32 * TAU / sides as f32;
        let ripples = 1.0
            + 0.064 * (angle * 3.0 + 0.8).sin()
            + 0.051 * (angle * 5.0).sin()
            + 0.032 * (angle * 9.0 - 1.3).cos();
        let at = center + Vec2::from_angle(angle) * radius * fraction * ripples;
        let mottling = 0.49
            + 0.26 * (at.x * 1.13 + at.y * 0.62).sin()
            + 0.19 * (at.x * 0.55 - at.y * 1.48).cos();
        let coverage = super::ease((1.0 - fraction) / 0.61);
        let soil = mix(loam, dry_soil, mottling);
        // Sink the grassy rim into the terrain and leave the trail visible over the clearing.
        let position = terrain_point(forest, at, coverage * 0.037 - 0.010);
        (position, mix(grass(at), soil, coverage))
    };
    let (center_point, center_tint) = vertex(0, 0.0);
    for index in 0..sides {
        let (next, next_tint) = vertex(index + 1, rings[0]);
        let (current, current_tint) = vertex(index, rings[0]);
        surface.triangle(
            [center_point, next, current],
            [center_tint, next_tint, current_tint],
        );
        for band in rings.windows(2) {
            let corners = [
                vertex(index, band[0]),
                vertex(index + 1, band[0]),
                vertex(index + 1, band[1]),
                vertex(index, band[1]),
            ];
            surface.top_quad(
                corners.map(|vertex| vertex.0),
                corners.map(|vertex| vertex.1),
            );
        }
    }
    surface.mesh()
}

pub(super) fn prop_mesh(kind: Kind) -> Mesh {
    let mut faces = Faces::with_triangles(240);
    match kind {
        Kind::Tree => tree(&mut faces),
        Kind::Rock => stone(&mut faces),
        Kind::Shrub => shrub(&mut faces),
        Kind::Fern => fern(&mut faces),
        Kind::Grass => grass(&mut faces),
    }
    faces.mesh()
}

fn tree(faces: &mut Faces) {
    let bark = tint([91, 69, 46]);
    let light_bark = tint([114, 83, 50]);
    let base = Vec3::new(0.0, -0.04, 0.0);
    let middle = Vec3::new(0.05, 2.1, -0.07);
    let upper = Vec3::new(-0.12, 4.8, 0.0);
    faces.tapered(base, Vec3::Y * 0.45, [0.32, 0.22], 7, bark);
    faces.tapered(Vec3::Y * 0.45, middle, [0.22, 0.19], 7, light_bark);
    faces.tapered(middle, upper, [0.19, 0.095], 7, bark);
    let forks = [
        (Vec3::new(-1.14, 4.4, -0.20), [60, 110, 67]),
        (Vec3::new(0.92, 4.72, -0.58), [78, 132, 72]),
        (Vec3::new(0.39, 4.35, 0.89), [61, 116, 78]),
        (Vec3::new(-0.28, 5.38, 0.14), [94, 143, 73]),
    ];
    for (index, (bough, color)) in forks.into_iter().enumerate() {
        let joint = middle.lerp(upper, 0.33 + index as f32 * 0.08);
        faces.tapered(joint, bough, [0.12, 0.055], 6, bark);
        let shade = tint(color);
        blob(
            faces,
            bough + Vec3::Y * 0.20,
            Vec3::new(1.16, 0.85, 1.07),
            shade,
            10 + index as u64,
        );
        blob(
            faces,
            bough + Vec3::new(-0.24, 0.54, 0.23),
            Vec3::new(0.70, 0.58, 0.72),
            shade,
            71 + index as u64,
        );
    }
    for root in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
        faces.tapered(
            Vec3::Y * 0.28,
            root * 0.63 + Vec3::Y * 0.015,
            [0.15, 0.04],
            5,
            bark,
        );
    }
}

fn stone(faces: &mut Faces) {
    blob(
        faces,
        Vec3::new(0.02, 0.43, 0.0),
        Vec3::new(0.94, 0.72, 0.78),
        tint([107, 114, 108]),
        357,
    );
    blob(
        faces,
        Vec3::new(-0.19, 0.72, -0.15),
        Vec3::new(0.61, 0.36, 0.57),
        tint([116, 122, 104]),
        253,
    );
    blob(
        faces,
        Vec3::new(0.29, 0.74, 0.1),
        Vec3::new(0.26, 0.07, 0.24),
        tint([92, 115, 59]),
        1345,
    );
}

fn shrub(faces: &mut Faces) {
    for (index, center) in [
        Vec3::new(-0.31, 0.34, 0.19),
        Vec3::new(0.0, 0.48, -0.13),
        Vec3::new(0.33, 0.35, 0.14),
    ]
    .into_iter()
    .enumerate()
    {
        blob(
            faces,
            center,
            Vec3::new(0.46, 0.41, 0.44),
            tint([69 + 8 * index as u8, 116 + 6 * index as u8, 61]),
            16 + index as u64,
        );
    }
    let berry = tint([214, 144, 59]);
    for (index, at) in [
        Vec3::new(-0.38, 0.56, 0.36),
        Vec3::new(-0.12, 0.69, 0.12),
        Vec3::new(0.35, 0.52, 0.36),
    ]
    .into_iter()
    .enumerate()
    {
        blob(faces, at, Vec3::splat(0.041), berry, 91 + index as u64);
    }
}

fn fern(faces: &mut Faces) {
    let leaf = tint([84, 136, 62]);
    let rib = tint([152, 175, 83]);
    for index in 0..7 {
        let angle = index as f32 * TAU / 7.0;
        let outward = Vec3::new(angle.cos(), 0.0, -angle.sin());
        let across = Vec3::Y.cross(outward);
        let height = 0.62 + 0.09 * (index % 4) as f32;
        let origin = Vec3::Y * 0.07;
        let crest = outward * 0.56 + Vec3::Y * height;
        let tip = outward * 1.02 + Vec3::Y * (height * 0.67);
        faces.tapered(origin, crest, [0.017, 0.009], 3, rib);
        faces.tapered(crest, tip, [0.009, 0.004], 3, rib);
        for blade in 1_u8..7 {
            let ratio = f32::from(blade) / 7.0;
            let joint = if ratio < 0.5 {
                origin.lerp(crest, ratio * 2.0)
            } else {
                crest.lerp(tip, (ratio - 0.5) * 2.0)
            };
            let width = (0.03 + 0.26 * (ratio * std::f32::consts::PI).sin()) * (1.0 - ratio * 0.45);
            for side in [-1.0, 1.0] {
                let reach = joint
                    + across * width * side
                    + outward * (0.14 - 0.07 * ratio)
                    + Vec3::Y * 0.028;
                blade_pair(
                    faces,
                    joint,
                    joint + outward * 0.094,
                    reach,
                    shade(leaf, 0.88 + ratio * 0.2),
                );
            }
        }
    }
}

fn grass(faces: &mut Faces) {
    let color = tint([127, 150, 61]);
    for i in 0..8 {
        let phase = i as f32 * 1.86;
        let yaw = Vec3::new(phase.cos(), 0.0, phase.sin());
        let perpendicular = Vec3::Y.cross(yaw);
        let start = yaw * (0.04 + (i % 3) as f32 * 0.056);
        let tip = start
            + yaw * (0.09 + (i % 3) as f32 * 0.045)
            + Vec3::Y * (0.20 + (i % 4) as f32 * 0.063);
        blade_pair(
            faces,
            start - perpendicular * 0.035,
            start + perpendicular * 0.035,
            tip,
            shade(color, 0.89 + 0.06 * (i % 4) as f32),
        );
    }
}

fn blade_pair(faces: &mut Faces, start: Vec3, next: Vec3, tip: Vec3, color: Tint) {
    faces.face(start, next, tip, color);
    faces.face(start, tip, next, shade(color, 0.81));
}

fn blob(faces: &mut Faces, center: Vec3, scale: Vec3, color: Tint, seed: u64) {
    let mut rng = Seed(seed);
    let count = 8;
    let levels = [(-0.61, 0.68), (-0.02, 1.0), (0.54, 0.74)];
    let mut rings = [[Vec3::ZERO; 8]; 3];
    for (row, (y, radius)) in levels.into_iter().enumerate() {
        for col in 0..count {
            let phase = (col as f32 + if row == 1 { 0.37 } else { 0.0 }) * TAU / count as f32;
            let irregular = radius * (0.85 + rng.unit() * 0.25);
            rings[row][col] = center
                + scale
                    * Vec3::new(
                        phase.cos() * irregular,
                        y + 0.13 * (rng.unit() - 0.5),
                        -phase.sin() * irregular,
                    );
        }
    }
    let bottom = center - Vec3::Y * scale.y * 0.72;
    let top = center + Vec3::new(-0.13 * scale.x, 0.94 * scale.y, 0.09 * scale.z);
    for col in 0..count {
        let next = (col + 1) % count;
        faces.face(bottom, rings[0][next], rings[0][col], shade(color, 0.67));
        faces.face(top, rings[2][col], rings[2][next], shade(color, 1.10));
        for row in 0..2 {
            let tint = shade(color, 0.83 + row as f32 * 0.12 + 0.13 * rng.unit());
            faces.face(rings[row][col], rings[row][next], rings[row + 1][col], tint);
            faces.face(
                rings[row][next],
                rings[row + 1][next],
                rings[row + 1][col],
                shade(tint, 0.96),
            );
        }
    }
}

pub(super) fn training_target() -> Mesh {
    let mut faces = Faces::with_triangles(380);
    let wood = tint([139, 88, 42]);
    let edge = tint([82, 54, 41]);
    let ochre = tint([220, 155, 66]);
    let dark_teal = tint([24, 90, 78]);
    let enamel = tint([53, 177, 147]);
    // A timber post holds angled shields on both sides for any camera yaw.
    faces.tapered(Vec3::ZERO, Vec3::Y * 0.28, [0.38, 0.31], 8, edge);
    faces.tapered(Vec3::Y * 0.18, Vec3::Y * 1.68, [0.22, 0.17], 7, wood);
    faces.tapered(Vec3::Y * 1.56, Vec3::Y * 1.78, [0.20, 0.055], 7, ochre);
    for y in [0.34, 0.43, 0.52, 1.42, 1.51] {
        faces.tapered(Vec3::Y * y, Vec3::Y * (y + 0.03), [0.228, 0.228], 7, edge);
    }
    for z in [-1.0, 1.0] {
        let back = Vec3::new(0.0, 0.98, z * 0.20);
        let front = Vec3::new(0.0, 0.98, z * 0.29);
        faces.tapered(back, front, [0.47, 0.43], 8, edge);
        faces.tapered(front, front + Vec3::Z * z * 0.04, [0.40, 0.38], 8, ochre);
        let inlay = front + Vec3::Z * z * 0.043;
        faces.tapered(
            inlay,
            inlay + Vec3::Z * z * 0.03,
            [0.28, 0.27],
            8,
            dark_teal,
        );
        let center = inlay + Vec3::Z * z * 0.035;
        let [x, y, z] = center.to_array();
        let upper = Vec3::new(x, y + 0.22, z);
        let lower = Vec3::new(x, y - 0.22, z);
        let left = Vec3::new(x - 0.16, y, z);
        let right = Vec3::new(x + 0.16, y, z);
        blade_pair(&mut faces, upper, left, lower, enamel);
        blade_pair(&mut faces, upper, lower, right, shade(enamel, 1.15));
    }
    faces.mesh()
}
