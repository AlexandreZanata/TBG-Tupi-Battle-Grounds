//! Multi-bone smoothed upper-body Aim Offset distributed across spine, neck, and head (`MOTION06`).

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::{AimTracker, MAX_AIM_PITCH, MAX_AIM_YAW, MIN_AIM_PITCH};
use crate::assets::AimBones;
use crate::game::ik::MotionPerfStats;

/// Multi-bone smoothed upper-body Aim Offset (`MOTION06`): runs in `PostUpdate`
/// after `secondary_motion`, distributing yaw & pitch across `spine_01..03`, `neck`, and `head`.
pub(in crate::game) fn aim_upper_body(
    time: Res<Time>,
    mut frame_counter: Local<u64>,
    mut perf: ResMut<MotionPerfStats>,
    mut trackers: Query<(&AimBones, &mut AimTracker)>,
    mut transforms: Query<&mut Transform>,
) {
    let start = web_time::Instant::now();
    *frame_counter = frame_counter.wrapping_add(1);
    let dt = time.delta_secs().min(1.0 / 30.0);
    let blend = 1.0 - (-dt * 13.0).exp();

    for (bones, mut tracker) in &mut trackers {
        let (goal_yaw, goal_pitch) = if tracker.active
            && let Some(target) = tracker.target
        {
            let delta = target - tracker.origin;
            let planar = delta.x.hypot(delta.z);
            if planar > 0.25 {
                let world_yaw = delta.x.atan2(delta.z);
                let rel_yaw = wrap(world_yaw - tracker.owner_yaw).clamp(-MAX_AIM_YAW, MAX_AIM_YAW);
                // Hold the line above the animal's head directly in front of the saddle;
                // off the flank the rider can safely track a much lower target.
                let pitch_floor = if tracker.mounted {
                    MIN_AIM_PITCH + (0.51 * rel_yaw.cos().max(0.0).powi(3))
                } else {
                    MIN_AIM_PITCH
                };
                let pitch = delta.y.atan2(planar).clamp(pitch_floor, MAX_AIM_PITCH);
                (rel_yaw, pitch)
            } else {
                (0.0, 0.0)
            }
        } else {
            (0.0, 0.0)
        };
        tracker.yaw += (goal_yaw - tracker.yaw) * blend;
        tracker.pitch += (goal_pitch - tracker.pitch) * blend;
        if !tracker.lod.run_procedural(*frame_counter) {
            continue;
        }
        if tracker.yaw.abs() + tracker.pitch.abs() < 0.002 {
            continue;
        }
        let distribution = [
            (bones.spine_01, 0.18, 0.15),
            (bones.spine_02, 0.32, 0.30),
            (bones.spine_03, 0.32, 0.35),
            (bones.neck, 0.10, 0.12),
            (bones.head, 0.08, 0.08),
        ];
        for (bone, wy, wp) in distribution {
            let delta = Quat::from_rotation_y(tracker.yaw * wy)
                * Quat::from_rotation_z(-tracker.pitch * wp);
            if let Ok(mut tf) = transforms.get_mut(bone) {
                tf.rotation = (tf.rotation * delta).normalize();
            }
        }
    }
    perf.aim_us = start.elapsed().as_micros() as u32;
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}
