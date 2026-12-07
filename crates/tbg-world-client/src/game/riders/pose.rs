//! Stride-phase-synced layered riding animation, IK target wiring, and climb alignment.

use bevy::{
    animation::graph::{AnimationNodeIndex, AnimationNodeType},
    prelude::*,
};

use super::{AimTracker, Equipped, SeatedRider, seat_for};
use crate::appearance::BodyMetrics;
use crate::assets::{AnimationBinding, AssetInstance, ResolvedSockets};
use crate::game::{
    avatar::{AvatarState, AvatarTarget},
    ik::{Gait, OffhandTarget, RiderIkState},
    locomotion::{Locomotion, apply},
    mount_profile::MountProfile,
    presentation::profile::{self as weapon_profile, RestSupport},
    scene::{Pooled, WorldCamera},
    secondary_motion::{AnimLodTier, MountMotionState, SecondaryMotion},
    sync::{ACTION_DISMOUNTING, ACTION_MOUNTING, ACTION_RELOAD},
};

/// Drive stride-phase-synchronized layered riding, secondary motion, IK inputs, and climb alignment.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(in crate::game) fn pose(
    time: Res<Time>,
    catalog: Res<crate::game::GameCatalog>,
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
            Option<&BodyMetrics>,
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
            Option<&mut SecondaryMotion>,
            Option<&mut RiderIkState>,
            Option<&BodyMetrics>,
        ),
        Without<SeatedRider>,
    >,
    parked: Query<
        (
            &AvatarTarget,
            &AvatarState,
            &AssetInstance,
            &ResolvedSockets,
            &Equipped,
        ),
        Without<Pooled>,
    >,
    globals: Query<&GlobalTransform>,
    mut weights: Local<Vec<(AnimationNodeIndex, f32, f32)>>,
) {
    let dt = time.delta_secs().min(1.0 / 30.0);
    let cam_pos = camera
        .single()
        .map(GlobalTransform::translation)
        .unwrap_or(Vec3::ZERO);

    let crowd_count = mounts.iter().len();
    for (target, state, locomotion, instance, equipped) in &mounts {
        let Some(human) = equipped.rider_human else {
            continue;
        };
        let Ok((mut transform, mut rider, mut aim, mut secondary, mut ik, binding, metrics)) =
            riders.get_mut(human)
        else {
            continue;
        };

        let profile = MountProfile::for_asset_id(instance.id.as_str());
        let lod =
            AnimLodTier::classify_crowded(target.local, state.shown.distance(cam_pos), crowd_count);
        let scale = state.scale.max(0.1);
        let rest_seat = seat_for(metrics);
        // Shoulder height over the seat follows a customized body's size.
        let body = metrics.map_or(1.0, |metrics| metrics.scale);
        rider.idle_time += dt;

        if secondary
            .last_world_pos
            .is_some_and(|prev| prev.distance(state.shown) > 2.5)
        {
            secondary.reset();
        }
        secondary.last_world_pos = Some(state.shown);

        rider.dismount = (target.action == ACTION_DISMOUNTING).then(|| {
            (1.0 - target.rider.ticks_left / f32::from(catalog.0.mount().rider().dismount_ticks()))
                .clamp(0.0, 1.0)
        });
        let dismount_progress = if let Some(binding) = binding {
            drive_seated_layers(
                binding,
                &mut players,
                &graphs,
                &clips,
                locomotion,
                &rider,
                &mut weights,
            )
        } else {
            0.0
        };

        let aiming_or_shooting = target.aim_at.is_some() && rider.dismount.is_none();
        aim.active = aiming_or_shooting;
        aim.mounted = true;
        aim.target = target.aim_at;
        aim.owner_yaw = state.yaw;
        aim.origin = state.shown
            + (Vec3::Y * (profile.base_seat_m + 0.47 * body) + profile.seat_offset) * scale;

        secondary.active = rider.dismount.is_none();
        secondary.lod = lod;
        secondary.bob_gain = profile.bob_gain;
        secondary.turn_lean_gain = profile.turn_lean_gain;
        secondary.response = match profile.family {
            crate::game::mount_profile::MountFamily::Raptor => 16.0,
            crate::game::mount_profile::MountFamily::Carnotaurus => 12.0,
            crate::game::mount_profile::MountFamily::Ankylosaurus => 9.0,
            crate::game::mount_profile::MountFamily::Parasaurolophus => 13.0,
            crate::game::mount_profile::MountFamily::Triceratops => 10.0,
            crate::game::mount_profile::MountFamily::Tyrannosaurus => 10.5,
            crate::game::mount_profile::MountFamily::Brontosaurus => 7.5,
        };
        secondary.motion = MountMotionState {
            stride_phase: locomotion.stride_phase(),
            presented_speed: state.speed,
            angular_velocity: state.yaw_rate,
            acceleration: state.acceleration,
            run_blend: locomotion.run_blend(),
            moving_blend: locomotion.moving_blend(),
            mount_scale: scale,
            support_bias: locomotion.foot_support(0) - locomotion.foot_support(1),
        };

        ik.lod = lod;
        ik.saddle_entity = equipped.saddle;
        ik.weapon_entity = equipped.weapon;
        ik.stowed = equipped.stowed;
        ik.weapon_id = target.weapon_id;
        ik.stroke = locomotion.weapon.stroke();
        ik.profile = Some(profile);
        ik.gait = gait(locomotion);
        ik.transition = rider.dismount.is_some();
        ik.leg_target_weight = rider
            .dismount
            .map_or(1.0, |p| 1.0 - super::transition::smooth((p - 0.55) / 0.22));
        ik.right_leg_factor = rider
            .dismount
            .map_or(1.0, |p| 1.0 - super::transition::smooth(p / 0.15));
        ik.reload = locomotion
            .weapon
            .reload_phase()
            .map(|phase| (target.weapon_id, phase));
        if aiming_or_shooting
            || ik.reload.is_some()
            || resting_support(&ik, true) == RestSupport::Weapon
        {
            ik.offhand_target = OffhandTarget::WeaponForend;
            ik.offhand_target_weight = 1.0;
        } else if target.action != ACTION_RELOAD {
            ik.offhand_target = OffhandTarget::SaddleHorn;
            ik.offhand_target_weight = rider
                .dismount
                .map_or(0.85, |p| 1.0 - super::transition::smooth((p - 0.68) / 0.25));
        } else {
            ik.offhand_target = OffhandTarget::None;
            ik.offhand_target_weight = 0.0;
        }

        *transform = Transform::from_translation((profile.seat_offset - rest_seat) / scale)
            .with_scale(Vec3::splat(1.0 / scale));
        if rider.dismount.is_some()
            && let Some(ground) = target.rider.landing
            && let Some(seat) = equipped.seat.and_then(|e| globals.get(e).ok())
        {
            let local = super::transition::root(
                seat,
                rest_seat,
                profile.seat_offset,
                ground,
                dismount_progress,
            );
            transform.translation = seat.affine().inverse().transform_point3(local.translation);
        }
    }

    for (target, state, locomotion, equipped, mut transform, aim, secondary, ik, metrics) in
        &mut climbers
    {
        let lod = AnimLodTier::classify(target.local, state.shown.distance(cam_pos));
        let aiming_on_foot =
            target.on_foot && target.aim_at.is_some() && target.action != ACTION_MOUNTING;
        if let Some(mut aim) = aim {
            aim.active = aiming_on_foot;
            aim.target = target.aim_at;
            aim.owner_yaw = state.yaw;
            aim.origin = state.shown + Vec3::Y * 1.38;
        }
        if let Some(mut secondary) = secondary {
            if secondary
                .last_world_pos
                .is_some_and(|prev| prev.distance(state.shown) > 2.5)
                || state.discontinuity
            {
                secondary.reset();
            }
            secondary.last_world_pos = Some(state.shown);
            // Critically-damped bipedal acceleration lean & corner banking on foot; the baked Walk/Run
            // clip owns the stride bob (`bob_gain = 0.0`), and aiming dampens inertial sway.
            secondary.active = target.on_foot && target.action != ACTION_MOUNTING;
            secondary.lod = lod;
            secondary.bob_gain = 0.0;
            secondary.turn_lean_gain = if aiming_on_foot { 0.12 } else { 0.52 };
            secondary.response = 15.0;
            secondary.motion = MountMotionState {
                stride_phase: locomotion.stride_phase(),
                presented_speed: state.speed,
                angular_velocity: state.yaw_rate,
                acceleration: if aiming_on_foot {
                    state.acceleration * 0.20
                } else {
                    state.acceleration * 0.65
                },
                run_blend: locomotion.run_blend(),
                moving_blend: locomotion.moving_blend(),
                mount_scale: 1.0,
                support_bias: 0.0,
            };
        }
        let mut ik = ik;
        if let Some(ref mut ik) = ik {
            ik.lod = lod;
            ik.saddle_entity = None;
            ik.weapon_entity = equipped.and_then(|eq| eq.weapon);
            ik.stowed = equipped.is_some_and(|eq| eq.stowed);
            ik.weapon_id = target.weapon_id;
            ik.stroke = locomotion.weapon.stroke();
            ik.profile = None;
            ik.gait = gait(locomotion);
            ik.transition = target.action == ACTION_MOUNTING;
            ik.leg_target_weight = 0.0;
            ik.reload = locomotion
                .weapon
                .reload_phase()
                .map(|phase| (target.weapon_id, phase));
            // A two-handed rest carry holds the weapon with both hands.
            let on_weapon = aiming_on_foot
                || ik.reload.is_some()
                || (!ik.transition && resting_support(ik, false) == RestSupport::Weapon);
            ik.offhand_target = if on_weapon {
                OffhandTarget::WeaponForend
            } else {
                OffhandTarget::None
            };
            ik.offhand_target_weight = if on_weapon { 1.0 } else { 0.0 };
        }
        if target.action != ACTION_MOUNTING {
            continue;
        }
        let Some(key) = target.rider.parked else {
            continue;
        };
        let Some((_, _, mount, sockets, tack)) = parked.iter().find(|(t, ..)| t.key == key) else {
            continue;
        };
        let Some(seat) = sockets
            .entities
            .get("rider")
            .and_then(|e| globals.get(*e).ok())
        else {
            continue;
        };
        let profile = MountProfile::for_asset_id(mount.id.as_str());
        let p = locomotion.climb_progress().unwrap_or(0.0);
        *transform = super::transition::root(
            seat,
            seat_for(metrics),
            profile.seat_offset,
            state.shown,
            1.0 - p,
        );
        if let Some(mut ik) = ik {
            ik.saddle_entity = tack.saddle;
            ik.profile = Some(profile);
            ik.offhand_target = OffhandTarget::SaddleHorn;
            ik.offhand_target_weight = super::transition::smooth(p / 0.22);
            ik.leg_target_weight = super::transition::smooth((p - 0.18) / 0.18);
            ik.right_leg_factor = super::transition::smooth((p - 0.70) / 0.22);
        }
    }
}

