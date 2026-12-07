//! The third-person camera trails the explorer's heading, so the view looks where the explorer
//! faces and the ground ahead fills it. It follows while the explorer moves or turns and holds
//! still otherwise; with the movement keys held it follows only a heading that stays in front of
//! the camera, so strafing is a straight line and never a circle.

use super::Look;
use crate::game::{
    GameFrame,
    avatar::{AvatarState, AvatarTarget},
    scene::Pooled,
};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// How fast the camera swings behind the explorer, per second at full weight.
const FOLLOW_RATE: f32 = 2.2;
/// A faster swing for Home, which asks for the view back right now.
const RECENTRE_RATE: f32 = 6.;
/// Presented speed (m/s) and turn rate (rad/s) past which the explorer counts as going somewhere.
const MOVING_MPS: f32 = 0.6;
const TURNING_RAD_S: f32 = 0.35;

/// The camera yaw (`avatar::follow_transform_with`'s) that stands straight behind `heading`, the
/// angle the explorer's forward `Quat::from_rotation_y(heading) * Vec3::Z` faces.
pub(super) fn behind(heading: f32) -> f32 {
    wrap(heading + PI)
}

/// How hard the camera follows, 0 to 1. `gap` is how far the camera is from behind the explorer.
/// Standing still it holds. With the movement keys held the explorer's heading is the player's own
/// doing, so the camera follows only a heading in front of it; a click or Auto-Farm decides the
/// heading itself and the camera follows it all the way round.
pub(super) fn weight(gap: f32, keyed: bool, moving: bool) -> f32 {
    if !moving {
        0.
    } else if keyed {
        gap.cos().max(0.)
    } else {
        1.
    }
}

/// One frame of the follow: the share of the gap to close.
pub(super) fn blend(weight: f32, rate: f32, dt: f32) -> f32 {
    1. - (-rate * weight * dt).exp()
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// Keeps the camera's base behind the local explorer. Runs after the avatar presents its heading
/// and before the camera is placed.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    time: Res<Time>,
    frame: Res<GameFrame>,
    keys: Res<ButtonInput<KeyCode>>,
    local: Query<(&AvatarTarget, &AvatarState), Without<Pooled>>,
    mut look: ResMut<Look>,
    mut epoch: Local<Option<u64>>,
) {
    let Some((_, state)) = local.iter().find(|(target, _)| target.local) else {
        return;
    };
    let behind = behind(state.yaw);
    let cut = *epoch != Some(frame.epoch) || state.discontinuity;
    *epoch = Some(frame.epoch);
    let first = look.first;
    let orbit = &mut look.orbit;
    // First person owns the heading, and a drag holds the camera where the hand put it.
    if first || cut || !orbit.is_aligned() {
        orbit.follow(behind, 1.);
        return;
    }
    if orbit.dragging() {
        return;
    }
    let dt = time.delta_secs();
    if orbit.is_recentring() {
        orbit.follow(behind, blend(1., RECENTRE_RATE, dt));
        return;
    }
    let keyed = crate::game::input::direction(&keys, true) != (0, 0);
    let moving = state.speed > MOVING_MPS || state.yaw_rate.abs() > TURNING_RAD_S;
    let gap = wrap(behind - orbit.base_yaw());
    let weight = weight(gap, keyed, moving);
    if weight > 0. {
        orbit.follow(behind, blend(weight, FOLLOW_RATE, dt));
    }
}

#[cfg(test)]
mod tests;
