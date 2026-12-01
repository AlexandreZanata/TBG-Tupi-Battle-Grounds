//! The procedural training totem (the gameplay target, not a forest asset).

use std::f32::consts::TAU;

use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};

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

fn blade_pair(faces: &mut Faces, start: Vec3, next: Vec3, tip: Vec3, color: Tint) {
    faces.face(start, next, tip, color);
    faces.face(start, tip, next, shade(color, 0.81));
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
