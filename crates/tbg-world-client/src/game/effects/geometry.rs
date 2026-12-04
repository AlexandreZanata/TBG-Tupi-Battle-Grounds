//! Small vertex-colored flight silhouettes. The local nose points down -Z.

use std::f32::consts::TAU;

use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};

#[derive(Default)]
struct Triangles {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Triangles {
    fn face(&mut self, a: Vec3, b: Vec3, c: Vec3, colors: [[f32; 4]; 3]) {
        self.points
            .extend([a.to_array(), b.to_array(), c.to_array()]);
        self.colors.extend(colors);
    }

    fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_computed_flat_normals()
    }
}

pub(super) fn bolt(arrow: bool) -> Mesh {
    let mut mesh = Triangles::default();
    let wood = [0.30, 0.13, 0.043, 1.0];
    let iron = [0.47, 0.62, 0.66, 1.0];
    let quill = [0.88, 0.73, 0.48, 1.0];
    let band = [0.061, 0.092, 0.088, 1.0];
    for i in 0..6 {
        let radial = |n: i32| {
            let angle = TAU * n as f32 / 6.0;
            Vec3::new(angle.cos(), angle.sin(), 0.0)
        };
        let a = radial(i);
        let b = radial(i + 1);
        let tail = Vec3::Z * if arrow { 0.44 } else { 0.25 };
        let neck = -Vec3::Z * 0.16;
        mesh.face(
            0.012 * a + tail,
            0.012 * b + neck,
            0.012 * b + tail,
            [wood; 3],
        );
        mesh.face(
            0.012 * a + tail,
            0.012 * a + neck,
            0.012 * b + neck,
            [wood; 3],
        );
        mesh.face(
            a * 0.028 + neck,
            -Vec3::Z * 0.26,
            b * 0.028 + neck,
            [iron; 3],
        );
        if i % 2 == 0 {
            let root = a * 0.011 + Vec3::Z * 0.06;
            let tip = a * if arrow { 0.081 } else { 0.056 } + tail * 0.88;
            let notch = a * 0.029 + tail * 0.80;
            let foot = a * 0.011 + tail * 0.96;
            mesh.face(root, tip, notch, [quill, quill, band]);
            mesh.face(root, notch, foot, [quill, band, band]);
        }
    }
    mesh.finish()
}

/// Ground-plane perimeter for a radial stomp or a front/rear half-circle.
pub(super) fn warning_ring(half: bool) -> Mesh {
    let mut mesh = Triangles::default();
    let arc = if half {
        std::f32::consts::PI
    } else {
        std::f32::consts::TAU
    };
    let point = |i: usize| {
        let angle = i as f32 / 48.0 * arc - arc * 0.5;
        Vec3::new(angle.sin(), 0.0, angle.cos())
    };
    for i in 0..48 {
        let (a, b) = (point(i), point(i + 1));
        mesh.face(a, b, b * 0.94, [[1.0; 4]; 3]);
        mesh.face(a, b * 0.94, a * 0.94, [[1.0; 4]; 3]);
    }
    mesh.finish()
}

/// Crossed ribbons with tapered ends stay visible from grazing camera angles.
pub(super) fn streak() -> Mesh {
    let mut mesh = Triangles::default();
    let white = [1.0; 4];
    let clear = [1.0, 1.0, 1.0, 0.0];
    for axis in [Vec3::X, Vec3::Y] {
        let l = -axis * 0.5;
        let r = axis * 0.5;
        mesh.face(l, -Vec3::Z * 0.32, r, [white, clear, white]);
        mesh.face(l, r, Vec3::Z * 0.68, [white, white, clear]);
    }
    mesh.finish()
}

/// A bright collar at Z=0 and fading, tapered tongues down -Z. The root never leaves the bore.
pub(super) fn flare() -> Mesh {
    let mut mesh = Triangles::default();
    let root = [1.0, 0.98, 0.88, 0.97];
    let hot = [1.0, 0.83, 0.50, 0.90];
    let tip = [1.0, 0.38, 0.10, 0.0];
    for axis in [Vec3::X, Vec3::Y] {
        let l = -axis * 0.17;
        let r = axis * 0.17;
        let left = -axis * 0.50 - Vec3::Z * 0.13;
        let right = axis * 0.50 - Vec3::Z * 0.13;
        mesh.face(l, r, right, [root, root, hot]);
        mesh.face(l, right, left, [root, hot, hot]);
        mesh.face(left, right, Vec3::NEG_Z, [hot, hot, tip]);
    }
    mesh.finish()
}

/// A crescent of disturbed air behind the departing fletching.
pub(super) fn snap() -> Mesh {
    let mut mesh = Triangles::default();
    let curve = |u: f32| Vec3::new(u, 0.04 * (u * 3.0).cos(), 0.27 * u * u);
    for i in 0..12 {
        let edge = |j: i32| {
            let u = j as f32 / 6.0 - 1.0;
            let center = curve(u);
            let width = Vec3::Z * (0.021 * (1.0 - u * u));
            let c = [0.77, 0.90, 0.86, 0.54 * (1.0 - u * u)];
            (center - width, center + width, c)
        };
        let (a, b, c0) = edge(i);
        let (d, e, c1) = edge(i + 1);
        mesh.face(a, b, d, [c0, c0, c1]);
        mesh.face(d, b, e, [c1, c0, c1]);
    }
    mesh.finish()
}
