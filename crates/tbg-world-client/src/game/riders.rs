//! Saddles, riders, multi-weapon attachments, stride-synced layered riding, and multi-bone Aim Offset
//! (ADR-0027, ADR-0028, ADR-0030, MOTION01-06). Presentation only.
//!
//! - Selects the exact fitted saddle (`raptor_saddle`, `carnotaurus_saddle`, `ankylosaurus_saddle`)
//!   from `MountProfile::for_asset_id`.
//! - Dynamically swaps the equipped 3D weapon (`besta_tupi`, `bacamarte_silex`, `carabina_explorador`)
//!   on `socket_weapon_right` whenever `target.weapon_id` changes for both local and remote players.
//! - Drives seated riding clips (`ride_idle`, `ride_walk`, `ride_run`) strictly from the mount's live
//!   `stride_phase` and layers masked upper-body weapon clips (`ride_aim`, `ride_shoot`, `ride_reload`)
//!   cleanly on top so shooting on the move NEVER freezes or snaps the lower body.
//! - Feeds `SecondaryMotion` and `RiderIkState` (Two-Bone Leg IK to live stirrup sockets + Off-Hand
//!   Weapon IK to `socket_grip_left`).

use std::f32::consts::{PI, TAU};

use bevy::{
    animation::graph::{AnimationNodeIndex, AnimationNodeType},
    prelude::*,
};

use super::{
    avatar::{AvatarState, AvatarTarget},
    ik::{MotionPerfStats, RiderIkState},
    locomotion::{Locomotion, apply},
    mount_profile::{MountProfile, weapon_profile},
    scene::{Pooled, WorldCamera},
    secondary_motion::{AnimLodTier, MountMotionState, SecondaryMotion},
    sync::{ACTION_DISMOUNTING, ACTION_MOUNTING, ACTION_RELOAD, ACTION_SHOOT},
};
use crate::assets::{
    AimBones, AnimationBinding, AssetId, AssetInstance, ResolvedSockets, spawn_asset,
};

const RIDER: &str = "human_base";
/// The human's rest `socket_seat` relative to its feet (AF06 evidence).
const SEAT: Vec3 = Vec3::new(-0.006, 0.835, -0.014);
/// A climbing rider looks for its parked mount this close (m).
const MOUNT_SEARCH_M: f32 = 4.0;
/// Maximum procedural upper-body aim twist left/right (radians, ~75 deg).
const MAX_AIM_YAW: f32 = 1.31;
/// Maximum procedural aim pitch down/up (radians).
const MIN_AIM_PITCH: f32 = -0.56;
const MAX_AIM_PITCH: f32 = 0.42;
/// Upper-body masked layer weight matching `locomotion::LAYERED_WEIGHT`.
const LAYERED_WEIGHT: f32 = 8.0;

/// What one mount or on-foot rider avatar wears.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct Equipped {
    pub saddle: Option<Entity>,
    pub seat: Option<Entity>,
    pub rider_human: Option<Entity>,
    pub weapon: Option<Entity>,
    pub weapon_id: u8,
}

impl Equipped {
    /// Active weapon entity (either on the seated human or on-foot avatar).
    pub const fn active_weapon(self) -> Option<Entity> {
        self.weapon
    }
}

/// The anchor at `socket_rider`; its child is the seated human.
#[derive(Component)]
pub(super) struct Seat;

#[derive(Component, Default)]
pub(super) struct SeatedRider {
    dismount: Option<f32>,
    shoot: Option<f32>,
    reload: Option<f32>,
    idle_time: f32,
    last_shot_seq: u16,
}

/// Smoothly tracked procedural multi-bone upper-body Aim Offset applied post-animation (MOTION06).
#[derive(Component, Default)]
pub(super) struct AimTracker {
    pub active: bool,
    pub lod: AnimLodTier,
    pub target: Option<Vec3>,
    pub origin: Vec3,
    pub owner_yaw: f32,
    pub yaw: f32,
    pub pitch: f32,
}

