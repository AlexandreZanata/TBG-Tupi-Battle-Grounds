//! Smooth anatomical rider aim, applied in the owner frame to the animated skeleton.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use super::{AimTracker, MAX_AIM_PITCH, MIN_AIM_PITCH};
use crate::assets::AimBones;
use crate::game::{
    GameCatalog,
    ik::{BoneFrames, MotionPerfStats, apply_writes},
};

fn bounded_yaw(world_yaw: f32, body_yaw: f32, previous: f32, limit: f32) -> f32 {
    let relative = (world_yaw - body_yaw + PI).rem_euclid(TAU) - PI;
    // Retain the existing shoulder while a target jitters across the rear seam.
    if relative.abs() > PI - 0.12 && previous.abs() > limit * 0.65 {
        previous.signum() * limit
    } else {
        relative.clamp(-limit, limit)
    }
}

pub(in crate::game) fn aim_upper_body(
    time: Res<Time>,
    catalog: Res<GameCatalog>,
    mut perf: ResMut<MotionPerfStats>,
    mut frame: Local<u64>,
    mut trackers: Query<(
        &AimBones,
        &mut AimTracker,
        Option<&super::super::secondary_motion::SecondaryMotion>,
    )>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
) {
    *frame = frame.wrapping_add(1);
    let start = web_time::Instant::now();
    let dt = time.delta_secs().min(0.10);
    let blend = 1.0 - (-dt * 13.0).exp();
    let rear = catalog.0.mount().rider().mounted_aim_rear_permille();
    let limit = FRAC_PI_2 + (f32::from(rear) / 1_000.0).atan();
    let mut frames = BoneFrames::new(&parents, &transforms);

    for (bones, mut tracker, secondary) in &mut trackers {
        if let Some(motion) = secondary
            && !motion.lod.run_procedural(*frame)
        {
            continue;
        }
        let (goal_yaw, goal_pitch) =
            tracker
                .target
                .filter(|_| tracker.active)
                .map_or((0.0, 0.0), |point| {
                    let delta = point - tracker.origin;
                    let planar = delta.x.hypot(delta.z);
                    if planar < 0.02 {
                        return (tracker.yaw, tracker.pitch);
                    }
                    let yaw = bounded_yaw(
                        delta.x.atan2(delta.z),
                        tracker.owner_yaw,
                        tracker.yaw,
                        limit,
                    );
                    let floor = if tracker.mounted {
                        MIN_AIM_PITCH + 0.51 * yaw.cos().max(0.0).powi(3)
                    } else {
                        MIN_AIM_PITCH
                    };
                    (yaw, delta.y.atan2(planar).clamp(floor, MAX_AIM_PITCH))
                });
        tracker.yaw += (goal_yaw - tracker.yaw) * blend;
        tracker.pitch += (goal_pitch - tracker.pitch) * blend;
        if tracker.yaw.abs() + tracker.pitch.abs() < 0.002 {
            continue;
        }
        // Children inherit the spine. Shoulder girdle and gaze finish independent
        // branches, bringing the grip and the eye line to the same total angle.
        let chain = [
            (bones.pelvis, 0.13, 0.02),
            (bones.spine_01, 0.23, 0.22),
            (bones.spine_02, 0.26, 0.29),
            (bones.spine_03, 0.24, 0.34),
            (bones.clavicle_l, 0.14, 0.13),
            (bones.clavicle_r, 0.14, 0.13),
            (bones.neck, 0.09, 0.08),
            (bones.head, 0.05, 0.05),
        ];
        let lateral = Quat::from_rotation_y(tracker.owner_yaw + tracker.yaw) * Vec3::X;
        frames.clear();
        for (bone, yaw, pitch) in chain {
            let Some(parent) = frames.parent(bone).and_then(|parent| frames.world(parent)) else {
                continue;
            };
            let basis = parent.rotation();
            let turn = Quat::from_rotation_y(tracker.yaw * yaw)
                * Quat::from_axis_angle(lateral, -tracker.pitch * pitch);
            if let Some(tf) = frames.local_mut(bone) {
                tf.rotation = (basis.inverse() * turn * basis * tf.rotation).normalize();
            }
        }
    }
    let mut writes = Vec::new();
    frames.take_writes(&mut writes);
    apply_writes(&mut writes, &mut transforms);
    perf.aim_us = start.elapsed().as_micros() as u32;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rear_seam_preserves_the_committed_shoulder_then_releases_on_a_flank() {
        let limit = 110.0_f32.to_radians();
        assert_eq!(bounded_yaw(-PI + 0.04, 0.0, limit, limit), limit);
        assert_eq!(bounded_yaw(PI - 0.04, 0.0, -limit, limit), -limit);
        assert!((bounded_yaw(-1.4, 0.0, limit, limit) + 1.4).abs() < 1e-5);
        assert!(bounded_yaw(1.3, 1.3, -limit, limit).abs() < 1e-5);
    }
}
