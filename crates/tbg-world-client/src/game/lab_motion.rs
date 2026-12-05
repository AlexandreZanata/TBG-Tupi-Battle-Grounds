//! Exercise the gameplay hand solvers and time the animation schedule in the offline Asset Lab,
//! and hold Pose Lab strokes and hand poses for captures (ART-015 contact review).

use super::ik::{self, Gait, MotionPerfStats, OffhandTarget, RiderIkState, WeaponStroke};
use super::presentation::hands::{HANDS, HandPose};
use super::presentation::profile::{self as weapon_profile, RestSupport, Side};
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
    /// One compact sample per frame (`--trace-frames`), for transition probes.
    trace_on: bool,
    trace: Vec<serde_json::Value>,
}

/// Seconds since every Pose Lab subject settled, written by the lab's animation driver.
#[derive(Resource, Default)]
pub(crate) struct LabClock(pub f32);

/// The parsed `--timeline`, empty when the lab holds one frozen stroke.
#[derive(Resource, Default)]
pub(crate) struct LabTimeline(pub Vec<super::lab_timeline::Entry>);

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
    let timeline = options
        .timeline
        .as_deref()
        .map(|text| {
            super::lab_timeline::parse(text).unwrap_or_else(|error| {
                warn!("--timeline ignored: {error}");
                Vec::new()
            })
        })
        .unwrap_or_default();
    app.init_resource::<LabClock>()
        .insert_resource(LabTimeline(timeline));
    app.insert_resource(LabMotion {
        expected_hands: options.instances,
        trace_on: options.trace_frames,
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
            hold_play,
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
#[allow(clippy::too_many_arguments)]
fn snapshot(
    time: Res<Time>,
    clock: Res<LabClock>,
    mut motion: ResMut<LabMotion>,
    subjects: Query<(
        Entity,
        &RiderIkState,
        Option<&crate::assets::AssetInstance>,
        Option<&crate::assets::AimBones>,
    )>,
    instances: Query<&crate::assets::AssetInstance>,
    sockets_q: Query<&crate::assets::ResolvedSockets>,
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
        let volumes = mount_volumes(ik, &globals);
        // Seated: the mount torso and neck capsules the weapon and arms are kept out of.
        let mount =
            ik.saddle_entity
                .zip(volumes[0].zip(volumes[1]))
                .and_then(|(saddle, (torso, neck))| {
                    let frame = globals.get(saddle).ok()?;
                    Some(serde_json::json!({
                        "a": torso.a.to_array(),
                        "b": torso.b.to_array(),
                        "r": torso.r,
                        "neck": {"a": neck.a.to_array(), "b": neck.b.to_array(), "r": neck.r},
                        "saddle": affine(frame),
                        "saddle_nodes": nodes(saddle, None, &children, &named),
                    }))
                });
        let around = ik::arm_clearance::Surroundings {
            body_id: asset.map_or("human_base", |a| a.id.as_str()),
            mount: volumes,
            // The motion lab measures the published bodies at their authored size.
            fit: Vec3::ONE,
        };
        let clearance = bones
            .map(|b| [Side::Left, Side::Right].map(|side| arm_contact(b, &around, side, &globals)));
        let weapon_palm_gap_mm = weapon_palm_gap_mm(entity, ik, &sockets_q, &globals);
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
            "arm_clearance": clearance,
            "shrug": ik.shrugs(),
            "gait": [ik.gait.moving, ik.gait.run, ik.gait.phase],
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
                "rest_miss_m": report.rest_miss,
                "rest_turn_deg": report.rest_turn.to_degrees(),
                "weapon_palm_gap_mm": weapon_palm_gap_mm,
            },
        }));
    }
    if motion.trace_on
        && let Some(first) = list.first()
    {
        let at = |bone: &str| first["nodes"][bone]["t"].clone();
        let rot = |bone: &str| first["nodes"][bone]["r"].clone();
        let sample = serde_json::json!({
            "t": time.elapsed_secs(),
            "clock": clock.0,
            "stroke": first["stroke"],
            "rest_weight": first["rest_weight"],
            "pose_weight": first["pose_weight"],
            "offhand_weight": first["offhand_weight"],
            "arm_clearance": first["arm_clearance"],
            "shrug": first["shrug"],
            "shoulder_l": at("upperarm_l"),
            "shoulder_r": at("upperarm_r"),
            "hand_l": at("hand_l"),
            "hand_r": at("hand_r"),
            "hand_l_rot": rot("hand_l"),
            "hand_r_rot": rot("hand_r"),
            "elbow_l": at("forearm_l"),
            "elbow_r": at("forearm_r"),
            "weapon": first["weapon"]["world"]["t"],
            "weapon_palm_gap_mm": first["report"]["weapon_palm_gap_mm"],
            "report": first["report"],
        });
        motion.trace.push(sample);
    }
    motion.pose = serde_json::Value::Array(list);
}

