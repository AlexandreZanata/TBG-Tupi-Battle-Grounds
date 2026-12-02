//! Stride-phase-synced layered riding animation, IK target wiring, and climb alignment.

use bevy::{
    animation::graph::{AnimationNodeIndex, AnimationNodeType},
    prelude::*,
};

use super::{AimTracker, Equipped, LAYERED_WEIGHT, MOUNT_SEARCH_M, SEAT, SeatedRider};
use crate::assets::{AnimationBinding, AssetInstance, ResolvedSockets};
use crate::game::{
    avatar::{AvatarState, AvatarTarget},
    ik::{OffhandTarget, RiderIkState},
    locomotion::{Locomotion, apply},
    mount_profile::{MountProfile, weapon_profile},
    scene::{Pooled, WorldCamera},
    secondary_motion::{AnimLodTier, MountMotionState, SecondaryMotion},
    sync::{ACTION_DISMOUNTING, ACTION_DUAL_ATTACK, ACTION_MOUNTING, ACTION_RELOAD, ACTION_SHOOT},
};

/// Drive stride-phase-synchronized layered riding, secondary motion, IK inputs, and climb alignment.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(in crate::game) fn pose(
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

        if secondary
            .last_world_pos
            .is_some_and(|prev| prev.distance(state.shown) > 2.5)
        {
            secondary.reset();
        }
        secondary.last_world_pos = Some(state.shown);

        if target.action_seq != rider.last_shot_seq
            && matches!(target.action, ACTION_SHOOT | ACTION_DUAL_ATTACK)
        {
            secondary.kick(weapon_profile(target.weapon_id).recoil_kick);
        }
        rider.last_shot_seq = target.action_seq;

        rider.dismount = (target.action == ACTION_DISMOUNTING)
            .then(|| rider.dismount.map_or(0.0, |elapsed| elapsed + dt));
        rider.shoot = matches!(target.action, ACTION_SHOOT | ACTION_DUAL_ATTACK)
            .then(|| rider.shoot.map_or(0.0, |elapsed| elapsed + dt));
        rider.reload = (target.action == ACTION_RELOAD)
            .then(|| rider.reload.map_or(0.0, |elapsed| elapsed + dt));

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

        let aiming_or_shooting =
            target.aim_at.is_some() && rider.dismount.is_none() && rider.reload.is_none();
        aim.active = aiming_or_shooting;
        aim.lod = lod;
        aim.target = target.aim_at;
        aim.owner_yaw = state.yaw;
        aim.origin = state.shown + (Vec3::Y * profile.base_seat_m + profile.seat_offset) * scale;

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

        ik.lod = lod;
        ik.saddle_entity = equipped.saddle;
        ik.weapon_entity = equipped.weapon;
        ik.profile = Some(profile);
        ik.leg_target_weight = if rider.dismount.is_none() { 1.0 } else { 0.0 };
        if aiming_or_shooting {
            ik.offhand_target = OffhandTarget::WeaponForend;
            ik.offhand_target_weight = 1.0;
        } else if rider.dismount.is_none() && rider.reload.is_none() {
            ik.offhand_target = OffhandTarget::SaddleHorn;
            ik.offhand_target_weight = 0.85;
        } else {
            ik.offhand_target = OffhandTarget::None;
            ik.offhand_target_weight = 0.0;
        }

        let lower = if rider.dismount.is_some() {
            dismount_progress
        } else {
            0.0
        };
        let seat_shift = profile.seat_offset * (1.0 - lower);
        let lowered = SEAT - seat_shift + Vec3::Y * profile.base_seat_m * (scale - 1.0) * lower;
        *transform =
            Transform::from_translation(-lowered / scale).with_scale(Vec3::splat(1.0 / scale));
    }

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
            ik.offhand_target = if aiming_on_foot {
                OffhandTarget::WeaponForend
            } else {
                OffhandTarget::None
            };
            ik.offhand_target_weight = if aiming_on_foot { 1.0 } else { 0.0 };
        }
        if target.action != ACTION_MOUNTING {
            continue;
        }
        let Some((seat, scale, base_seat_m)) = nearest_seat(state.shown, &parked, &globals) else {
            continue;
        };
        let progress = locomotion.climb_progress().unwrap_or(0.0);
        let lowered = SEAT + Vec3::Y * base_seat_m * (scale - 1.0) * (1.0 - progress);
        let (_, rotation, translation) = seat.to_scale_rotation_translation();
        *transform =
            Transform::from_translation(translation - rotation * lowered).with_rotation(rotation);
    }
}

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
