//! Critically damped spring-damper secondary motion & 4-tier Animation LOD (MOTION04, MOTION12).
//!
//! Reacts cleanly to mount gait impulse, linear acceleration/braking, turn banking,
//! and shot recoil kick with strict clamping and instant reset on teleports,
//! region switches, mount/dismount, or entity pool reuse.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::assets::AimBones;

/// Four-tier distance-based Animation LOD preserving visual quality up close
/// while bounding CPU cost in dense crowds (MOTION12).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum AnimLodTier {
    #[default]
    Local,
    Near,
    Mid,
    Far,
}

impl AnimLodTier {
    pub fn classify(local: bool, distance_m: f32) -> Self {
        Self::classify_crowded(local, distance_m, 0)
    }

    /// Adaptive crowd Animation LOD: tightens full-rate `Near` and `Mid` thresholds when
    /// dense crowds gather (e.g. contested world events or hub cities) so procedural IK
    /// stays bounded without hiding any entity.
    pub fn classify_crowded(local: bool, distance_m: f32, crowd_count: usize) -> Self {
        if local {
            return Self::Local;
        }
        let (near_m, mid_m) = if crowd_count > 32 {
            (8.0, 18.0)
        } else if crowd_count > 16 {
            (12.0, 24.0)
        } else {
            (18.0, 36.0)
        };
        if distance_m <= near_m {
            Self::Near
        } else if distance_m <= mid_m {
            Self::Mid
        } else {
            Self::Far
        }
    }

    pub const fn run_procedural(self, frame_index: u64) -> bool {
        match self {
            Self::Local | Self::Near => true,
            Self::Mid => frame_index.is_multiple_of(2),
            Self::Far => false,
        }
    }
}

/// Mount kinematics snapshot fed each frame from `locomotion.rs` + `avatar.rs` to the rider.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct MountMotionState {
    pub stride_phase: f32,
    pub presented_speed: f32,
    pub angular_velocity: f32,
    pub acceleration: f32,
    pub run_blend: f32,
    pub moving_blend: f32,
    pub mount_scale: f32,
    pub support_bias: f32,
}

/// Frame-rate-independent spring-damper torso & head inertia on a seated human rider.
#[derive(Component, Default, Clone, Copy, Debug)]
pub(super) struct SecondaryMotion {
    pub active: bool,
    pub lod: AnimLodTier,
    pub motion: MountMotionState,
    pub bob_gain: f32,
    pub turn_lean_gain: f32,
    pub response: f32,
    pub pitch: f32,
    pub pitch_vel: f32,
    pub roll: f32,
    pub roll_vel: f32,
    pub recoil_impulse: f32,
    pub last_world_pos: Option<Vec3>,
}

impl SecondaryMotion {
    pub fn reset(&mut self) {
        self.pitch = 0.0;
        self.pitch_vel = 0.0;
        self.roll = 0.0;
        self.roll_vel = 0.0;
        self.recoil_impulse = 0.0;
    }

    /// Add an instantaneous backward shoulder impulse when firing a weapon (MOTION07).
    pub fn kick(&mut self, strength: f32) {
        self.recoil_impulse = (self.recoil_impulse + strength).clamp(0.0, 1.8);
        self.pitch = (self.pitch - strength * 0.060).max(-0.18);
        self.pitch_vel = (self.pitch_vel - strength * 0.58).max(-3.5);
    }

    /// Critically damped spring update (dt clamped for frame-rate stability).
    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.2);
        // Decay firearm recoil kick exponentially.
        self.recoil_impulse *= (-dt * 10.5).exp();

        let (target_pitch, target_roll) = if self.active && self.lod != AnimLodTier::Far {
            let phase = self.motion.stride_phase * TAU;
            let gait_amp =
                (0.65 + 0.35 * self.motion.run_blend) * self.motion.mount_scale.clamp(0.75, 1.5);
            let stride_bob =
                (phase * 2.0).sin() * self.motion.moving_blend * gait_amp * 0.042 * self.bob_gain;
            let accel_lean = (-self.motion.acceleration * 0.022).clamp(-0.11, 0.11);
            let recoil_lean = -self.recoil_impulse * 0.085;
            let turn_roll = (-self.motion.angular_velocity
                * self.motion.presented_speed
                * 0.024
                * self.turn_lean_gain)
                .clamp(-0.13, 0.13);
            let hip_sway = (phase.sin() * self.motion.moving_blend * 0.018
                + self.motion.support_bias * 0.012)
                * gait_amp
                * self.bob_gain;
            (
                (stride_bob + accel_lean + recoil_lean).clamp(-0.16, 0.16),
                (turn_roll + hip_sway).clamp(-0.15, 0.15),
            )
        } else {
            (0.0, 0.0)
        };

        let omega = if self.response > 0.0 {
            self.response
        } else {
            14.0
        };
        spring(
            &mut self.pitch,
            &mut self.pitch_vel,
            target_pitch,
            omega,
            dt,
            0.18,
        );
        spring(
            &mut self.roll,
            &mut self.roll_vel,
            target_roll,
            omega,
            dt,
            0.16,
        );
    }
}

// Exact decay of a critically damped oscillator during a sample held for dt.
fn spring(value: &mut f32, velocity: &mut f32, goal: f32, omega: f32, dt: f32, limit: f32) {
    let offset = *value - goal;
    let b = *velocity + omega * offset;
    let decay = (-omega * dt).exp();
    *value = (goal + (offset + b * dt) * decay).clamp(-limit, limit);
    *velocity = ((*velocity - omega * b * dt) * decay).clamp(-3.5, 3.5);
}

