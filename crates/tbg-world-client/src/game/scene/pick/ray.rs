//! Ray tests used by picking: unit sphere entry, slab boxes, bounding spheres and segments.

use bevy::prelude::*;

/// Ray parameter where `origin + t * direction` enters the unit sphere, clamped to zero when
/// the origin is already inside; `None` when it misses or the sphere lies behind.
pub(super) fn unit_sphere_entry(origin: Vec3, direction: Vec3) -> Option<f32> {
    let a = direction.length_squared();
    if a < 1e-12 {
        return None;
    }
    let b = origin.dot(direction);
    let c = origin.length_squared() - 1.0;
    let disc = b * b - a * c;
    if disc < 0.0 {
        return None;
    }
    let root = disc.sqrt();
    ((-b + root) / a >= 0.0).then(|| ((-b - root) / a).max(0.0))
}

/// Depth where the ray enters the sphere, or zero from inside it.
pub(super) fn sphere_entry(ray: &Ray3d, center: Vec3, radius: f32) -> Option<f32> {
    unit_sphere_entry(
        (ray.origin - center) / radius.max(1e-4),
        *ray.direction / radius.max(1e-4),
    )
}

/// Depth where the ray enters an axis-aligned box it starts outside of. A box holding the
/// origin is ignored: a camera tucked into a wall must not hide everything beyond it.
pub(super) fn box_entry(ray: &Ray3d, min: Vec3, max: Vec3) -> Option<f32> {
    if ray.origin.cmpge(min).all() && ray.origin.cmple(max).all() {
        return None;
    }
    let inverse = ray.direction.recip();
    let a = (min - ray.origin) * inverse;
    let b = (max - ray.origin) * inverse;
    let near = a.min(b).max_element();
    let far = a.max(b).min_element();
    (near <= far && near >= 0.0).then_some(near)
}

/// Distance from a ray to a segment, and the ray depth at the closest point.
pub(super) fn to_segment(ray: &Ray3d, a: Vec3, b: Vec3) -> (f32, f32) {
    let d = *ray.direction;
    let e = b - a;
    let w = ray.origin - a;
    let (dd, de, ee) = (d.dot(d), d.dot(e), e.dot(e));
    let (dw, ew) = (d.dot(w), e.dot(w));
    let denominator = dd * ee - de * de;
    let mut s = if denominator > 1e-6 {
        ((de * ew - ee * dw) / denominator).max(0.)
    } else {
        0.
    };
    let u = ((de * s + ew) / ee.max(1e-6)).clamp(0., 1.);
    // Re-project onto the ray once the segment parameter is clamped.
    s = ((a + e * u - ray.origin).dot(d) / dd).max(0.);
    let gap = (ray.origin + d * s).distance(a + e * u);
    (gap, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_through_a_body_hits_and_one_beside_it_misses() {
        let ray = Ray3d::new(Vec3::new(0., 1.6, 0.), Dir3::NEG_Z);
        let (gap, depth) = to_segment(&ray, Vec3::new(0., 0.3, -8.), Vec3::new(0., 1.1, -8.));
        assert!(gap < 0.6 && (depth - 8.).abs() < 0.01, "{gap} {depth}");
        let (gap, _) = to_segment(&ray, Vec3::new(3., 0.3, -8.), Vec3::new(3., 1.1, -8.));
        assert!(gap > 2.9);
        // Behind the eye never counts as ahead.
        let (_, depth) = to_segment(&ray, Vec3::new(0., 0.3, 5.), Vec3::new(0., 1.1, 5.));
        assert!(depth < 0.01);
    }

    #[test]
    fn spheres_and_boxes_report_their_entry_depth_and_ignore_what_is_behind() {
        let ray = Ray3d::new(Vec3::ZERO, Dir3::NEG_Z);
        let depth = sphere_entry(&ray, Vec3::new(0., 0., -10.), 2.).unwrap();
        assert!((depth - 8.).abs() < 1e-4, "{depth}");
        assert!(sphere_entry(&ray, Vec3::new(0., 0., 10.), 2.).is_none());
        assert!(sphere_entry(&ray, Vec3::new(3., 0., -10.), 2.).is_none());
        let wall = box_entry(&ray, Vec3::new(-1., -1., -6.), Vec3::new(1., 1., -5.)).unwrap();
        assert!((wall - 5.).abs() < 1e-4, "{wall}");
        assert!(box_entry(&ray, Vec3::new(-1., -1., -1.), Vec3::new(1., 1., 1.)).is_none());
        assert!(box_entry(&ray, Vec3::new(2., -1., -6.), Vec3::new(3., 1., -5.)).is_none());
    }
}
