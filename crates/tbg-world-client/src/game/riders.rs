//! Saddles, riders, Besta Tupi weapon attachment, climbs and upper-body aim tracking
//! (ADR-0027, ADR-0028, AF07, ART-007). Presentation only.
//!
//! Every mount, ridden or parked, wears the saddle at `socket_saddle`. A
//! ridden mount carries `human_base` at `socket_rider`, counter-scaled so
//! Evolution growth never resizes the rider. Every human — seated or on foot —
//! carries `besta_tupi` at `socket_weapon_right`. Seated riding clips follow
//! dismount, shoot, reload, aim, run and idle; post-animation upper-body spine
//! tracking smoothly points the torso, arms, head and Besta Tupi toward the
//! targeted animal without snapping legs or saddle posture.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::{
    avatar::{AvatarState, AvatarTarget},
    locomotion::{Locomotion, apply},
    scene::Pooled,
    sync::{ACTION_DISMOUNTING, ACTION_MOUNTING, ACTION_RELOAD, ACTION_SHOOT},
};
use crate::assets::{AimBones, AnimationBinding, AssetId, ResolvedSockets, spawn_asset};

const SADDLE: &str = "raptor_saddle";
const RIDER: &str = "human_base";
const WEAPON: &str = "besta_tupi";
/// The human's rest `socket_seat` relative to its feet (AF06 evidence).
const SEAT: Vec3 = Vec3::new(-0.006, 0.835, -0.014);
/// The base form's `socket_rider` above the ground (AF07 evidence, H_ref).
const BASE_SEAT_M: f32 = 1.48;
/// The mount runs above this speed; the rider switches to its run pose.
const RIDE_RUN_MPS: f32 = 0.6;
/// A climbing rider looks for its parked mount this close (m).
const MOUNT_SEARCH_M: f32 = 4.0;
/// Maximum procedural upper-body aim twist left/right (radians, ~75 deg).
const MAX_AIM_YAW: f32 = 1.31;
/// Maximum procedural aim pitch down/up (radians).
const MIN_AIM_PITCH: f32 = -0.56;
const MAX_AIM_PITCH: f32 = 0.42;

/// What one mount or on-foot rider avatar wears.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct Equipped {
    saddle: Option<Entity>,
    seat: Option<Entity>,
    weapon: Option<Entity>,
}

/// The anchor at `socket_rider`; its child is the seated human.
#[derive(Component)]
pub(super) struct Seat;

#[derive(Component, Default)]
pub(super) struct SeatedRider {
    dismount: Option<f32>,
    shoot: Option<f32>,
    reload: Option<f32>,
}

/// Smoothly tracked procedural upper-body aim angles applied post-animation (ADR-0028).
#[derive(Component, Default)]
pub(super) struct AimTracker {
    pub active: bool,
    pub target: Option<Vec3>,
    pub origin: Vec3,
    pub owner_yaw: f32,
    pub yaw: f32,
    pub pitch: f32,
}

/// Add or remove saddles, riders and Besta Tupi crossbows as lifetimes change state.
pub(super) fn equip(
    mut commands: Commands,
    avatars: Query<(Entity, &AvatarTarget, Option<&Equipped>), Without<Pooled>>,
) {
    let (Some(saddle), Some(rider), Some(weapon)) = (
        AssetId::parse(SADDLE),
        AssetId::parse(RIDER),
        AssetId::parse(WEAPON),
    ) else {
        return;
    };
    for (owner, target, equipped) in &avatars {
        let before = equipped.copied().unwrap_or_default();
        let mut after = before;
        match (target.saddled, after.saddle) {
            (true, None) => {
                let item = spawn_asset(&mut commands, saddle.clone(), Transform::IDENTITY);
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
                let human = spawn_asset(&mut commands, rider.clone(), Transform::IDENTITY);
                commands.entity(human).insert((
                    SeatedRider::default(),
                    AimTracker::default(),
                    ChildOf(seat),
                ));
                let bow = spawn_asset(&mut commands, weapon.clone(), Transform::IDENTITY);
                commands.entity(bow).insert(crate::assets::AttachedTo {
                    owner: human,
                    socket: "weapon_right".to_owned(),
                });
                after.seat = Some(seat);
            }
            (false, Some(seat)) => {
                commands.entity(seat).despawn();
                after.seat = None;
            }
            _ => {}
        }
        match (target.on_foot, after.weapon) {
            (true, None) => {
                let bow = spawn_asset(&mut commands, weapon.clone(), Transform::IDENTITY);
                commands.entity(bow).insert(crate::assets::AttachedTo {
                    owner,
                    socket: "weapon_right".to_owned(),
                });
                commands.entity(owner).insert(AimTracker::default());
                after.weapon = Some(bow);
            }
            (false, Some(bow)) => {
                commands.entity(bow).despawn();
                after.weapon = None;
            }
            _ => {}
        }
        if before.saddle != after.saddle
            || before.seat != after.seat
            || before.weapon != after.weapon
        {
            commands.entity(owner).insert(after);
        }
    }
}

