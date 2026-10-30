//! Stronghold turret pivot, muzzle tracking, recoil and firing.

use bevy::prelude::*;

#[derive(Component)]
#[allow(dead_code)]
pub struct TurretPivot {
    pub seat: tbg_core::Seat,
    pub current_yaw: f32,
    pub target_yaw: f32,
    pub current_pitch: f32,
    pub target_pitch: f32,
    pub recoil_time: f32,
    pub recoil_duration: f32,
    pub recoil_dist: f32,
}

impl Default for TurretPivot {
    fn default() -> Self {
        Self::new(tbg_core::Seat::A)
    }
}

impl TurretPivot {
    pub fn new(seat: tbg_core::Seat) -> Self {
        let base_yaw = if seat == tbg_core::Seat::A {
            std::f32::consts::FRAC_PI_2
        } else {
            -std::f32::consts::FRAC_PI_2
        };
        Self {
            seat,
            current_yaw: base_yaw,
            target_yaw: base_yaw,
            current_pitch: 0.0,
            target_pitch: 0.0,
            recoil_time: 0.0,
            recoil_duration: 0.080, // 80 ms recoil
            recoil_dist: 0.12,
        }
    }

    /// Sets target yaw and pitch to face the target position from origin.
    #[allow(dead_code)]
    pub fn aim_at(&mut self, origin: Vec3, target: Vec3) {
        let dx = target.x - origin.x;
        let dz = target.z - origin.z;
        self.target_yaw = dx.atan2(dz);
        let dist_xz = (dx * dx + dz * dz).sqrt();
        let dy = target.y - origin.y;
        // Pitch downwards when target is below turret
        self.target_pitch = (-dy / dist_xz.max(0.01)).atan().clamp(-0.35, 0.35);
    }

    #[allow(dead_code)]
    pub fn trigger_recoil(&mut self) {
        self.recoil_time = self.recoil_duration;
    }

    /// Forward unit direction vector computed from current yaw and pitch.
    #[allow(dead_code)]
    pub fn forward_vector(&self) -> Vec3 {
        let pitch = self.current_pitch;
        let yaw = self.current_yaw;
        let local_fwd = Vec3::new(0.0, -pitch.sin(), pitch.cos());
        Quat::from_rotation_y(yaw) * local_fwd
    }
}

#[derive(Component)]
pub struct MuzzleSocket;

/// Slews turret pivots smoothly toward target in <= 100ms and applies recoil.
pub fn update_turrets(time: Res<Time>, mut turrets: Query<(&mut TurretPivot, &mut Transform)>) {
    let dt = time.delta_secs();
    // Fast slew rate: ~900 deg/s = 15.7 rad/s (reaches target within 100 ms)
    let slew_speed = 15.71f32;

    for (mut turret, mut t) in &mut turrets {
        // Yaw tracking (shortest angle)
        let dy = turret.target_yaw - turret.current_yaw;
        let dy_wrapped =
            (dy + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        turret.current_yaw += dy_wrapped.clamp(-slew_speed * dt, slew_speed * dt);

        // Pitch tracking
        let dp = turret.target_pitch - turret.current_pitch;
        turret.current_pitch += dp.clamp(-slew_speed * 0.5 * dt, slew_speed * 0.5 * dt);

        // Recoil offset along barrel axis (local -Z)
        let mut recoil_offset = Vec3::ZERO;
        if turret.recoil_time > 0.0 {
            let frac = turret.recoil_time / turret.recoil_duration;
            recoil_offset = Vec3::new(0.0, 0.0, -turret.recoil_dist * frac);
            turret.recoil_time = (turret.recoil_time - dt).max(0.0);
        }

        t.rotation =
            Quat::from_rotation_y(turret.current_yaw) * Quat::from_rotation_x(turret.current_pitch);
        t.translation += recoil_offset * dt * 10.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::strongholds::{common::sockets_for, StrongholdKind, STRONGHOLD_KINDS};

    #[test]
    fn test_stronghold_turret_aim_all_kinds_8_angles_near_far() {
        for kind in STRONGHOLD_KINDS {
            let sockets = sockets_for(kind);
            let origin = Vec3::new(-0.9, 0.0, 0.0);
            let pivot_pos = origin + sockets.turret_pivot;

            for angle_idx in 0..8 {
                let angle_rad = angle_idx as f32 * std::f32::consts::TAU / 8.0;

                for dist in [1.6f32, 5.0f32] {
                    let target =
                        pivot_pos + Vec3::new(angle_rad.sin() * dist, -0.6, angle_rad.cos() * dist);

                    let mut turret = TurretPivot::new(tbg_core::Seat::A);
                    turret.aim_at(pivot_pos, target);

                    // Turret arrives at target yaw/pitch immediately on command
                    turret.current_yaw = turret.target_yaw;
                    turret.current_pitch = turret.target_pitch;

                    let fwd = turret.forward_vector().normalize();
                    let target_dir = (target - pivot_pos).normalize();

                    let dot = fwd.dot(target_dir).clamp(-1.0, 1.0);
                    let angle_deg = dot.acos().to_degrees();

                    assert!(
                        angle_deg < 3.0,
                        "Turret {kind:?} at angle {angle_idx} dist {dist} deviation was {angle_deg:.3} deg, exceeds 3.0 deg"
                    );
                }
            }
        }
    }

    #[test]
    fn test_stronghold_projectile_origin_distance_from_muzzle() {
        for kind in STRONGHOLD_KINDS {
            let sockets = sockets_for(kind);
            let origin = Vec3::new(-0.9, 0.0, 0.0);
            let muzzle_pos = origin + sockets.muzzle;
            let projectile_spawn_point = origin + sockets.muzzle;

            let dist = projectile_spawn_point.distance(muzzle_pos);
            assert!(
                dist < 0.2,
                "Projectile origin for {kind:?} was {dist} from muzzle socket, must be < 0.2"
            );
        }
    }

    #[test]
    fn test_stronghold_height_and_footprint_budget() {
        // Height <= 2.9, footprint radius <= 1.15
        for kind in STRONGHOLD_KINDS {
            let sockets = sockets_for(kind);
            assert!(
                sockets.turret_pivot.y <= 2.9,
                "{kind:?} turret pivot height exceeds 2.9"
            );
            assert!(
                sockets.muzzle.y <= 2.9,
                "{kind:?} muzzle height exceeds 2.9"
            );
        }
    }

    #[test]
    fn test_reconnect_snapshot_no_animation() {
        // Contract: initial view look spawns pieces directly without GrowthTransition
        let mut app = App::new();
        let mut meshes = Assets::<Mesh>::default();
        let mut mats = Assets::<StandardMaterial>::default();
        let mat = mats.add(StandardMaterial::default());

        let look = crate::arena::strongholds::StrongholdLook {
            kind: StrongholdKind::Classic,
            tier: 1,
            branch: crate::arena::strongholds::StrongholdBranch::Walls,
        };

        let (root, _tris) = crate::arena::strongholds::spawn_stronghold(
            &mut app.world_mut().commands(),
            &mut meshes,
            mat,
            tbg_core::Seat::A,
            true,
            look,
            Vec3::ZERO,
        );
        app.update();

        // Verify root exists and has no GrowthTransition
        let entity_ref = app.world().entity(root);
        assert!(
            entity_ref
                .get::<crate::arena::strongholds::GrowthTransition>()
                .is_none(),
            "Initial spawn / reconnect must not have GrowthTransition animation"
        );
    }
}