/// Attach/remove per-family saddles, riders, and active Hunter's Bag weapons as lifetimes change.
pub(super) fn equip(
    mut commands: Commands,
    avatars: Query<(Entity, &AvatarTarget, &AssetInstance, Option<&Equipped>), Without<Pooled>>,
) {
    let Some(rider_id) = AssetId::parse(RIDER) else {
        return;
    };
    for (owner, target, instance, equipped) in &avatars {
        let profile = MountProfile::for_asset_id(instance.id.as_str());
        let weapon_cfg = weapon_profile(target.weapon_id);
        let (Some(saddle_id), Some(weapon_id_asset)) = (
            AssetId::parse(profile.saddle_asset),
            AssetId::parse(weapon_cfg.asset_id),
        ) else {
            continue;
        };

        let before = equipped.copied().unwrap_or_default();
        let mut after = before;

        // 1. Mount-specific fitted saddle on `socket_saddle`.
        match (target.saddled, after.saddle) {
            (true, None) => {
                let item = spawn_asset(&mut commands, saddle_id, Transform::IDENTITY);
                commands.entity(item).insert(crate::assets::AttachedTo {
                    owner,
                    socket: "saddle".to_owned(),
                });
                after.saddle = Some(item);
            }
            (false, Some(item)) => {
                commands.entity(item).despawn();
                after.saddle = None;
            }
            _ => {}
        }

        // 2. Seated human at `socket_rider` with SecondaryMotion, AimTracker, and RiderIkState.
        match (target.ridden, after.seat) {
            (true, None) => {
                let seat = commands
                    .spawn((
                        Seat,
                        Transform::IDENTITY,
                        Visibility::Hidden,
                        crate::assets::AttachedTo {
                            owner,
                            socket: "rider".to_owned(),
                        },
                    ))
                    .id();
                let human = spawn_asset(&mut commands, rider_id.clone(), Transform::IDENTITY);
                commands.entity(human).insert((
                    SeatedRider {
                        last_shot_seq: target.action_seq,
                        ..default()
                    },
                    AimTracker::default(),
                    SecondaryMotion::default(),
                    RiderIkState::default(),
                    ChildOf(seat),
                ));
                let weapon =
                    spawn_asset(&mut commands, weapon_id_asset.clone(), Transform::IDENTITY);
                commands.entity(weapon).insert(crate::assets::AttachedTo {
                    owner: human,
                    socket: "weapon_right".to_owned(),
                });
                after.seat = Some(seat);
                after.rider_human = Some(human);
                after.weapon = Some(weapon);
                after.weapon_id = target.weapon_id;
            }
            (false, Some(seat)) => {
                if let Some(weapon) = after.weapon.take() {
                    commands.entity(weapon).despawn();
                }
                commands.entity(seat).despawn();
                after.seat = None;
                after.rider_human = None;
            }
            _ => {}
        }

        // 3. On-foot weapon + trackers directly on the humanoid avatar.
        if target.on_foot {
            if after.weapon.is_none() {
                let weapon =
                    spawn_asset(&mut commands, weapon_id_asset.clone(), Transform::IDENTITY);
                commands.entity(weapon).insert(crate::assets::AttachedTo {
                    owner,
                    socket: "weapon_right".to_owned(),
                });
                commands.entity(owner).insert((
                    AimTracker::default(),
                    SecondaryMotion::default(),
                    RiderIkState::default(),
                ));
                after.weapon = Some(weapon);
                after.weapon_id = target.weapon_id;
            }
        } else if !target.ridden
            && let Some(weapon) = after.weapon.take()
        {
            commands.entity(weapon).despawn();
        }

        // 4. Live weapon swap when the player equips another weapon from the Hunter's Bag!
        if (target.ridden || target.on_foot)
            && after.weapon.is_some()
            && after.weapon_id != target.weapon_id
        {
            if let Some(old_weapon) = after.weapon.take() {
                commands.entity(old_weapon).despawn();
            }
            let weapon_owner = if target.ridden {
                after.rider_human.unwrap_or(owner)
            } else {
                owner
            };
            let new_weapon = spawn_asset(&mut commands, weapon_id_asset, Transform::IDENTITY);
            commands
                .entity(new_weapon)
                .insert(crate::assets::AttachedTo {
                    owner: weapon_owner,
                    socket: "weapon_right".to_owned(),
                });
            after.weapon = Some(new_weapon);
            after.weapon_id = target.weapon_id;
        }

        if before.saddle != after.saddle
            || before.seat != after.seat
            || before.rider_human != after.rider_human
            || before.weapon != after.weapon
            || before.weapon_id != after.weapon_id
        {
            commands.entity(owner).insert(after);
        }
    }
}