/// Apply secondary motion after `AnimationSystems`, before `aim_upper_body` and `ik`.
pub(super) fn apply_secondary_motion(
    time: Res<Time>,
    mut perf: ResMut<super::ik::MotionPerfStats>,
    mut riders: Query<(&AimBones, &mut SecondaryMotion)>,
    mut transforms: Query<&mut Transform>,
) {
    let start = web_time::Instant::now();
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }

    for (bones, mut secondary) in &mut riders {
        if !secondary.active || secondary.lod == AnimLodTier::Far {
            continue;
        }
        secondary.step(dt);
        if secondary.pitch.abs() + secondary.roll.abs() < 0.001 {
            continue;
        }
        // Distribute organic flex up the spine and counter-stabilize the head so
        // the rider's gaze stays calm and readable while the mount gallops!
        let spine_weights = [
            (bones.spine_01, 0.30, 0.35),
            (bones.spine_02, 0.40, 0.40),
            (bones.spine_03, 0.30, 0.25),
            (bones.neck, -0.32, -0.30),
            (bones.head, -0.45, -0.40),
        ];
        for (bone, wp, wr) in spine_weights {
            if let Ok(mut tf) = transforms.get_mut(bone) {
                // In humanoid_v1 glTF local bone space: +Z pitches forward/down, +X rolls.
                let delta = Quat::from_rotation_z(secondary.pitch * wp)
                    * Quat::from_rotation_x(secondary.roll * wr);
                tf.rotation = (tf.rotation * delta).normalize();
            }
        }
    }
    perf.secondary_us = start.elapsed().as_micros() as u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secondary_motion_is_bounded_and_converges_across_frame_rates() {
        let mut s_high = SecondaryMotion {
            active: true,
            bob_gain: 1.0,
            turn_lean_gain: 1.0,
            motion: MountMotionState {
                stride_phase: 0.25,
                presented_speed: 3.0,
                angular_velocity: 2.5,
                acceleration: 4.0,
                run_blend: 1.0,
                moving_blend: 1.0,
                mount_scale: 1.0,
                support_bias: 0.0,
            },
            ..default()
        };
        s_high.kick(1.35);
        for _ in 0..120 {
            s_high.step(1.0 / 144.0);
            assert!(s_high.pitch.is_finite() && s_high.pitch.abs() <= 0.181);
            assert!(s_high.roll.is_finite() && s_high.roll.abs() <= 0.161);
        }
        assert!(
            s_high.recoil_impulse < 0.01,
            "recoil impulse decays cleanly"
        );

        let mut s_low = SecondaryMotion {
            active: true,
            bob_gain: 1.0,
            turn_lean_gain: 1.0,
            motion: s_high.motion,
            ..default()
        };
        for _ in 0..25 {
            s_low.step(1.0 / 30.0);
            assert!(s_low.pitch.is_finite() && s_low.pitch.abs() <= 0.181);
            assert!(s_low.roll.is_finite() && s_low.roll.abs() <= 0.161);
        }
        s_low.reset();
        assert_eq!(s_low.pitch, 0.0);
        assert_eq!(s_low.roll, 0.0);
    }

    #[test]
    fn anim_lod_tiers_respect_distance_and_local_override() {
        assert_eq!(AnimLodTier::classify(true, 100.0), AnimLodTier::Local);
        assert_eq!(AnimLodTier::classify(false, 12.0), AnimLodTier::Near);
        assert_eq!(AnimLodTier::classify(false, 28.0), AnimLodTier::Mid);
        assert_eq!(AnimLodTier::classify(false, 60.0), AnimLodTier::Far);
        assert!(AnimLodTier::Local.run_procedural(1));
        assert!(AnimLodTier::Near.run_procedural(1));
        assert!(AnimLodTier::Mid.run_procedural(2));
        assert!(!AnimLodTier::Mid.run_procedural(1));
        assert!(!AnimLodTier::Far.run_procedural(2));
    }

    #[test]
    fn on_foot_bipedal_inertia_banks_turns_and_leans_acceleration_without_synthetic_bob() {
        let mut walker = SecondaryMotion {
            active: true,
            bob_gain: 0.0,
            turn_lean_gain: 0.52,
            response: 15.0,
            motion: MountMotionState {
                stride_phase: 0.125,
                presented_speed: 1.4,
                angular_velocity: 2.0,
                acceleration: 1.8,
                run_blend: 0.0,
                moving_blend: 1.0,
                mount_scale: 1.0,
                support_bias: 0.0,
            },
            ..default()
        };
        for _ in 0..40 {
            walker.step(1.0 / 60.0);
        }
        // Acceleration induces gentle bounded pitch inertia; turning induces smooth corner bank.
        assert!(walker.pitch.abs() > 0.01 && walker.pitch.abs() < 0.08);
        assert!(walker.roll.abs() > 0.01 && walker.roll.abs() < 0.08);
        // Steady straight walking with bob_gain=0 produces zero synthetic stride bob (clip owns it).
        walker.motion.acceleration = 0.0;
        walker.motion.angular_velocity = 0.0;
        for _ in 0..80 {
            walker.step(1.0 / 60.0);
        }
        assert!(walker.pitch.abs() < 0.002 && walker.roll.abs() < 0.002);
    }
}
