//! Warp the authored raptor climb endpoints onto the live saddle and the reserved ground point.

use bevy::prelude::*;

const AUTHORED_GROUND: Vec3 = Vec3::new(0.85, -1.48, 0.0);

pub(super) fn smooth(value: f32) -> f32 {
    let t = value.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The clip itself already animates a complete climb relative to the saddle.
/// Correct only the difference to the actual family, current scale and landing.
pub(super) fn root(
    seat: &GlobalTransform,
    rest_seat: Vec3,
    seat_offset: Vec3,
    ground: Vec3,
    grounded: f32,
) -> Transform {
    let (_, rotation, origin) = seat.to_scale_rotation_translation();
    let correction = rotation.inverse() * (ground - origin) - AUTHORED_GROUND;
    let body = -rest_seat + seat_offset.lerp(correction, smooth(grounded));
    Transform::from_translation(origin + rotation * body).with_rotation(rotation)
}

#[cfg(test)]
mod tests {
    use super::super::SEAT;
    use super::*;
    #[test]
    fn scaled_seats_and_alternate_landings_match_both_endpoints() {
        for h in [1.28, 1.48, 1.78, 2.1] {
            let yaw = Quat::from_rotation_y(1.2);
            let seat = GlobalTransform::from(Transform::from_xyz(4.0, h, 7.0).with_rotation(yaw));
            for dx in [-0.85, 0.85, 1.2] {
                let ground = Vec3::new(4.0 + dx, 0.0, 6.75);
                let planted = root(&seat, SEAT, Vec3::ZERO, ground, 1.0);
                assert!(
                    planted
                        .transform_point(SEAT + AUTHORED_GROUND)
                        .distance(ground)
                        < 1e-5
                );
                let seated = root(&seat, SEAT, Vec3::ZERO, ground, 0.0);
                assert!(seated.transform_point(SEAT).distance(seat.translation()) < 1e-5);
            }
        }
    }
}