/// Drive stride-phase-synchronized layered riding, secondary motion, IK inputs, and climb alignment.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn pose(
    time: Res<Time>,
    graphs: Res<Assets<AnimationGraph>>,
    clips: Res<Assets<AnimationClip>>,
    camera: Query<&GlobalTransform, With<WorldCamera>>,
    mounts: Query<
        (
            &AvatarTarget,
            &AvatarState,
            &Locomotion,
            &AssetInstance,
            &Equipped,
        ),
        Without<Pooled>,
    >,
    mut riders: Query<
        (
            &mut Transform,
            &mut SeatedRider,
            &mut AimTracker,
            &mut SecondaryMotion,
            &mut RiderIkState,
            Option<&AnimationBinding>,
        ),
        Without<AvatarTarget>,
    >,
    mut players: Query<(&mut AnimationPlayer, &AnimationGraphHandle)>,
    mut climbers: Query<
        (
            &AvatarTarget,
            &AvatarState,
            &Locomotion,
            Option<&Equipped>,
            &mut Transform,
            Option<&mut AimTracker>,
            Option<&mut RiderIkState>,
        ),
        Without<SeatedRider>,
    >,
    parked: Query<
        (
            &AvatarTarget,
            &AvatarState,
            &AssetInstance,
            &ResolvedSockets,
        ),
        Without<Pooled>,
    >,
    globals: Query<&GlobalTransform>,
) {
    let dt = time.delta_secs().min(1.0 / 30.0);
    let cam_pos = camera
        .single()
        .map(GlobalTransform::translation)
        .unwrap_or(Vec3::ZERO);

    for (target, state, locomotion, instance, equipped) in &mounts {
        let Some(human) = equipped.rider_human else {
            continue;
        };
        let Ok((mut transform, mut rider, mut aim, mut secondary, mut ik, binding)) =
            riders.get_mut(human)
        else {
            continue;
        };

        let profile = MountProfile::for_asset_id(instance.id.as_str());
        let lod = AnimLodTier::classify(target.local, state.shown.distance(cam_pos));
        let scale = state.scale.max(0.1);
        rider.idle_time += dt;

        // Detect teleport/respawn jumps and reset secondary spring cleanly (MOTION04).
        if secondary
            .last_world_pos
            .is_some_and(|prev| prev.distance(state.shown) > 2.5)
        {
            secondary.reset();
        }
        secondary.last_world_pos = Some(state.shown);

        // Kick secondary recoil spring whenever a new authoritative shot fires (MOTION07).
        if target.action_seq != rider.last_shot_seq && target.action == ACTION_SHOOT {
            secondary.kick(weapon_profile(target.weapon_id).recoil_kick);
        }
        rider.last_shot_seq = target.action_seq;

        rider.dismount = (target.action == ACTION_DISMOUNTING)
            .then(|| rider.dismount.map_or(0.0, |elapsed| elapsed + dt));
        rider.shoot = (target.action == ACTION_SHOOT)
            .then(|| rider.shoot.map_or(0.0, |elapsed| elapsed + dt));
        rider.reload = (target.action == ACTION_RELOAD)
            .then(|| rider.reload.map_or(0.0, |elapsed| elapsed + dt));

        // Layered animation evaluation (MOTION04 + MOTION05):
        // Base layer = stride-phase-synced `ride_idle` + `ride_walk` + `ride_run`.
        // Upper layer = masked `ride_aim` / `ride_shoot` / `ride_reload` (never stops legs!).
        let dismount_progress = if let Some(binding) = binding {
            drive_seated_layers(
                binding,
                &mut players,
                &graphs,
                &clips,
                locomotion,
                &rider,
                target.aim_at.is_some(),
            )
        } else {
            0.0
        };

        // Update multi-bone Aim Offset inputs.
        let aiming_or_shooting =
            target.aim_at.is_some() && rider.dismount.is_none() && rider.reload.is_none();
        aim.active = aiming_or_shooting;
        aim.lod = lod;
        aim.target = target.aim_at;
        aim.owner_yaw = state.yaw;
        aim.origin = state.shown + Vec3::Y * (profile.base_seat_m * scale);

        // Update critically damped SecondaryMotion from real MountMotionState.
        secondary.active = rider.dismount.is_none();
        secondary.lod = lod;
        secondary.bob_gain = profile.bob_gain;
        secondary.turn_lean_gain = profile.turn_lean_gain;
        secondary.motion = MountMotionState {
            stride_phase: locomotion.stride_phase(),
            presented_speed: state.speed,
            angular_velocity: state.yaw_rate,
            acceleration: state.acceleration,
            run_blend: locomotion.run_blend(),
            moving_blend: locomotion.moving_blend(),
            mount_scale: scale,
        };

        // Update Two-Bone Leg IK (stirrups) & Off-Hand Weapon IK (foregrip) inputs.
        ik.lod = lod;
        ik.saddle_entity = equipped.saddle;
        ik.weapon_entity = equipped.weapon;
        ik.profile = Some(profile);
        ik.leg_target_weight = if rider.dismount.is_none() { 1.0 } else { 0.0 };
        ik.offhand_target_weight = if aiming_or_shooting { 1.0 } else { 0.0 };

        // Feet reach the ground of a grown mount smoothly by the end of Dismount.
        let lower = if rider.dismount.is_some() {
            dismount_progress
        } else {
            0.0
        };
        let lowered = SEAT + Vec3::Y * profile.base_seat_m * (scale - 1.0) * lower;
        *transform =
            Transform::from_translation(-lowered / scale).with_scale(Vec3::splat(1.0 / scale));
    }

    // On-foot riders: Aim Offset, Off-Hand Weapon IK, and motion-warped Mount climb alignment.
    for (target, state, locomotion, equipped, mut transform, aim, ik) in &mut climbers {
        let lod = AnimLodTier::classify(target.local, state.shown.distance(cam_pos));
        let aiming_on_foot = target.on_foot
            && target.aim_at.is_some()
            && target.action != ACTION_MOUNTING
            && target.action != ACTION_RELOAD;
        if let Some(mut aim) = aim {
            aim.active = aiming_on_foot;
            aim.lod = lod;
            aim.target = target.aim_at;
            aim.owner_yaw = state.yaw;
            aim.origin = state.shown + Vec3::Y * 1.38;
        }
        if let Some(mut ik) = ik {
            ik.lod = lod;
            ik.saddle_entity = None;
            ik.weapon_entity = equipped.and_then(|eq| eq.weapon);
            ik.profile = None;
            ik.leg_target_weight = 0.0;
            ik.offhand_target_weight = if aiming_on_foot { 1.0 } else { 0.0 };
        }
        if target.action != ACTION_MOUNTING {
            continue;
        }
        let Some((seat, scale, base_seat_m)) = nearest_seat(state.shown, &parked, &globals) else {
            continue;
        };
        // Smooth motion-warped climb onto the parked mount's live seat socket (MOTION10).
        let progress = locomotion.climb_progress().unwrap_or(0.0);
        let lowered = SEAT + Vec3::Y * base_seat_m * (scale - 1.0) * (1.0 - progress);
        let (_, rotation, translation) = seat.to_scale_rotation_translation();
        *transform =
            Transform::from_translation(translation - rotation * lowered).with_rotation(rotation);
    }
}

