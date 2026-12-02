//! Action feedback, muzzle-socket projectiles, flintlock flash/smoke VFX, and shot deduplication
//! (`ADR-0024`, `ADR-0028`, `ADR-0030`, `MOTION07`). Presentation only.

mod assets;
mod projectiles;
mod telegraphs;

pub(super) use assets::setup;
pub(super) use projectiles::spawn_from_muzzle_sockets;

use std::{collections::BTreeMap, time::Duration};

use bevy::prelude::*;

use assets::{Bolt, EffectAssets, Fading, Kind, Telegraph, spawn};
use projectiles::update_projectiles;
use telegraphs::{spawn_telegraph, update_telegraphs};

use crate::assets::{AnimationBinding, AssetInstance};
use crate::game::{
    attack_style::strike_state,
    avatar::{AvatarState, AvatarTarget},
    bodies::Bodies,
    orders::{Order, Orders},
    scene::Pooled,
    sync::{ACTION_DUAL_ATTACK, ACTION_SHOOT},
};

const TARGET_SEARCH_M: f32 = 5.0;
const OWN_STRIKE_ECHO_S: f32 = 0.6;
const STRIKE: u8 = 1;
pub(super) const WINDUP: u8 = 2;

/// Strikes and shots the local player just requested for instant response.
#[derive(Resource, Default)]
pub(super) struct Strikes {
    pub local_started: Option<Duration>,
    pub local_shot: Option<Duration>,
}

/// Pending shot queued during `Update` and materialized in `PostUpdate`.
#[derive(Clone, Copy)]
pub(super) struct PendingShot {
    pub shooter: Entity,
    pub weapon_id: u8,
    pub dest: Vec3,
    pub fallback_origin: Vec3,
    pub forward: Vec3,
    pub now: f32,
}

#[derive(Resource, Default)]
pub(in crate::game) struct PendingShots(pub(super) Vec<PendingShot>);