fn socket_world(
    entity: Entity,
    key: &str,
    sockets_q: &Query<&crate::assets::ResolvedSockets>,
    globals: &Query<&GlobalTransform>,
) -> Option<GlobalTransform> {
    let sockets = sockets_q.get(entity).ok()?;
    let target = *sockets.entities.get(key)?;
    globals.get(target).ok().copied()
}

fn weapon_palm_gap_mm(
    body: Entity,
    ik: &RiderIkState,
    sockets_q: &Query<&crate::assets::ResolvedSockets>,
    globals: &Query<&GlobalTransform>,
) -> Option<f32> {
    if ik.stowed || (ik.pose_weight() < 0.01 && ik.rest_weight() < 0.01) {
        return None;
    }
    let w = ik.weapon_entity?;
    let profile = weapon_profile::for_weapon(ik.weapon_id);
    let body_palm_name = match profile.primary {
        Side::Left => "palm_l",
        Side::Right => "palm_r",
    };
    let body_palm = socket_world(body, body_palm_name, sockets_q, globals)?;
    let weapon_w = globals.get(w).ok()?;
    let frame = profile.palm_primary;
    let local_at = frame
        .at
        .or_else(|| {
            frame
                .socket
                .and_then(|k| {
                    socket_world(w, k, sockets_q, globals)
                        .or_else(|| socket_world(w, "grip_left", sockets_q, globals))
                })
                .or_else(|| socket_world(w, "hand_primary", sockets_q, globals))
                .map(|g| g.reparented_to(weapon_w).translation)
        })
        .unwrap_or(Vec3::ZERO);
    let weapon_palm = weapon_w.transform_point(local_at);
    Some((body_palm.translation().distance(weapon_palm) * 1000.0 * 100.0).round() / 100.0)
}

/// The mount's torso and neck capsules in world space while seated, as the IK places them.
fn mount_volumes(
    ik: &RiderIkState,
    globals: &Query<&GlobalTransform>,
) -> [Option<ik::volumes::Capsule>; 2] {
    let (Some(saddle), Some(profile)) = (ik.saddle_entity, ik.profile) else {
        return [None, None];
    };
    let Ok(frame) = globals.get(saddle) else {
        return [None, None];
    };
    let scale = frame.scale().x.abs().max(0.1);
    let capsule = |a: Vec3, b: Vec3, r: f32| {
        Some(ik::volumes::Capsule {
            a: frame.transform_point(a),
            b: frame.transform_point(b),
            r: r * scale,
        })
    };
    let (torso_a, torso_b, torso_r) = profile.upper_torso_capsule();
    [
        capsule(torso_a, torso_b, torso_r),
        capsule(
            profile.neck_capsule_a,
            profile.neck_capsule_b,
            profile.neck_capsule_radius,
        ),
    ]
}

/// How one arm stands against its clearance volumes on the propagated pose (ART-015 V2).
fn arm_contact(
    bones: &crate::assets::AimBones,
    around: &ik::arm_clearance::Surroundings,
    side: Side,
    globals: &Query<&GlobalTransform>,
) -> Option<serde_json::Value> {
    let guard =
        ik::arm_clearance::ArmGuard::posed(bones, around, side, |e| globals.get(e).ok().copied())?;
    let (upper, fore, hand) = match side {
        Side::Left => (bones.upperarm_l, bones.forearm_l, bones.hand_l),
        Side::Right => (bones.upperarm_r, bones.forearm_r, bones.hand_r),
    };
    let at = |e| globals.get(e).ok().map(GlobalTransform::translation);
    let contact = guard.contact(at(upper)?, at(fore)?, at(hand)?);
    Some(serde_json::json!({
        "depth_mm": (contact.depth * 1000.0 * 10.0).round() / 10.0,
        "region": format!("{:?}", contact.region),
    }))
}