/// Evaluate layered mounted animation graph:
/// - Base layer (`ride_idle` + `ride_walk` + `ride_run`) synced to mount `stride_phase`
/// - Upper-body masked layer (`ride_aim` / `ride_shoot` / `ride_reload`) over base layer!
fn drive_seated_layers(
    binding: &AnimationBinding,
    players: &mut Query<(&mut AnimationPlayer, &AnimationGraphHandle)>,
    graphs: &Assets<AnimationGraph>,
    clips: &Assets<AnimationClip>,
    locomotion: &Locomotion,
    rider: &SeatedRider,
    aiming: bool,
) -> f32 {
    let Ok((mut player, graph_handle)) = players.get_mut(binding.player()) else {
        return 0.0;
    };
    let Some(graph) = graphs.get(graph_handle) else {
        return 0.0;
    };
    let dur = |node: AnimationNodeIndex| -> Option<f32> {
        match &graph.get(node)?.node_type {
            AnimationNodeType::Clip(handle) => clips.get(handle).map(|c| c.duration().max(0.01)),
            _ => None,
        }
    };

    let mut weights: Vec<(AnimationNodeIndex, f32, f32)> = Vec::with_capacity(5);

    // Full-body dismount takes exclusive control while climbing down.
    if let Some(elapsed) = rider.dismount {
        if let Some(node) = binding.node("dismount")
            && let Some(duration) = dur(node)
        {
            let seek = elapsed.min(duration - 0.001);
            weights.push((node, 1.0, seek));
            apply(&mut player, binding, &weights);
            return (seek / duration).clamp(0.0, 1.0);
        }
        return 0.0;
    }

    // 1. Base layer synchronized directly to the mount's live stride phase (MOTION04).
    let phase = locomotion.stride_phase();
    let moving = locomotion.moving_blend();
    let run_blend = locomotion.run_blend();
    let idle_w = (1.0 - moving).clamp(0.0, 1.0);
    let walk_w = (moving * (1.0 - run_blend)).clamp(0.0, 1.0);
    let run_w = (moving * run_blend).clamp(0.0, 1.0);

    if idle_w > 0.005
        && let Some(node) = binding.node("ride_idle")
        && let Some(duration) = dur(node)
    {
        weights.push((node, idle_w, rider.idle_time % duration));
    }
    if walk_w > 0.005 {
        if let Some(node) = binding.node("ride_walk")
            && let Some(duration) = dur(node)
        {
            weights.push((node, walk_w, phase * duration));
        } else if let Some(node) = binding.node("ride_run")
            && let Some(duration) = dur(node)
        {
            weights.push((node, walk_w, phase * duration));
        }
    }
    if run_w > 0.005
        && let Some(node) = binding.node("ride_run")
        && let Some(duration) = dur(node)
    {
        weights.push((node, run_w, phase * duration));
    }

    // 2. Masked upper-body weapon layer (pelvis & legs masked out in `assets/layers.rs`!).
    let upper = if let Some(elapsed) = rider.shoot {
        Some(("ride_shoot", elapsed, false))
    } else if let Some(elapsed) = rider.reload {
        Some(("ride_reload", elapsed, false))
    } else if aiming {
        Some(("ride_aim", rider.idle_time, true))
    } else {
        None
    };
    if let Some((clip_name, elapsed, looping)) = upper
        && let Some(node) = binding.node(clip_name)
        && let Some(duration) = dur(node)
    {
        let seek = if looping {
            elapsed % duration
        } else {
            elapsed.min(duration - 0.001)
        };
        weights.push((node, LAYERED_WEIGHT, seek));
    }

    apply(&mut player, binding, &weights);
    0.0
}

