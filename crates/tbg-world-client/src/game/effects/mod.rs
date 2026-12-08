//! Action feedback, muzzle-socket projectiles, flintlock flash/smoke VFX, and shot deduplication
//! (`ADR-0024`, `ADR-0028`, `ADR-0030`, `MOTION07`). Presentation only.

mod assets;
mod contacts;
mod destination;
mod geometry;
mod particles;
mod plume;
mod pool;
mod projectiles;
mod telegraphs;
pub(in crate::game) use telegraphs::Warning;

pub(super) use assets::{EffectAssets, setup};
pub(super) use contacts::{ImpactTiming, prepare_shots};
pub(super) use plume::{Vapor, VaporSurface};
pub(super) use projectiles::spawn_from_muzzle_sockets;

use std::{collections::BTreeMap, time::Duration};

/// Bows loose a visible arrow: the Ipê warbow (4) and the Explorer's Bow (6, ADR-0035).
pub(super) fn fires_arrow(weapon: u8) -> bool {
    matches!(weapon, 4 | 6)
}

/// Bolts and arrows fly without a muzzle flash or a fiery tracer.
pub(super) fn fires_shaft(weapon: u8) -> bool {
    weapon == 0 || fires_arrow(weapon)
}

use bevy::prelude::*;

use assets::{Bolt, Fading, Telegraph, spawn_growth};
use projectiles::update_projectiles;
use telegraphs::{spawn_telegraph, update_telegraphs};

use crate::assets::{AnimationBinding, AssetInstance};
use crate::game::{
    attack_style::strike_state,
    avatar::{AvatarState, AvatarTarget},
    bodies::Bodies,
    cues::{Cue, CueKind, PresentationCues},
    orders::{Order, Orders},
    scene::Pooled,
    sync::ACTION_DUAL_ATTACK,
};

pub(super) struct ShotVisualsPlugin;

impl Plugin for ShotVisualsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<plume::Vapor>::default())
            .add_systems(Startup, destination::setup)
            .add_systems(
                PostUpdate,
                destination::update.before(TransformSystems::Propagate),
            )
            .add_systems(Update, (particles::update, plume::update))
            .add_systems(
                PostUpdate,
                particles::follow_flashes
                    .after(spawn_from_muzzle_sockets)
                    .run_if(any_with_component::<particles::BurstLight>),
            );
    }
}