#[derive(Default)]
pub(in crate::game) struct Seen {
    pub marker: Option<(tbg_world_core::Position, Duration)>,
    pub hits: BTreeMap<Entity, u32>,
    pub scales: BTreeMap<Entity, f32>,
    pub local_strike_at: f32,
    pub local_optimistic_pending: bool,
    pub local_optimistic_at: f32,
    pub warned: Vec<Entity>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn update(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EffectAssets>,
    orders: Res<Orders>,
    bodies: Res<Bodies>,
    mut strikes: ResMut<Strikes>,
    mut pending_shots: ResMut<PendingShots>,
    mut avatars: Query<
        (
            Entity,
            &AvatarTarget,
            &mut AvatarState,
            &AssetInstance,
            Option<&AnimationBinding>,
        ),
        Without<Pooled>,
    >,
    mut fading: Query<(Entity, &Fading, &mut Transform), (Without<Telegraph>, Without<Bolt>)>,
    mut telegraphs: Query<(Entity, &Telegraph, &mut Transform), (Without<Fading>, Without<Bolt>)>,
    mut bolts: Query<(Entity, &Bolt, &mut Transform), (Without<Fading>, Without<Telegraph>)>,
    mut seen: Local<Seen>,
) {
    let now = time.elapsed_secs();
    let dt = time.delta_secs().min(1.0 / 30.0);
    if orders.marker != seen.marker
        && let Some((point, _)) = orders.marker
    {
        let at = Vec3::new(point.x_cm as f32, 0.0, point.z_cm as f32) * 0.01;
        spawn(&mut commands, &assets, Kind::Order, at, Vec3::ZERO, now);
    }
    seen.marker = orders.marker;
    let bodies_seen: Vec<(Entity, (u64, u64), Vec3, String)> = avatars
        .iter()
        .map(|(entity, target, state, instance, _)| {
            (
                entity,
                target.key,
                state.shown,
                instance.id.as_str().to_owned(),
            )
        })
        .collect();
    seen.hits
        .retain(|entity, _| bodies_seen.iter().any(|body| body.0 == *entity));
    seen.scales
        .retain(|entity, _| bodies_seen.iter().any(|body| body.0 == *entity));

    let local_requested = strikes.local_started.take().is_some();
    if local_requested {
        seen.local_strike_at = now;
    }
    let local_shot = strikes.local_shot.take().is_some();
    if seen.local_optimistic_pending && now - seen.local_optimistic_at > 1.2 {
        seen.local_optimistic_pending = false;
    }

    let engaged = match orders.order {
        Order::Engage(key) => Some(key),
        _ => None,
    };

    for (entity, target, mut state, instance, binding) in &mut avatars {
        let seq_advanced = target.action_seq != state.last_action_seq;
        let echo = target.local && now - seen.local_strike_at < OWN_STRIKE_ECHO_S;
        let rising_strike = target.action == STRIKE && state.last_action != STRIKE && !echo;
        let rising_dual = target.action == ACTION_DUAL_ATTACK && seq_advanced && !echo;
        if (target.local && local_requested) || rising_strike || rising_dual {
            let aim = if target.local { engaged } else { None }
                .or_else(|| nearest(&bodies_seen, entity, state.shown));
            let aimed = aim.and_then(|key| bodies_seen.iter().find(|body| body.1 == key));
            state.attack_pending = Some(strike_state(
                instance.id.as_str(),
                bodies.shape(target.key),
                aimed.map(|body| body.3.as_str()),
                aim.and_then(|key| bodies.shape(key)),
                |name| binding.is_some_and(|binding| binding.node(name).is_some()),
            ));
            if target.action == ACTION_DUAL_ATTACK {
                let melee_at = target.aim_at.unwrap_or_else(|| {
                    state.shown + Quat::from_rotation_y(state.yaw) * Vec3::Z * (1.2 * state.scale)
                });
                spawn(
                    &mut commands,
                    &assets,
                    Kind::Impact,
                    melee_at,
                    Vec3::ZERO,
                    now,
                );
            }
        }

        let mut fire_now = false;
        if target.local && local_shot {
            fire_now = true;
            seen.local_optimistic_pending = true;
            seen.local_optimistic_at = now;
        } else if seq_advanced && matches!(target.action, ACTION_SHOOT | ACTION_DUAL_ATTACK) {
            if target.local && seen.local_optimistic_pending {
                seen.local_optimistic_pending = false;
            } else {
                fire_now = true;
            }
        }
        state.last_action_seq = target.action_seq;
        state.last_action = target.action;

        if fire_now {
            let muzzle_y = if target.ridden {
                1.48 * state.scale
            } else {
                1.36
            };
            let forward = Quat::from_rotation_y(state.yaw) * Vec3::Z;
            let fallback_origin = state.shown + Vec3::Y * muzzle_y + forward * 0.55;
            let dest = target.aim_at.unwrap_or(fallback_origin + forward * 10.0);
            pending_shots.0.push(PendingShot {
                shooter: entity,
                weapon_id: target.weapon_id,
                dest,
                fallback_origin,
                forward,
                now,
            });
        }

        let previous = seen.hits.insert(entity, state.hits);
        if previous.is_some_and(|hits| hits != state.hits) {
            let at = state.shown + Vec3::Y * 0.6 * state.scale;
            spawn(&mut commands, &assets, Kind::Impact, at, Vec3::ZERO, now);
        }
        let grew = seen
            .scales
            .insert(entity, target.scale)
            .is_some_and(|old| target.scale > old + 0.01);
        if grew {
            spawn(
                &mut commands,
                &assets,
                Kind::Growth,
                state.shown,
                Vec3::ZERO,
                now,
            );
        }
        if target.action == WINDUP && !seen.warned.contains(&entity) {
            if let Some((length, width)) = target.charge {
                for fill in [false, true] {
                    spawn_telegraph(&mut commands, &assets, entity, fill, now, (length, width));
                }
                seen.warned.push(entity);
            }
        }
    }

    update_telegraphs(&mut commands, &avatars, &mut telegraphs, &mut seen, now);
    update_projectiles(&mut commands, &assets, &mut bolts, &mut fading, now, dt);
}

fn nearest(
    bodies: &[(Entity, (u64, u64), Vec3, String)],
    own: Entity,
    at: Vec3,
) -> Option<(u64, u64)> {
    bodies
        .iter()
        .filter(|body| body.0 != own && body.2.distance(at) <= TARGET_SEARCH_M)
        .min_by(|a, b| a.2.distance(at).total_cmp(&b.2.distance(at)))
        .map(|body| body.1)
}
