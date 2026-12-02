//! Action feedback, muzzle-socket projectiles, flintlock flash/smoke VFX, and shot deduplication
//! (`ADR-0024`, `ADR-0028`, `ADR-0030`, `MOTION07`). Presentation only.

mod assets;
mod geometry;
mod particles;
mod plume;
mod pool;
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

pub(super) struct ShotVisualsPlugin;

impl Plugin for ShotVisualsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<plume::Vapor>::default())
            .add_systems(Update, (particles::update, plume::update))
            .add_systems(
                PostUpdate,
                particles::follow_flashes
                    .after(spawn_from_muzzle_sockets)
                    .run_if(any_with_component::<particles::BurstLight>),
            );
    }
}

const TARGET_SEARCH_M: f32 = 5.0;
const OWN_STRIKE_ECHO_S: f32 = 0.6;
const STRIKE: u8 = 1;
pub(super) const WINDUP: u8 = 2;

/// Locally requested close strikes used to anticipate the melee pose.
#[derive(Resource, Default)]
pub(super) struct Strikes {
    pub local_started: Option<Duration>,
}

/// Pending shot queued during `Update` and materialized in `PostUpdate`.
#[derive(Clone, Copy)]
pub(super) struct PendingShot {
    pub shooter: Entity,
    pub weapon_id: u8,
    pub dest: Vec3,
    pub attached_hit: Option<(Entity, Vec3)>,
    pub contact: bool,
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
    pub warned: Vec<Entity>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn update(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EffectAssets>,
    pool: Res<pool::EffectPool>,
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
    mut bodies_seen: Local<Vec<(Entity, (u64, u64), Vec3)>>,
    instances: Query<&AssetInstance>,
) {
    let now = time.elapsed_secs();
    if orders.marker != seen.marker
        && let Some((point, _)) = orders.marker
    {
        let at = Vec3::new(point.x_cm as f32, 0.0, point.z_cm as f32) * 0.01;
        spawn(&mut commands, &assets, Kind::Order, at, now);
    }
    seen.marker = orders.marker;
    bodies_seen.clear();
    bodies_seen.extend(
        avatars
            .iter()
            .map(|(entity, target, state, ..)| (entity, target.key, state.shown)),
    );
    seen.hits
        .retain(|entity, _| bodies_seen.iter().any(|body| body.0 == *entity));
    seen.scales
        .retain(|entity, _| bodies_seen.iter().any(|body| body.0 == *entity));

    let local_requested = strikes.local_started.take().is_some();
    if local_requested {
        seen.local_strike_at = now;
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
                aimed
                    .and_then(|body| instances.get(body.0).ok())
                    .map(|instance| instance.id.as_str()),
                aim.and_then(|key| bodies.shape(key)),
                |name| binding.is_some_and(|binding| binding.node(name).is_some()),
            ));
        }

        // A rejected intention must never produce powder, recoil, or a projectile during reload.
        let fire_now = seq_advanced && matches!(target.action, ACTION_SHOOT | ACTION_DUAL_ATTACK);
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
            let hit = target
                .rider
                .aim
                .and_then(|key| bodies_seen.iter().find(|body| body.1 == key));
            let aimed_point = target
                .aim_at
                .or_else(|| hit.map(|body| body.2 + Vec3::Y * 0.55));
            let dest = aimed_point.unwrap_or(fallback_origin + forward * 10.0);
            pending_shots.0.push(PendingShot {
                shooter: entity,
                weapon_id: target.weapon_id,
                dest,
                attached_hit: hit.map(|body| (body.0, dest - body.2)),
                contact: aimed_point.is_some(),
                now,
            });
        }

        let previous = seen.hits.insert(entity, state.hits);
        if previous.is_some_and(|hits| hits != state.hits) {
            let at = state.shown + Vec3::Y * 0.6 * state.scale;
            particles::spray(&mut commands, &pool, &assets, at, Vec3::Y, false, 3, now);
        }
        let grew = seen
            .scales
            .insert(entity, target.scale)
            .is_some_and(|old| target.scale > old + 0.01);
        if grew {
            spawn(&mut commands, &assets, Kind::Growth, state.shown, now);
        }
        if target.action == WINDUP && !seen.warned.contains(&entity) {
            if let Some((length, width)) = target.charge {
                let heel = state.shown + Vec3::Y * 0.05;
                particles::spray(&mut commands, &pool, &assets, heel, Vec3::Y, false, 5, now);
                for fill in [false, true] {
                    spawn_telegraph(&mut commands, &assets, entity, fill, now, (length, width));
                }
                seen.warned.push(entity);
            }
        }
    }

    update_telegraphs(&mut commands, &avatars, &mut telegraphs, &mut seen, now);
    update_projectiles(
        &mut commands,
        &pool,
        &assets,
        &mut bolts,
        &mut fading,
        &bodies_seen,
        now,
    );
}

fn nearest(bodies: &[(Entity, (u64, u64), Vec3)], own: Entity, at: Vec3) -> Option<(u64, u64)> {
    bodies
        .iter()
        .filter(|body| {
            body.0 != own && body.2.distance_squared(at) <= TARGET_SEARCH_M * TARGET_SEARCH_M
        })
        .min_by(|a, b| {
            a.2.distance_squared(at)
                .total_cmp(&b.2.distance_squared(at))
        })
        .map(|body| body.1)
}
