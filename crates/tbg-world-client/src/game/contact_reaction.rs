//! Discreet visual reactions to authoritative body contact (ADR-0044).
//!
//! The server never turns a body it pushes, so any travel its own facing does not
//! explain (sideways, or backwards) is a push. The body's upper half lags that
//! push: it leans into a short weight shift and a critically damped spring brings
//! it back to balance. Mounts react less than explorers on foot and larger bodies
//! less than small ones. Presentation only: no ragdoll, no position change; the
//! root tilt carries the rider's seat, grips and aim with the mount.

use bevy::prelude::*;

/// tan(25°): half an octant (22.5°) plus a margin for steering between facings.
const OCTANT_TAN: f32 = 0.466;
/// Pushes slower than this are prediction noise, not contact.
const DEAD_ZONE_MPS: f32 = 0.15;
/// Lean per metre per second of push.
const GAIN_RAD_PER_MPS: f32 = 0.07;
const MAX_ROLL: f32 = 0.07;
const MAX_PITCH: f32 = 0.05;
/// Spring frequency: a shove settles back to balance in about a third of a second.
const OMEGA: f32 = 12.0;
/// The push velocity is filtered over about two ticks before the body reacts.
const FILTER_S: f32 = 0.09;

/// How strongly a body shows a push.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Build {
    OnFoot,
    Mount,
    Animal,
}

impl Build {
    fn gain(self, scale: f32) -> f32 {
        let base = match self {
            Self::OnFoot => 1.0,
            Self::Mount => 0.65,
            Self::Animal => 0.55,
        };
        base / scale.max(1.0).sqrt()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ContactReaction {
    push: Vec2,
    roll: f32,
    roll_vel: f32,
    pitch: f32,
    pitch_vel: f32,
}

impl ContactReaction {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Advance with this frame's planar travel `velocity` (world X/Z, m/s), the body's
    /// authoritative facing and its shown heading.
    pub fn update(
        &mut self,
        velocity: Vec2,
        server_yaw: f32,
        shown_yaw: f32,
        build: Build,
        scale: f32,
        dt: f32,
    ) {
        let push = push_velocity(velocity, server_yaw);
        self.push += (push - self.push) * (1.0 - (-dt / FILTER_S).exp());
        let speed = self.push.length();
        let felt = if speed > DEAD_ZONE_MPS {
            self.push * ((speed - DEAD_ZONE_MPS) / speed)
        } else {
            Vec2::ZERO
        };
        let (sin, cos) = shown_yaw.sin_cos();
        let forward = Vec2::new(sin, cos);
        let left = Vec2::new(cos, -sin);
        let gain = GAIN_RAD_PER_MPS * build.gain(scale);
        // Feet carried to the left leave the torso to the right (positive roll); feet
        // carried backwards leave it forwards (positive pitch).
        let roll_target = (felt.dot(left) * gain).clamp(-MAX_ROLL, MAX_ROLL);
        let pitch_target = (-felt.dot(forward) * gain).clamp(-MAX_PITCH, MAX_PITCH);
        spring(&mut self.roll, &mut self.roll_vel, roll_target, dt);
        spring(&mut self.pitch, &mut self.pitch_vel, pitch_target, dt);
    }

    /// The tilt to compose after the body's heading and turn bank.
    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_z(self.roll) * Quat::from_rotation_x(self.pitch)
    }
}

/// Travel the body's own facing does not explain: backwards, or sideways beyond the
/// facing's octant (steering is analog, facings are the eight C007 directions).
pub(super) fn push_velocity(velocity: Vec2, server_yaw: f32) -> Vec2 {
    let facing = Vec2::new(server_yaw.sin(), server_yaw.cos());
    let side = Vec2::new(facing.y, -facing.x);
    let (along, across) = (velocity.dot(facing), velocity.dot(side));
    if along <= 0.0 {
        return velocity;
    }
    let excess = (across.abs() - along * OCTANT_TAN).max(0.0);
    side * excess.copysign(across)
}

/// A critically damped spring step; exact for constant targets, so frame-rate independent.
fn spring(value: &mut f32, velocity: &mut f32, target: f32, dt: f32) {
    let error = *value - target;
    let decay = (-OMEGA * dt).exp();
    let c = *velocity + OMEGA * error;
    *value = target + (error + c * dt) * decay;
    *velocity = (c - OMEGA * (error + c * dt)) * decay;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(reaction: &mut ContactReaction, velocity: Vec2, frames: usize) {
        for _ in 0..frames {
            reaction.update(velocity, 0.0, 0.0, Build::OnFoot, 1.0, 1.0 / 120.0);
        }
    }

    #[test]
    fn walking_where_the_body_faces_never_leans() {
        let mut reaction = ContactReaction::default();
        settle(&mut reaction, Vec2::new(0.0, 2.2), 240);
        assert!(reaction.roll.abs() < 1e-4 && reaction.pitch.abs() < 1e-4);
    }

    #[test]
    fn steering_inside_the_facing_octant_never_leans() {
        let mut reaction = ContactReaction::default();
        // A raptor running 6 m/s at 22 degrees off its north facing.
        let heading = 22.0_f32.to_radians();
        settle(
            &mut reaction,
            Vec2::new(heading.sin(), heading.cos()) * 6.0,
            240,
        );
        assert!(reaction.roll.abs() < 1e-4, "{}", reaction.roll);
    }

    #[test]
    fn a_sideways_shove_leans_away_then_recovers_balance() {
        let mut reaction = ContactReaction::default();
        // Carried to the body's left (+X while facing +Z).
        settle(&mut reaction, Vec2::new(0.8, 0.0), 60);
        assert!(
            reaction.roll > 0.02 && reaction.roll <= MAX_ROLL,
            "{}",
            reaction.roll
        );
        settle(&mut reaction, Vec2::ZERO, 120);
        assert!(reaction.roll.abs() < 0.002, "{}", reaction.roll);
    }

    #[test]
    fn a_backward_shove_pitches_forward_within_its_bound() {
        let mut reaction = ContactReaction::default();
        settle(&mut reaction, Vec2::new(0.0, -3.0), 120);
        assert!(reaction.pitch > 0.0 && reaction.pitch <= MAX_PITCH + 1e-4);
    }

    #[test]
    fn mounts_and_large_bodies_react_less_than_explorers_on_foot() {
        assert!(Build::Mount.gain(1.0) < Build::OnFoot.gain(1.0));
        assert!(Build::Animal.gain(4.0) < Build::Animal.gain(1.0));
    }
}