/// A short, spatially attenuated impulse from a planted stomp.
#[derive(Resource)]
pub(in crate::game) struct GroundImpact {
    at: Vec3,
    time: f32,
}
impl GroundImpact {
    pub(in crate::game) fn elevation(&self, listener: Vec3, time: f32) -> f32 {
        let phase = ((time - self.time) / 0.30).clamp(0.0, 1.0);
        let near = (1.0 - self.at.distance(listener) / 16.0).clamp(0.0, 1.0);
        (phase * std::f32::consts::TAU * 1.5).sin() * (1.0 - phase).powi(2) * near * 0.065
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
    pub key: ((u64, u64), u16),
    pub shooter: Entity,
    pub weapon_id: u8,
    pub origin: Vec3,
    pub forward: Vec3,
    pub contact: Option<((u64, u64), Vec3)>,
    pub now: f32,
    pub pose_ready_at: Option<f32>,
}

#[derive(Resource, Default)]
pub(in crate::game) struct PendingShots(pub(super) Vec<PendingShot>);

#[derive(Default)]
pub(in crate::game) struct Seen {
    pub hits: BTreeMap<Entity, u32>,
    pub scales: BTreeMap<Entity, f32>,
    pub local_strike_at: f32,
    pub warned: Vec<Entity>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn update(
    mut commands: Commands,
    (time, ground): (Res<Time>, Res<super::world_dressing::Dressing>),
    assets: Res<EffectAssets>,
    pool: Res<pool::EffectPool>,
    orders: Res<Orders>,
    bodies: Res<Bodies>,
    mut strikes: ResMut<Strikes>,
    mut cues: ResMut<PresentationCues>,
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
    mut bolts: Query<(Entity, &mut Bolt, &mut Transform), (Without<Fading>, Without<Telegraph>)>,
    mut seen: Local<Seen>,
    mut bodies_seen: Local<Vec<Body>>,
    mut alive: Local<Vec<Entity>>,
    instances: Query<&AssetInstance>,
) {
    let now = time.elapsed_secs();
    bodies_seen.clear();
    bodies_seen.extend(avatars.iter().map(|(entity, target, state, ..)| {
        (
            entity,
            target.key,
            state.shown,
            state.scale * target.aim_height,
        )
    }));
    // A sorted copy keeps pruning O(N log N); scanning the bodies per entry was O(N²) in crowds.
    alive.clear();
    alive.extend(bodies_seen.iter().map(|body| body.0));
    alive.sort_unstable();
    seen.hits
        .retain(|entity, _| alive.binary_search(entity).is_ok());
    seen.scales
        .retain(|entity, _| alive.binary_search(entity).is_ok());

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
        let planted = match target.action {
            tbg_world_protocol::ACTION_STOMP => Some("heavy_stomp"),
            tbg_world_protocol::ACTION_BITE => Some("heavy_bite"),
            tbg_world_protocol::ACTION_TAIL_SWEEP => Some("tail_sweep"),
            _ => None,
        };
        if planted.is_some() && target.action != state.last_action {
            state.attack_pending = planted;
        }
        let rising_strike = target.action == STRIKE && state.last_action != STRIKE && !echo;
        let rising_dual = target.action == ACTION_DUAL_ATTACK && seq_advanced && !echo;
        if (target.local && local_requested) || rising_strike || rising_dual {
            let aim = if target.local { engaged } else { None }
                .or_else(|| nearest(&bodies_seen, entity, state.shown));
            let aimed = aim.and_then(|key| bodies_seen.iter().find(|body| body.1 == key));
            // Planted contact attackers (ADR-0042 Stegouros and Aucasaurus too) keep their server clip.
            let colossal_contact = matches!(
                instance.id.as_str(),
                "ancestral_brontosaurus"
                    | "tyrannosaurus_rex"
                    | "stegouros"
                    | "aucasaurus"
                    | "aucasaurus_alpha"
            );
            if !colossal_contact {
                state.attack_pending = Some(strike_state(
                    instance.id.as_str(),
                    bodies.shape(target.key),
                    aimed
                        .and_then(|body| instances.get(body.0).ok())
                        .map(|instance| instance.id.as_str()),
                    aim.and_then(|key| bodies.shape(key)),
                    |name| binding.is_some_and(|binding| binding.node(name).is_some()),
                ));
            } else if state.last_action == tbg_world_protocol::ACTION_STOMP {
                let center = state.shown + Vec3::Y * 0.045;
                for foot in [-1.0, 1.0] {
                    let at = center
                        + Quat::from_rotation_y(target.server_yaw)
                            * Vec3::new(foot * 1.6, 0.0, 1.9);
                    particles::spray(&mut commands, &pool, &assets, at, Vec3::Y, false, 7, now);
                }
                commands.insert_resource(GroundImpact {
                    at: center,
                    time: now,
                });
            }
            cues.push(Cue {
                source: target.key,
                at: state.shown,
                kind: CueKind::Strike,
                due: now,
            });
        }

        state.last_action_seq = target.action_seq;
        state.last_action = target.action;

        let previous = seen.hits.insert(entity, state.hits);
        if previous.is_some_and(|hits| hits != state.hits) {
            let at = state.shown + Vec3::Y * 0.6 * state.scale;
            particles::spray(&mut commands, &pool, &assets, at, Vec3::Y, false, 3, now);
            cues.push(Cue {
                source: target.key,
                at,
                kind: CueKind::Hit,
                due: now,
            });
        }
        let grew = seen
            .scales
            .insert(entity, target.scale)
            .is_some_and(|old| target.scale > old + 0.01);
        if grew {
            spawn_growth(&mut commands, &assets, state.shown, now);
            cues.push(Cue {
                source: target.key,
                at: state.shown,
                kind: CueKind::Growth,
                due: now,
            });
        }
        if let Some(warning) = target.warning
            && !seen.warned.contains(&entity)
        {
            let heel = state.shown + Vec3::Y * 0.05;
            particles::spray(&mut commands, &pool, &assets, heel, Vec3::Y, false, 5, now);
            for fill in [false, true] {
                spawn_telegraph(&mut commands, &assets, entity, fill, now, warning);
            }
            seen.warned.push(entity);
        }
    }

    update_telegraphs(
        &mut commands,
        &avatars,
        &mut telegraphs,
        &mut seen,
        &ground,
        now,
    );
    update_projectiles(
        &mut commands,
        &pool,
        &assets,
        &mut bolts,
        &mut fading,
        &bodies_seen,
        &mut cues,
        now,
    );
}

type Body = (Entity, (u64, u64), Vec3, f32);

fn nearest(bodies: &[Body], own: Entity, at: Vec3) -> Option<(u64, u64)> {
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