/// Seat the riders, choose their clips, update aim trackers, and place climbing riders.
#[allow(clippy::type_complexity)]
pub(super) fn pose(
    time: Res<Time>,
    graphs: Res<Assets<AnimationGraph>>,
    clips: Res<Assets<AnimationClip>>,
    mounts: Query<(&AvatarTarget, &AvatarState, &Equipped), Without<Pooled>>,
    seats: Query<&Children, With<Seat>>,
    mut riders: Query<
        (
            &mut Transform,
            &mut SeatedRider,
            &mut AimTracker,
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
            &mut Transform,
            Option<&mut AimTracker>,
        ),
        Without<SeatedRider>,
    >,
    parked: Query<(&AvatarTarget, &AvatarState, &ResolvedSockets), Without<Pooled>>,
    globals: Query<&GlobalTransform>,
) {
    let dt = time.delta_secs();
    for (target, state, equipped) in &mounts {
        let Some(human) = equipped
            .seat
            .and_then(|seat| seats.get(seat).ok())
            .and_then(|children| children.first().copied())
        else {
            continue;
        };
        let Ok((mut transform, mut rider, mut aim, binding)) = riders.get_mut(human) else {
            continue;
        };
        let scale = state.scale.max(0.1);
        rider.dismount = (target.action == ACTION_DISMOUNTING)
            .then(|| rider.dismount.map_or(0.0, |elapsed| elapsed + dt));
        rider.shoot = (target.action == ACTION_SHOOT)
            .then(|| rider.shoot.map_or(0.0, |elapsed| elapsed + dt));
        rider.reload = (target.action == ACTION_RELOAD)
            .then(|| rider.reload.map_or(0.0, |elapsed| elapsed + dt));
        let (clip, time_in) = if let Some(elapsed) = rider.dismount {
            ("dismount", elapsed)
        } else if let Some(elapsed) = rider.shoot {
            ("ride_shoot", elapsed)
        } else if let Some(elapsed) = rider.reload {
            ("ride_reload", elapsed)
        } else if target.aim_at.is_some() {
            ("ride_aim", time.elapsed_secs())
        } else if state.speed > RIDE_RUN_MPS {
            ("ride_run", time.elapsed_secs())
        } else {
            ("ride_idle", time.elapsed_secs())
        };
        let progress = binding
            .zip(Some(clip))
            .and_then(|(binding, clip)| play(binding, clip, time_in, &mut players, &graphs, &clips))
            .unwrap_or(0.0);
        // Feed procedural spine tracking whenever aiming or shooting while seated.
        aim.active = target.aim_at.is_some() && rider.dismount.is_none() && rider.reload.is_none();
        aim.target = target.aim_at;
        aim.owner_yaw = state.yaw;
        aim.origin = state.shown + Vec3::Y * (1.42 * scale);

        // Feet reach the ground of a grown mount by the end of the climb down.
        let lower = if rider.dismount.is_some() {
            progress
        } else {
            0.0
        };
        let lowered = SEAT + Vec3::Y * BASE_SEAT_M * (scale - 1.0) * lower;
        *transform =
            Transform::from_translation(-lowered / scale).with_scale(Vec3::splat(1.0 / scale));
    }
    for (target, state, locomotion, mut transform, aim) in &mut climbers {
        if let Some(mut aim) = aim {
            aim.active = target.on_foot
                && target.aim_at.is_some()
                && target.action != ACTION_MOUNTING
                && target.action != ACTION_RELOAD;
            aim.target = target.aim_at;
            aim.owner_yaw = state.yaw;
            aim.origin = state.shown + Vec3::Y * 1.38;
        }
        if target.action != ACTION_MOUNTING {
            continue;
        }
        let Some((seat, scale)) = nearest_seat(state.shown, &parked, &globals) else {
            continue;
        };
        // Feet start on the ground of a grown mount and rise to the seat.
        let progress = locomotion.climb_progress().unwrap_or(0.0);
        let lowered = SEAT + Vec3::Y * BASE_SEAT_M * (scale - 1.0) * (1.0 - progress);
        let (_, rotation, translation) = seat.to_scale_rotation_translation();
        *transform =
            Transform::from_translation(translation - rotation * lowered).with_rotation(rotation);
    }
}

