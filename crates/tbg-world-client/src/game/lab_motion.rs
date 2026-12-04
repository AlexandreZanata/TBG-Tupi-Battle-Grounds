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
    /// The last propagated pose of every subject, for the offline contact validator.
    pose: serde_json::Value,
}

/// Pose Lab state: a frozen weapon stroke and an optional hand pose for every lab subject.
#[derive(Resource, Clone)]
struct LabPose {
    stroke: Option<WeaponStroke>,
    hands: Option<HandPose>,
    pitch: f32,
}

/// Present once the Pose Lab let go of its frozen stroke (`--rest-after`): the rider fades to rest.
#[derive(Resource)]
struct Released;

/// Let go of the frozen stroke, as play does when a shot or reload ends.
pub(crate) fn release_stroke(commands: &mut Commands) {
    commands.insert_resource(Released);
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
    .insert_resource(LabPose {
        stroke,
        hands,
        pitch: options.aim_pitch.clamp(-0.94, 0.92),
    })
    .init_resource::<MotionPerfStats>()
    .add_systems(PostUpdate, start.before(AnimationSystems))
    .add_systems(
        PostUpdate,
        (
            end_animation,
            hold_stroke,
            super::lab_mount::hold_seat,
            super::presentation::drive_components,
            ik::solve_rider_ik,
            hold_hands,
            super::presentation::pose_fingers,
            sample,
        )
            .chain()
            .after(AnimationSystems)
            .before(bevy::transform::TransformSystems::Propagate),
    )
    .add_systems(
        PostUpdate,
        snapshot.after(bevy::transform::TransformSystems::Propagate),
    );
}

fn affine(g: &GlobalTransform) -> serde_json::Value {
    let (scale, rotation, translation) = g.to_scale_rotation_translation();
    let r = |v: f32| (f64::from(v) * 1e6).round() / 1e6;
    serde_json::json!({
        "t": translation.to_array().map(r),
        "r": rotation.to_array().map(r),
        "s": scale.to_array().map(r),
    })
}

/// Every named node under `root` with its world transform, the weapon's own subtree apart.
fn nodes(
    root: Entity,
    skip: Option<Entity>,
    children: &Query<&Children>,
    named: &Query<(&Name, &GlobalTransform)>,
) -> serde_json::Map<String, serde_json::Value> {
    let mut out = serde_json::Map::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if Some(entity) == skip {
            continue;
        }
        if let Ok((name, global)) = named.get(entity) {
            out.entry(name.as_str().to_owned())
                .or_insert_with(|| affine(global));
        }
        if let Ok(list) = children.get(entity) {
            stack.extend(list.iter());
        }
    }
    out
}

/// Record the propagated pose: bones, sockets, the held weapon and what the contact chain reached.
fn snapshot(
    mut motion: ResMut<LabMotion>,
    subjects: Query<(
        Entity,
        &RiderIkState,
        Option<&crate::assets::AssetInstance>,
        Option<&crate::assets::AimBones>,
    )>,
    instances: Query<&crate::assets::AssetInstance>,
    children: Query<&Children>,
    named: Query<(&Name, &GlobalTransform)>,
    globals: Query<&GlobalTransform>,
) {
    let mut list = Vec::new();
    for (entity, ik, asset, bones) in &subjects {
        let weapon = ik.weapon_entity.and_then(|w| {
            Some(serde_json::json!({
                "asset": instances.get(w).ok()?.id.as_str(),
                "world": affine(globals.get(w).ok()?),
                "nodes": nodes(w, None, &children, &named),
            }))
        });
        let report = ik.report;
        // Seated: the mount torso capsule the weapon is kept out of, in world space.
        let mount = ik
            .saddle_entity
            .zip(ik.profile)
            .and_then(|(saddle, profile)| {
                let frame = globals.get(saddle).ok()?;
                let point = |p: Vec3| frame.transform_point(p).to_array();
                Some(serde_json::json!({
                    "a": point(profile.torso_capsule_a),
                    "b": point(profile.torso_capsule_b),
                    "r": profile.torso_capsule_radius * frame.scale().x.abs().max(0.1),
                    "saddle": affine(frame),
                    "saddle_nodes": nodes(saddle, None, &children, &named),
                }))
            });
        list.push(serde_json::json!({
            "asset": asset.map(|a| a.id.as_str()),
            "stroke": format!("{:?}", ik.stroke),
            "offhand": format!("{:?}", ik.offhand_target),
            "offhand_weight": ik.offhand_weight,
            "pose_weight": ik.pose_weight(),
            "rest_weight": ik.rest_weight(),
            "support_goal": ik.debug_grip_l.map(|goal| goal.to_array()),
            "support_pole": ik
                .debug_support_pole
                .map(|(elbow, pole)| [elbow.to_array(), pole.to_array()]),
            "mount": mount,
            "nodes": nodes(entity, ik.weapon_entity, &children, &named),
            "weapon": weapon,
            "bind": bones.map(|b| serde_json::json!({
                "arm_poles": b.arm_poles.map(|arm| arm.map(|p| p.to_array())),
                "wrist_rest": b.wrist_rest.map(|q| q.to_array()),
            })),
            "report": {
                "weapon_depth_m": report.weapon_depth,
                "placement_valid": report.placement_valid,
                "primary_short_m": report.primary_short,
                "primary_phase": report.primary_phase.name(),
                "primary_miss_m": report.primary_miss,
                "primary_contact": report.primary_contact,
                "primary_strain_rad": report.primary_strain,
                "support_phase": report.support_phase.name(),
                "support_miss_m": report.support_miss,
                "support_contact": report.support_contact,
                "support_short_m": report.support_short,
                "support_strain_rad": report.support_strain,
                "wrist_primary_deg": report.wrists[0].map(f32::to_degrees),
                "wrist_support_deg": report.wrists[1].map(f32::to_degrees),
            },
        }));
    }
    motion.pose = serde_json::Value::Array(list);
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
    state.weapon_id = weapon_id(weapon_asset);
    state.offhand_target = OffhandTarget::WeaponForend;
    state.offhand_target_weight = 1.0;
    commands
        .entity(subject)
        .insert((state, super::riders::AimTracker::default()));
}

/// The catalog weapon an equipment asset presents; 0 for one outside the Hunter's Bag.
pub(super) fn weapon_id(asset: &crate::assets::AssetId) -> u8 {
    super::mount_profile::WEAPONS
        .iter()
        .find(|w| w.asset_id == asset.as_str())
        .map_or(0, |w| w.id)
}

/// A body with hands to pose and no weapon.
pub(crate) fn enable_hands(commands: &mut Commands, subject: Entity) {
    let mut state = RiderIkState::default();
    state.lod = AnimLodTier::Near;
    commands
        .entity(subject)
        .insert((state, super::riders::AimTracker::default()));
}

/// Keep the frozen stroke, until released, and aim the subject along its own facing.
fn hold_stroke(
    pose: Res<LabPose>,
    released: Option<Res<Released>>,
    mut subjects: Query<(
        &GlobalTransform,
        &mut RiderIkState,
        &mut super::riders::AimTracker,
    )>,
) {
    for (transform, mut ik, mut aim) in &mut subjects {
        ik.stroke = pose
            .stroke
            .filter(|_| ik.weapon_entity.is_some() && released.is_none());
        ik.reload = match ik.stroke {
            Some(WeaponStroke::Reload(t)) => Some((ik.weapon_id, t)),
            _ => None,
        };
        aim.owner_yaw = transform.rotation().to_euler(EulerRot::YXZ).0;
        aim.pitch = pose.pitch;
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
            "pose": self.pose,
        })
    }
}
