//! Meter-scale authored torso pick volumes and visible heights of the colossal families.

use bevy::prelude::*;

#[derive(Clone, Copy)]
pub(super) struct Titan {
    pub height: f32,
    center: Vec3,
    radii: Vec3,
}

impl Titan {
    pub fn for_key(key: &str) -> Option<Self> {
        match key {
            "ancestral-brontosaurus" | "ancestral_brontosaurus" => Some(Self {
                height: 8.50,
                center: Vec3::new(0.0, 3.85, 0.10),
                radii: Vec3::new(1.88, 1.96, 3.50),
            }),
            "tyrannosaurus-rex" | "tyrannosaurus_rex" => Some(Self {
                height: 4.33,
                center: Vec3::new(0.0, 3.20, 0.40),
                radii: Vec3::new(1.11, 1.02, 2.00),
            }),
            _ => None,
        }
    }

    pub fn aim_height(catalog: &tbg_world_core::content::Catalog, content_ref: u16) -> f32 {
        catalog
            .definition_id(content_ref)
            .and_then(|id| Self::for_key(id.key))
            .map_or(0.55, |titan| titan.center.y)
    }

    /// Intersect the actual view ray with the rotated torso ellipsoid. Its depth
    /// lets a closer creature or rider remain selectable in front of the trunk.
    pub fn pick(self, ray: &Ray3d, root: Vec3, yaw: f32, scale: f32) -> Option<f32> {
        let rotation = Quat::from_rotation_y(-yaw);
        let inverse = (self.radii * scale).recip();
        let origin = (rotation * (ray.origin - root) - self.center * scale) * inverse;
        let direction = (rotation * *ray.direction) * inverse;
        let a = direction.length_squared();
        let b = origin.dot(direction);
        let c = origin.length_squared() - 1.0;
        let disc = b * b - a * c;
        if disc < 0.0 {
            return None;
        }
        let near = (-b - disc.sqrt()) / a;
        let far = (-b + disc.sqrt()) / a;
        (far >= 0.0).then_some(near.max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_visible_trunk_overhead_and_rejects_air_beyond_its_flanks() {
        let titan = Titan::for_key("ancestral-brontosaurus").unwrap();
        let at = Vec3::new(8.0, 12.0, 12.0);
        let ray = Ray3d::new(at, Dir3::NEG_Y);
        assert!(
            titan
                .pick(&ray, Vec3::new(8.0, 0.0, 12.0), 0.0, 1.0)
                .is_some()
        );
        assert!(
            titan
                .pick(&ray, Vec3::new(11.0, 0.0, 12.0), 0.0, 1.0)
                .is_none()
        );
        assert!(
            titan
                .pick(
                    &ray,
                    Vec3::new(11.0, 0.0, 12.0),
                    std::f32::consts::FRAC_PI_2,
                    1.0
                )
                .is_some()
        );
    }
}
