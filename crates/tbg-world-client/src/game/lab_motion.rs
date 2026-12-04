//! Exercise the gameplay hand solvers and time the animation schedule in the offline Asset Lab,
//! and hold Pose Lab strokes and hand poses for captures (ART-015 contact review).

use super::ik::{self, MotionPerfStats, OffhandTarget, RiderIkState, WeaponStroke};
use super::presentation::hands::{HANDS, HandPose};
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

/// Pose Lab state: a frozen weapon stroke and an optional hand pose for every lab subject.
#[derive(Resource, Clone)]
struct LabPose {
    stroke: Option<WeaponStroke>,
    hands: Option<HandPose>,
}

/// `aim:SECONDS`, `release:T` or `reload:T`.
fn parse_stroke(text: &str) -> Option<WeaponStroke> {
    let (kind, value) = text.split_once(':')?;
    let value: f32 = value.trim().parse().ok()?;
    match kind {
        "aim" => Some(WeaponStroke::Aim(value.max(0.0))),
        "release" => Some(WeaponStroke::Release(value.clamp(0.0, 1.0))),
        "reload" => Some(WeaponStroke::Reload(value.clamp(0.0, 1.0))),
        _ => None,
    }
}

pub(crate) fn install(app: &mut App, options: &crate::asset_lab::LabOptions) {
    let hands = options
        .hand_pose
        .as_deref()
        .and_then(|name| HANDS.pose(name));
    if options.hand_pose.is_some() && hands.is_none() {
        warn!("unknown --hand-pose; hands keep their clip");
    }
    let stroke = options.stroke.as_deref().and_then(parse_stroke);
    if options.stroke.is_some() && stroke.is_none() {
        warn!("--stroke expects aim:SECONDS, release:T or reload:T");
    }
    app.insert_resource(LabMotion {
        expected_hands: options.instances,
        ..default()
    })
    .insert_resource(LabPose { stroke, hands })
    .init_resource::<MotionPerfStats>()
    .add_systems(PostUpdate, start.before(AnimationSystems))
    .add_systems(
        PostUpdate,
        (
            end_animation,
            hold_stroke,
            super::presentation::drive_components,
            ik::solve_rider_ik,
            hold_hands,
            super::presentation::pose_fingers,
            sample,
        )
            .chain()
            .after(AnimationSystems)
            .before(bevy::transform::TransformSystems::Propagate),
    );
}

pub(crate) fn enable_grip(
    commands: &mut Commands,
    subject: Entity,
    weapon: Entity,
    weapon_asset: &crate::assets::AssetId,
) {
    let mut state = RiderIkState::default();
    state.lod = AnimLodTier::Near;
    state.weapon_entity = Some(weapon);
    state.weapon_id = super::mount_profile::WEAPONS
        .iter()
        .find(|w| w.asset_id == weapon_asset.as_str())
        .map_or(0, |w| w.id);
    state.offhand_target = OffhandTarget::WeaponForend;
    state.offhand_target_weight = 1.0;
    commands
        .entity(subject)
        .insert((state, super::riders::AimTracker::default()));
}

/// A body with hands to pose and no weapon.
pub(crate) fn enable_hands(commands: &mut Commands, subject: Entity) {
    let mut state = RiderIkState::default();
    state.lod = AnimLodTier::Near;
    commands
        .entity(subject)
        .insert((state, super::riders::AimTracker::default()));
}

/// Keep the frozen stroke and aim the subject along its own facing.
fn hold_stroke(
    pose: Res<LabPose>,
    mut subjects: Query<(
        &GlobalTransform,
        &mut RiderIkState,
        &mut super::riders::AimTracker,
    )>,
) {
    for (transform, mut ik, mut aim) in &mut subjects {
        ik.stroke = pose.stroke.filter(|_| ik.weapon_entity.is_some());
        ik.reload = match ik.stroke {
            Some(WeaponStroke::Reload(t)) => Some((ik.weapon_id, t)),
            _ => None,
        };
        aim.owner_yaw = transform.rotation().to_euler(EulerRot::YXZ).0;
    }
}

fn hold_hands(pose: Res<LabPose>, mut subjects: Query<&mut RiderIkState>) {
    if let Some(hands) = pose.hands {
        for mut ik in &mut subjects {
            ik.hand_goal = [Some(hands), Some(hands)];
        }
    }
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