/// The gait the rest carry follows: how far the clips blend toward walking and running, and the
/// stride's phase.
fn gait(locomotion: &Locomotion) -> Gait {
    Gait {
        moving: locomotion.moving_blend(),
        run: locomotion.run_blend(),
        phase: locomotion.stride_phase(),
    }
}

/// Where the hand that does not carry the weapon rests (seated or standing), by the weapon's
/// profile; the saddle horn (seated) or the clip (standing) with no weapon in hand.
fn resting_support(ik: &RiderIkState, seated: bool) -> RestSupport {
    let fallback = if seated {
        RestSupport::Horn
    } else {
        RestSupport::Free
    };
    if ik.weapon_entity.is_none() || ik.stowed || ik.stroke.is_some() {
        return fallback;
    }
    weapon_profile::for_weapon(ik.weapon_id)
        .rest
        .mode(seated)
        .map_or(fallback, |mode| mode.support)
}

fn drive_seated_layers(
    binding: &AnimationBinding,
    players: &mut Query<(&mut AnimationPlayer, &AnimationGraphHandle)>,
    graphs: &Assets<AnimationGraph>,
    clips: &Assets<AnimationClip>,
    locomotion: &Locomotion,
    rider: &SeatedRider,
    weights: &mut Vec<(AnimationNodeIndex, f32, f32)>,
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

    weights.clear();

    if let Some(progress) = rider.dismount {
        if let Some(node) = binding.node("dismount")
            && let Some(duration) = dur(node)
        {
            let seek = (progress * duration).min(duration - 0.001);
            weights.push((node, 1.0, seek));
            apply(&mut player, binding, weights);
            return (seek / duration).clamp(0.0, 1.0);
        }
        return 0.0;
    }

    let [walk_phase, run_phase] = locomotion.rider_phases();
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
            weights.push((node, walk_w, walk_phase * duration));
        } else if let Some(node) = binding.node("ride_run")
            && let Some(duration) = dur(node)
        {
            weights.push((node, walk_w, run_phase * duration));
        }
    }
    if run_w > 0.005
        && let Some(node) = binding.node("ride_run")
        && let Some(duration) = dur(node)
    {
        weights.push((node, run_w, run_phase * duration));
    }

    locomotion.weapon.sample(true, binding, dur, weights);
    apply(&mut player, binding, weights);
    0.0
}
