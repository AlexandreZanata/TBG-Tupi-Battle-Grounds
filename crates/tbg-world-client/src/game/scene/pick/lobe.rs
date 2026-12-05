//! Anatomical pick lobes: ellipsoids fitted once to the vertices a joint carries, then placed by
//! the joint's live transform, so head, neck, trunk, legs, tail and crests follow the pose.

use bevy::{math::Affine3A, prelude::*};

use super::ray::unit_sphere_entry;

/// Fewest vertices a joint needs before it gets a lobe of its own.
const MIN_POINTS: usize = 8;
/// Share of a part's vertices its lobe must enclose.
const COVER: f32 = 0.92;
/// Extent percentile along each principal axis, so a stray vertex does not stretch a lobe.
const EDGE: f32 = 0.03;
/// A joint's vertices split in two when two boxes hold less than this share of one box.
const SPLIT_GAIN: f32 = 0.7;
/// The thinnest lobe half-axis, in model meters, so flat parts stay clickable.
const MIN_RADIUS: f32 = 0.025;
/// How far a lobe may swell past its axis extents to enclose `COVER` of its vertices.
const MAX_SWELL: f32 = 1.35;

/// An ellipsoid as the map from the unit sphere into its node's frame.
pub(super) type Lobe = Affine3A;

/// The lobes covering one joint's vertices: one ellipsoid, or two when the vertices fall into
/// two parts that one ellipsoid would bridge with air (a crest above a skull, a snout ahead of
/// it, a heavy thigh above a thin knee).
pub(super) fn fit(points: &[Vec3]) -> Vec<Lobe> {
    let parts = match split(points) {
        Some((low, high)) => vec![low, high],
        None => vec![points.to_vec()],
    };
    parts
        .iter()
        .filter_map(|part| Ellipsoid::enclosing(part))
        .map(|shape| shape.lobe())
        .collect()
}

/// The cut across one principal axis whose two boxes hold the least volume, when that volume
/// is clearly below one box around everything.
fn split(points: &[Vec3]) -> Option<(Vec<Vec3>, Vec<Vec3>)> {
    if points.len() < 2 * MIN_POINTS {
        return None;
    }
    let (mean, axes) = frame(points);
    let local: Vec<Vec3> = points
        .iter()
        .map(|point| axes.transpose() * (*point - mean))
        .collect();
    let mut order: Vec<usize> = (0..local.len()).collect();
    let mut best: Option<(f32, usize, usize)> = None;
    for k in 0..3 {
        order.sort_unstable_by(|a, b| local[*a][k].total_cmp(&local[*b][k]));
        let ahead = running_boxes(order.iter().map(|i| local[*i]));
        let behind = running_boxes(order.iter().rev().map(|i| local[*i]));
        for cut in MIN_POINTS..=order.len() - MIN_POINTS {
            let volume = box_volume(ahead[cut - 1]) + box_volume(behind[order.len() - cut - 1]);
            if best.is_none_or(|(least, ..)| volume < least) {
                best = Some((volume, k, cut));
            }
        }
    }
    let (volume, k, cut) = best?;
    let whole = box_volume(*running_boxes(local.iter().copied()).last()?);
    if volume >= SPLIT_GAIN * whole {
        return None;
    }
    order.sort_unstable_by(|a, b| local[*a][k].total_cmp(&local[*b][k]));
    let pick = |range: &[usize]| range.iter().map(|i| points[*i]).collect();
    Some((pick(&order[..cut]), pick(&order[cut..])))
}

/// The box around the first 1, 2, 3, ... points.
fn running_boxes(points: impl Iterator<Item = Vec3>) -> Vec<(Vec3, Vec3)> {
    let mut boxes = Vec::new();
    let mut span = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for point in points {
        span = (span.0.min(point), span.1.max(point));
        boxes.push(span);
    }
    boxes
}

fn box_volume((min, max): (Vec3, Vec3)) -> f32 {
    (max - min)
        .max(Vec3::splat(2.0 * MIN_RADIUS))
        .element_product()
}

