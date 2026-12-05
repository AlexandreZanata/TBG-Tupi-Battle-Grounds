//! Decorative ranch workers on their authored rounds (ADR-0051): they walk the corridors, carry
//! feed, tend the pens and work at the benches on a clock shared through the server tick, so
//! every client draws them in the same place. No path finding, no decisions, no authority.

use std::collections::BTreeMap;

use bevy::prelude::*;
use tbg_world_core::{
    RegionId, TICK_DURATION_MS,
    content::{WorkerRole, WorkerTask},
};

use super::{Ranch, caps, explorer, rounds, site::Hand};
use crate::assets::{
    AnimationBinding, AssetId, attach_equipment, play_animation, request_lod, spawn_asset,
};
use crate::game::{
    GameFrame,
    living::Living,
    scene::farmers::{Chores, Role},
    settings::SettingsState,
    world_dressing::Dressing,
};

const SPAWN_M: f32 = 55.0;
const KEEP_BONUS_M: f32 = 8.0;
/// Each worker starts its round this many seconds after the previous one.
const STAGGER_S: f64 = 13.7;

#[derive(Component)]
pub(in crate::game) struct RanchHand {
    lod: usize,
    walking: bool,
}

#[derive(Default)]
pub(in crate::game) struct Crew {
    region: Option<RegionId>,
    drawn: BTreeMap<usize, Entity>,
    /// Local seconds to the shared round clock, re-synced when the server tick drifts.
    offset: Option<f64>,
}

/// What a worker carries for its craft.
fn gear(role: WorkerRole) -> (&'static str, &'static str) {
    match role {
        WorkerRole::Keeper | WorkerRole::Breeder => ("back", "bag_explorer_pack"),
        WorkerRole::Tamer => ("back", "arco_longo_ipe"),
        WorkerRole::Caretaker | WorkerRole::Veterinarian => ("hip", "bag_hunter_satchel"),
    }
}

/// The station gesture a chore borrows from the farm workers.
fn chore(task: Option<WorkerTask>) -> Option<Role> {
    match task? {
        WorkerTask::Feed | WorkerTask::CarryFeed => Some(Role::Storekeeper),
        WorkerTask::Clean => Some(Role::Grower),
        WorkerTask::Bench | WorkerTask::Organize => Some(Role::Carter),
        WorkerTask::Observe | WorkerTask::Walk => None,
    }
}

/// The round clock in seconds: the server tick when known, smoothed by the local clock.
fn clock(crew: &mut Crew, frame: &GameFrame, now: f64) -> f64 {
    if let Some(tick) = frame.server_tick {
        let shared = tick as f64 * f64::from(TICK_DURATION_MS) / 1000.0;
        let drift = crew
            .offset
            .map_or(f64::INFINITY, |o| (now + o - shared).abs());
        if drift > 1.0 {
            crew.offset = Some(shared - now);
        }
    }
    now + crew.offset.unwrap_or(0.0)
}

fn wanted(
    hands: &[Hand],
    drawn: &BTreeMap<usize, Entity>,
    at: Vec2,
    time: f64,
    cap: usize,
) -> Vec<usize> {
    let mut near: Vec<(f32, usize)> = hands
        .iter()
        .enumerate()
        .filter_map(|(i, h)| {
            let m = moment(h, i, time)?;
            let bonus = if drawn.contains_key(&i) {
                KEEP_BONUS_M
            } else {
                0.0
            };
            Some((m.at.distance(at) - bonus, i))
        })
        .filter(|(d, _)| *d < SPAWN_M)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter().take(cap).map(|(_, i)| i).collect()
}

fn moment(hand: &Hand, index: usize, time: f64) -> Option<rounds::Moment> {
    let period = f64::from(rounds::period(&hand.route));
    if period <= 0.0 {
        return None;
    }
    let t = (time + index as f64 * STAGGER_S).rem_euclid(period);
    rounds::moment(&hand.route, t as f32)
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn update(
    mut commands: Commands,
    time: Res<Time>,
    frame: Res<GameFrame>,
    ranch: Res<Ranch>,
    settings: Res<SettingsState>,
    ground: Res<Dressing>,
    mut crew: Local<Crew>,
    mut bodies: Query<(
        &mut RanchHand,
        &mut Transform,
        &mut Chores,
        Option<&mut Living>,
        Option<&AnimationBinding>,
    )>,
) {
    if crew.region != ranch.region {
        for (_, e) in std::mem::take(&mut crew.drawn) {
            commands.entity(e).despawn();
        }
        crew.region = ranch.region;
    }
    let (Some(site), Some(player)) = (ranch.site.as_ref(), explorer(&frame)) else {
        return;
    };
    let now = clock(&mut crew, &frame, time.elapsed_secs_f64());
    let keep = wanted(
        &site.hands,
        &crew.drawn,
        player,
        now,
        caps(settings.detail).1,
    );
    crew.drawn.retain(|i, e| {
        let stay = keep.contains(i);
        if !stay {
            commands.entity(*e).despawn();
        }
        stay
    });
    let dt = time.delta_secs().min(0.1);
    for &index in &keep {
        let hand = &site.hands[index];
        let Some(m) = moment(hand, index, now) else {
            continue;
        };
        let entity = match crew.drawn.get(&index) {
            Some(&entity) => entity,
            None => {
                // The catalog validated the model key; an asset missing from this build is
                // simply not drawn.
                let Some(entity) = spawn(&mut commands, hand, m.at) else {
                    continue;
                };
                crew.drawn.insert(index, entity);
                entity
            }
        };
        let Ok((mut worker, mut tr, mut chores, body, binding)) = bodies.get_mut(entity) else {
            continue;
        };
        tr.translation = m.at.extend(ground.height_at(m.at).unwrap_or(0.0)).xzy();
        let turn = 1.0 - (-dt * 6.0).exp();
        tr.rotation = tr.rotation.slerp(Quat::from_rotation_y(m.yaw), turn);
        let wanted_chore = chore(m.busy);
        if chores.0 != wanted_chore {
            chores.0 = wanted_chore;
        }
        if m.walking != worker.walking {
            worker.walking = m.walking;
            play_animation(
                &mut commands,
                entity,
                if m.walking { "walk" } else { "idle" },
            );
        }
        let distance = m.at.distance(player);
        let lod = usize::from(distance > 24.0);
        if lod != worker.lod {
            worker.lod = lod;
            request_lod(&mut commands, entity, lod);
        }
        if let Some(mut body) = body {
            body.on_display(
                0x4841_4e44 + index as u64,
                (m.yaw, m.walking),
                distance,
                dt,
                binding,
            );
        }
    }
}

fn spawn(commands: &mut Commands, hand: &Hand, at: Vec2) -> Option<Entity> {
    let id = AssetId::parse(&hand.model)?;
    let entity = spawn_asset(
        commands,
        id,
        Transform::from_translation(at.extend(0.0).xzy()),
    );
    commands.entity(entity).insert((
        Name::new(hand.name.clone()),
        RanchHand {
            lod: 0,
            walking: false,
        },
        Chores::default(),
    ));
    play_animation(commands, entity, "idle");
    let (socket, item) = gear(hand.role);
    if let Some(item) = AssetId::parse(item) {
        attach_equipment(commands, entity, socket, item);
    }
    Some(entity)
}
