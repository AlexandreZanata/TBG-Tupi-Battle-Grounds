//! Exercise the gameplay off-hand solver and time the animation schedule in the offline Asset Lab.

use super::ik::{self, MotionPerfStats, OffhandTarget, RiderIkState};
use super::secondary_motion::AnimLodTier;
use bevy::app::AnimationSystems;
use bevy::prelude::*;
use std::time::Duration;
use web_time::Instant;

#[derive(Resource, Default)]
pub(crate) struct LabMotion {
    started: Option<Instant>,
    last_animation_wall: Duration,
    animation_wall: Duration,
    ik_us: u64,
    frames: u32,
    pub(crate) active_hands: usize,
    expected_hands: usize,
}

pub(crate) fn install(app: &mut App, instances: usize) {
    app.insert_resource(LabMotion {
        expected_hands: instances,
        ..default()
    })
    .init_resource::<MotionPerfStats>()
    .add_systems(PostUpdate, start.before(AnimationSystems))
    .add_systems(
        PostUpdate,
        (end_animation, ik::solve_rider_ik, sample)
            .chain()
            .after(AnimationSystems)
            .before(bevy::transform::TransformSystems::Propagate),
    );
}

pub(crate) fn enable_grip(commands: &mut Commands, subject: Entity, weapon: Entity) {
    let mut state = RiderIkState::default();
    state.lod = AnimLodTier::Near;
    state.weapon_entity = Some(weapon);
    state.offhand_target = OffhandTarget::WeaponForend;
    state.offhand_target_weight = 1.0;
    commands
        .entity(subject)
        .insert((state, super::riders::AimTracker::default()));
}

fn start(mut motion: ResMut<LabMotion>) {
    motion.started = Some(Instant::now());
}

fn end_animation(mut motion: ResMut<LabMotion>) {
    motion.last_animation_wall = motion
        .started
        .take()
        .map(|time| time.elapsed())
        .unwrap_or_default();
}

fn sample(mut motion: ResMut<LabMotion>, perf: Res<MotionPerfStats>) {
    motion.active_hands = usize::from(perf.active_hand_ik);
    if motion.active_hands == motion.expected_hands {
        let elapsed = motion.last_animation_wall;
        motion.animation_wall += elapsed;
        motion.ik_us += u64::from(perf.ik_us);
        motion.frames += 1;
    }
}

impl LabMotion {
    pub(crate) fn report(&self) -> serde_json::Value {
        let frames = f64::from(self.frames.max(1));
        serde_json::json!({
            "samples_all_grips_active": self.frames,
            "active_offhand_chains": self.active_hands,
            "animation_schedule_wall_us_mean": self.animation_wall.as_secs_f64() * 1e6 / frames,
            "offhand_solver_us_mean": self.ik_us as f64 / frames,
        })
    }
}