/// Depth along `ray` where it enters the lobe placed in the world by `world_from_unit`, with
/// every half-axis grown by `grow` meters (the pick tolerance).
pub(super) fn entry(world_from_unit: Affine3A, ray: &Ray3d, grow: f32) -> Option<f32> {
    let mut placed = world_from_unit;
    if grow > 0.0 {
        for axis in [
            &mut placed.matrix3.x_axis,
            &mut placed.matrix3.y_axis,
            &mut placed.matrix3.z_axis,
        ] {
            let length = axis.length();
            if length > 1e-6 {
                *axis *= 1.0 + grow / length;
            }
        }
    }
    if placed.matrix3.determinant().abs() < 1e-12 {
        return None;
    }
    let unit_from_world = placed.inverse();
    unit_sphere_entry(
        unit_from_world.transform_point3(ray.origin),
        unit_from_world.transform_vector3(*ray.direction),
    )
}

/// The largest half-axis of a placed lobe, in world meters.
pub(super) fn reach_of(world_from_unit: &Affine3A) -> f32 {
    let m = world_from_unit.matrix3;
    m.x_axis
        .length()
        .max(m.y_axis.length())
        .max(m.z_axis.length())
}

#[derive(Clone, Copy, Debug)]
struct Ellipsoid {
    center: Vec3,
    /// Orthonormal principal axes as columns.
    axes: Mat3,
    radii: Vec3,
}

impl Ellipsoid {
    fn enclosing(points: &[Vec3]) -> Option<Self> {
        if points.len() < MIN_POINTS {
            return None;
        }
        let (mean, axes) = frame(points);
        let (mut low, mut high) = (Vec3::ZERO, Vec3::ZERO);
        let mut along: Vec<f32> = Vec::with_capacity(points.len());
        for k in 0..3 {
            let axis = axes.col(k);
            along.clear();
            along.extend(points.iter().map(|point| (*point - mean).dot(axis)));
            along.sort_unstable_by(f32::total_cmp);
            low[k] = percentile(&along, EDGE);
            high[k] = percentile(&along, 1.0 - EDGE);
        }
        let mut shape = Self {
            center: mean + axes * ((low + high) * 0.5),
            axes,
            radii: ((high - low) * 0.5).max(Vec3::splat(MIN_RADIUS)),
        };
        // Axis extents cut the corners of a blocky part: swell until COVER of it is inside.
        let mut reach: Vec<f32> = points.iter().map(|point| shape.reach(*point)).collect();
        reach.sort_unstable_by(f32::total_cmp);
        shape.radii *= percentile(&reach, COVER).clamp(1.0, MAX_SWELL);
        Some(shape)
    }

    /// Normalized distance of a point from the center: 1 on the surface.
    fn reach(&self, point: Vec3) -> f32 {
        ((self.axes.transpose() * (point - self.center)) / self.radii).length()
    }

    fn lobe(&self) -> Lobe {
        Affine3A::from_mat3_translation(self.axes * Mat3::from_diagonal(self.radii), self.center)
    }
}

/// Mean and principal axes of a point set.
fn frame(points: &[Vec3]) -> (Vec3, Mat3) {
    let count = points.len() as f32;
    let mean = points.iter().copied().sum::<Vec3>() / count;
    let covariance = points.iter().fold(Mat3::ZERO, |sum, point| {
        sum + outer(*point - mean, *point - mean)
    }) * (1.0 / count);
    (mean, principal_axes(covariance))
}

fn outer(a: Vec3, b: Vec3) -> Mat3 {
    Mat3::from_cols(a * b.x, a * b.y, a * b.z)
}

fn percentile(sorted: &[f32], q: f32) -> f32 {
    sorted[((sorted.len() - 1) as f32 * q).round() as usize]
}

/// Orthonormal principal axes of a covariance, largest spread first (power iteration and one
/// deflation: an approximate frame still bounds the points, only less tightly).
fn principal_axes(covariance: Mat3) -> Mat3 {
    let first = dominant(covariance, Vec3::new(0.57, 0.62, 0.54));
    let deflated = covariance - outer(first, first) * first.dot(covariance * first);
    let seed = first.any_orthonormal_vector();
    let mut second = dominant(deflated, seed);
    second = (second - first * second.dot(first)).normalize_or(seed);
    Mat3::from_cols(first, second, first.cross(second))
}