/// A standing subject the lab drives as play does on foot.
#[derive(Component)]
pub(crate) struct LabPlay;

/// The gait a lab clip stands for: a walk or a run moves the rest carry as play's locomotion does.
pub(super) fn lab_gait(animation: Option<&str>) -> Gait {
    match animation {
        Some("walk" | "ride_walk") => Gait {
            moving: 1.0,
            run: 0.0,
            phase: 0.0,
        },
        Some("run" | "ride_run") => Gait {
            moving: 1.0,
            run: 1.0,
            phase: 0.0,
        },
        _ => Gait::default(),
    }
}

/// `--play`: the subject holds its weapon as play's on-foot rider does (`riders::pose`).
pub(crate) fn enable_play(
    commands: &mut Commands,
    subject: Entity,
    weapon: Entity,
    weapon_asset: &crate::assets::AssetId,
    animation: Option<&str>,
) {
    let mut state = RiderIkState::default();
    state.lod = AnimLodTier::Local;
    state.weapon_entity = Some(weapon);
    state.weapon_id = weapon_id(weapon_asset);
    state.gait = lab_gait(animation);
    commands
        .entity(subject)
        .insert((state, LabPlay, super::riders::AimTracker::default()));
}

/// The standing support hand as `riders::pose` drives it: on the forend while a stroke runs or a
/// two-handed rest holds it there, left to the clip otherwise.
fn hold_play(mut subjects: Query<&mut RiderIkState, With<LabPlay>>) {
    for mut ik in &mut subjects {
        let two_handed = ik.stroke.is_none()
            && weapon_profile::for_weapon(ik.weapon_id)
                .rest
                .mode(false)
                .is_some_and(|m| m.support == RestSupport::Weapon);
        (ik.offhand_target, ik.offhand_target_weight) = if ik.stroke.is_some() || two_handed {
            (OffhandTarget::WeaponForend, 1.0)
        } else {
            (OffhandTarget::None, 0.0)
        };
    }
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
    time: Res<Time>,
    pose: Res<LabPose>,
    timeline: Res<LabTimeline>,
    clock: Res<LabClock>,
    released: Option<Res<Released>>,
    mut gait_seeded: Local<bool>,
    mut subjects: Query<(
        &GlobalTransform,
        &mut RiderIkState,
        &mut super::riders::AimTracker,
    )>,
) {
    let dt = time.delta_secs().min(1.0 / 30.0);
    let blend = 1.0 - (-dt * 10.0).exp();
    let scripted = (!timeline.0.is_empty()).then(|| super::lab_timeline::at(&timeline.0, clock.0));
    for (transform, mut ik, mut aim) in &mut subjects {
        ik.stroke = match &scripted {
            Some(sample) => sample.stroke.filter(|_| ik.weapon_entity.is_some()),
            None => pose
                .stroke
                .filter(|_| ik.weapon_entity.is_some() && released.is_none()),
        };
        if let Some(target_gait) = scripted.as_ref().and_then(|s| s.gait) {
            if !*gait_seeded && clock.0 <= dt * 2.0 {
                ik.gait = target_gait;
            } else {
                ik.gait.moving += (target_gait.moving - ik.gait.moving) * blend;
                ik.gait.run += (target_gait.run - ik.gait.run) * blend;
                let rate = 1.3 + 0.9 * ik.gait.run;
                ik.gait.phase = (ik.gait.phase + dt * rate * ik.gait.moving).fract();
            }
        }
        ik.reload = match ik.stroke {
            Some(WeaponStroke::Reload(t)) => Some((ik.weapon_id, t)),
            _ => None,
        };
        aim.owner_yaw = transform.rotation().to_euler(EulerRot::YXZ).0;
        aim.pitch = pose.pitch;
    }
    if scripted.as_ref().and_then(|s| s.gait).is_some() && clock.0 > 0.0 {
        *gait_seeded = true;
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
            "trace": self.trace,
        })
    }
}