/// Multi-bone smoothed upper-body Aim Offset (MOTION06): runs in `PostUpdate`
/// after `secondary_motion`, distributing yaw & pitch across `spine_01`,
/// `spine_02`, `spine_03`, `neck`, and `head` before `ik::solve_rider_ik`.
pub(super) fn aim_upper_body(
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
                let pitch = delta.y.atan2(planar).clamp(MIN_AIM_PITCH, MAX_AIM_PITCH);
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
        // Ergonomic multi-bone Aim Offset distribution (100% yaw & pitch distributed
        // naturally from lumbar spine through chest, neck, and head!).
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

/// The seat of the parked mount nearest a climbing rider, with its scale and base height.
fn nearest_seat(
    at: Vec3,
    parked: &Query<
        (
            &AvatarTarget,
            &AvatarState,
            &AssetInstance,
            &ResolvedSockets,
        ),
        Without<Pooled>,
    >,
    globals: &Query<&GlobalTransform>,
) -> Option<(GlobalTransform, f32, f32)> {
    parked
        .iter()
        .filter(|(target, _, _, _)| target.saddled && !target.ridden)
        .filter(|(_, state, _, _)| state.shown.distance(at) <= MOUNT_SEARCH_M)
        .min_by(|a, b| a.1.shown.distance(at).total_cmp(&b.1.shown.distance(at)))
        .and_then(|(_, state, instance, sockets)| {
            let seat = *sockets.entities.get("rider")?;
            let profile = MountProfile::for_asset_id(instance.id.as_str());
            Some((*globals.get(seat).ok()?, state.scale, profile.base_seat_m))
        })
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}
