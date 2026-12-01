//! Saddles, riders and climbs (ADR-0027, AF07, ART-007). Presentation only.
//!
//! Every mount, ridden or parked, wears the saddle at `socket_saddle`. A
//! ridden mount carries the human base: an anchor follows `socket_rider`
//! and the human hangs under it so its rest `socket_seat` sits on the seat
//! (ART-007-I07), counter-scaled so Evolution growth never resizes the
//! rider. Riding clips follow the mount's speed; on the dismount action the
//! rider plays `dismount`. A rider on foot that climbs on plays `mount`
//! (driven by locomotion) at the seat of the parked mount beside it.
//!
//! Mounted clips are authored for the base form's seat height; on larger
//! forms the climb's feet are lowered gradually so they meet the ground.

use bevy::prelude::*;

use super::{
    avatar::{AvatarState, AvatarTarget},
    locomotion::{Locomotion, apply},
    scene::Pooled,
    sync::{ACTION_DISMOUNTING, ACTION_MOUNTING},
};
use crate::assets::{AnimationBinding, AssetId, ResolvedSockets, spawn_asset};

const SADDLE: &str = "raptor_saddle";
const RIDER: &str = "human_base";
/// The human's rest `socket_seat` relative to its feet (AF06 evidence).
const SEAT: Vec3 = Vec3::new(-0.006, 0.835, -0.014);
/// The base form's `socket_rider` above the ground (AF07 evidence, H_ref).
const BASE_SEAT_M: f32 = 1.48;
/// The mount runs above this speed; the rider switches to its run pose.
const RIDE_RUN_MPS: f32 = 0.6;
/// A climbing rider looks for its parked mount this close (m).
const MOUNT_SEARCH_M: f32 = 4.0;

/// What one mount avatar wears.
#[derive(Component, Default, Clone, Copy)]
pub(super) struct Equipped {
    saddle: Option<Entity>,
    seat: Option<Entity>,
}

/// The anchor at `socket_rider`; its child is the seated human.
#[derive(Component)]
pub(super) struct Seat;

#[derive(Component, Default)]
pub(super) struct SeatedRider {
    dismount: Option<f32>,
}

/// Add or remove saddles and riders as mounts are ridden, parked or reused.
pub(super) fn equip(
    mut commands: Commands,
    avatars: Query<(Entity, &AvatarTarget, Option<&Equipped>), Without<Pooled>>,
) {
    let (Some(saddle), Some(rider)) = (AssetId::parse(SADDLE), AssetId::parse(RIDER)) else {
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
                commands
                    .entity(human)
                    .insert((SeatedRider::default(), ChildOf(seat)));
                after.seat = Some(seat);
            }
            (false, Some(seat)) => {
                commands.entity(seat).despawn();
                after.seat = None;
            }
            _ => {}
        }
        // Only mounts carry the marker, so riders on foot stay free to climb.
        if before.saddle != after.saddle || before.seat != after.seat {
            commands.entity(owner).insert(after);
        }
    }
}

/// Seat the riders, choose their clips, and place climbing riders.
#[allow(clippy::type_complexity)]
pub(super) fn pose(
    time: Res<Time>,
    graphs: Res<Assets<AnimationGraph>>,
    clips: Res<Assets<AnimationClip>>,
    mounts: Query<(&AvatarTarget, &AvatarState, &Equipped), Without<Pooled>>,
    seats: Query<&Children, With<Seat>>,
    mut riders: Query<
        (&mut Transform, &mut SeatedRider, Option<&AnimationBinding>),
        Without<AvatarTarget>,
    >,
    mut players: Query<(&mut AnimationPlayer, &AnimationGraphHandle)>,
    mut climbers: Query<
        (&AvatarTarget, &AvatarState, &Locomotion, &mut Transform),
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
        let Ok((mut transform, mut rider, binding)) = riders.get_mut(human) else {
            continue;
        };
        let scale = state.scale.max(0.1);
        rider.dismount = (target.action == ACTION_DISMOUNTING)
            .then(|| rider.dismount.map_or(0.0, |elapsed| elapsed + dt));
        let (clip, time_in) = match rider.dismount {
            Some(elapsed) => ("dismount", elapsed),
            None if state.speed > RIDE_RUN_MPS => ("ride_run", time.elapsed_secs()),
            None => ("ride_idle", time.elapsed_secs()),
        };
        let progress = binding
            .zip(Some(clip))
            .and_then(|(binding, clip)| play(binding, clip, time_in, &mut players, &graphs, &clips))
            .unwrap_or(0.0);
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
    for (target, state, locomotion, mut transform) in &mut climbers {
        if target.action != ACTION_MOUNTING {
            continue;
        }
        let Some(seat) = nearest_seat(state.shown, &parked, &globals) else {
            continue;
        };
        let (seat, scale) = seat;
        // Feet start on the ground of a grown mount and rise to the seat.
        let progress = locomotion.climb_progress().unwrap_or(0.0);
        let lowered = SEAT + Vec3::Y * BASE_SEAT_M * (scale - 1.0) * (1.0 - progress);
        let (_, rotation, translation) = seat.to_scale_rotation_translation();
        *transform =
            Transform::from_translation(translation - rotation * lowered).with_rotation(rotation);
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
    let looping = clip != "dismount";
    let seek = if looping {
        time_in % duration
    } else {
        time_in.min(duration)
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