/// Post-animation additive upper-body tracking (ADR-0028): runs after
/// `AnimationSystems` and before `TransformSystems::Propagate` so the torso,
/// arms, head and Besta Tupi point cleanly at the targeted animal every frame.
pub(super) fn aim_upper_body(
    time: Res<Time>,
    mut trackers: Query<(&AimBones, &mut AimTracker)>,
    mut transforms: Query<&mut Transform>,
) {
    let dt = time.delta_secs().min(1.0 / 30.0);
    let blend = 1.0 - (-dt * 12.0).exp();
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
        if tracker.yaw.abs() + tracker.pitch.abs() < 0.002 {
            continue;
        }
        // In humanoid_v1 glTF, spine_02/03 local +Y is world +Y (yaw) and local +Z is
        // world +X (left), so positive rotation around +Z pitches downward (-pitch).
        let rot_02 = Quat::from_rotation_y(tracker.yaw * 0.45)
            * Quat::from_rotation_z(-tracker.pitch * 0.45);
        let rot_03 = Quat::from_rotation_y(tracker.yaw * 0.55)
            * Quat::from_rotation_z(-tracker.pitch * 0.55);
        if let Ok(mut tf) = transforms.get_mut(bones.spine_02) {
            tf.rotation = (tf.rotation * rot_02).normalize();
        }
        if let Ok(mut tf) = transforms.get_mut(bones.spine_03) {
            tf.rotation = (tf.rotation * rot_03).normalize();
        }
    }
}

/// Play one clip at a time on a seated rider; returns its progress 0 to 1.
fn play(
    binding: &AnimationBinding,
    clip: &str,
    time_in: f32,
    players: &mut Query<(&mut AnimationPlayer, &AnimationGraphHandle)>,
    graphs: &Assets<AnimationGraph>,
    clips: &Assets<AnimationClip>,
) -> Option<f32> {
    let node = binding.node(clip)?;
    let (mut player, graph) = players.get_mut(binding.player()).ok()?;
    let duration = match &graphs.get(graph)?.get(node)?.node_type {
        bevy::animation::graph::AnimationNodeType::Clip(handle) => {
            clips.get(handle)?.duration().max(0.01)
        }
        _ => return None,
    };
    let looping = !matches!(clip, "dismount" | "ride_shoot" | "ride_reload");
    let seek = if looping {
        time_in % duration
    } else {
        time_in.min(duration - 0.001)
    };
    apply(&mut player, binding, &[(node, 1.0, seek)]);
    Some(if looping { 0.0 } else { seek / duration })
}

/// The seat of the parked mount nearest a climbing rider, with its scale.
fn nearest_seat(
    at: Vec3,
    parked: &Query<(&AvatarTarget, &AvatarState, &ResolvedSockets), Without<Pooled>>,
    globals: &Query<&GlobalTransform>,
) -> Option<(GlobalTransform, f32)> {
    parked
        .iter()
        .filter(|(target, _, _)| target.saddled && !target.ridden)
        .filter(|(_, state, _)| state.shown.distance(at) <= MOUNT_SEARCH_M)
        .min_by(|a, b| a.1.shown.distance(at).total_cmp(&b.1.shown.distance(at)))
        .and_then(|(_, state, sockets)| {
            let socket = sockets.entities.get("rider")?;
            Some((*globals.get(*socket).ok()?, state.scale))
        })
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}