fn dominant(matrix: Mat3, seed: Vec3) -> Vec3 {
    let mut vector = seed;
    for _ in 0..32 {
        let next = matrix * vector;
        let length = next.length();
        if length < 1e-9 {
            break;
        }
        vector = next / length;
    }
    vector.normalize_or(Vec3::X)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(min: Vec3, max: Vec3, steps: usize) -> Vec<Vec3> {
        let mut points = Vec::new();
        for i in 0..=steps {
            for j in 0..=steps {
                for k in 0..=steps {
                    let t = Vec3::new(i as f32, j as f32, k as f32) / steps as f32;
                    points.push(min + (max - min) * t);
                }
            }
        }
        points
    }

    #[test]
    fn a_long_snout_gets_a_long_lobe_that_rays_hit_along_its_length_only() {
        // A 0.8 m snout along +Z, 0.2 m wide and 0.3 m tall.
        let points = grid(Vec3::new(-0.1, 1.35, 0.0), Vec3::new(0.1, 1.65, 0.8), 6);
        let lobes = fit(&points);
        assert_eq!(lobes.len(), 1);
        let down = |x: f32, z: f32| Ray3d::new(Vec3::new(x, 5.0, z), Dir3::NEG_Y);
        for z in [0.05, 0.4, 0.75] {
            let depth = entry(lobes[0], &down(0.0, z), 0.0).expect("on the snout");
            assert!((3.2..3.5).contains(&depth), "{z}: {depth}");
        }
        assert!(entry(lobes[0], &down(0.0, 1.05), 0.0).is_none());
        assert!(entry(lobes[0], &down(0.3, 0.4), 0.0).is_none());
        // The tolerance only widens it by the grown amount.
        assert!(entry(lobes[0], &down(0.18, 0.4), 0.1).is_some());
        assert!(entry(lobes[0], &down(0.35, 0.4), 0.1).is_none());
    }

    /// The surface vertices of a box, as a mesh has them.
    fn shell(min: Vec3, max: Vec3, steps: usize) -> Vec<Vec3> {
        grid(min, max, steps)
            .into_iter()
            .filter(|p| (p.cmple(min + 1e-4).any()) || (p.cmpge(max - 1e-4).any()))
            .collect()
    }

    #[test]
    fn a_crest_standing_clear_of_the_head_gets_its_own_lobe() {
        let mut points = shell(Vec3::new(-0.15, 1.0, -0.2), Vec3::new(0.15, 1.3, 0.2), 8);
        points.extend(shell(
            Vec3::new(-0.02, 1.4, -0.1),
            Vec3::new(0.02, 1.7, 0.1),
            2,
        ));
        let lobes = fit(&points);
        assert_eq!(lobes.len(), 2, "head and crest");
        let along = |x: f32, y: f32| Ray3d::new(Vec3::new(x, y, 3.0), Dir3::NEG_Z);
        let hits = |ray: Ray3d| lobes.iter().any(|lobe| entry(*lobe, &ray, 0.0).is_some());
        assert!(hits(along(0.0, 1.6)), "crest");
        assert!(hits(along(0.0, 1.15)), "head");
        // Air beside the crest stays empty.
        assert!(!hits(along(0.12, 1.5)));
        assert!(!hits(along(0.3, 1.65)));
    }

    #[test]
    fn a_lobe_follows_its_joint() {
        let lobes = fit(&grid(Vec3::splat(-0.2), Vec3::splat(0.2), 4));
        let joint = Affine3A::from_scale_rotation_translation(
            Vec3::splat(2.0),
            Quat::from_rotation_y(1.0),
            Vec3::new(10.0, 0.0, 0.0),
        );
        let ray = Ray3d::new(Vec3::new(10.0, 5.0, 0.0), Dir3::NEG_Y);
        let depth = entry(joint * lobes[0], &ray, 0.0).expect("moved with the joint");
        assert!(depth > 4.0 && depth < 4.8, "{depth}");
        assert!(entry(lobes[0], &ray, 0.0).is_none());
    }
}
