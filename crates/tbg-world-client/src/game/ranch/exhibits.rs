//! Representative animals in the open pens (ADR-0051): the nearest few within the graphics
//! profile's cap are drawn, wander inside their slot's area, watch a visitor at the fence and
//! call now and then. Far ones are released; their wander resumes from where it stopped.

use std::collections::BTreeMap;

use bevy::prelude::*;
use tbg_world_core::{RegionId, content::ExhibitFamily};

use super::{
    Ranch, caps, explorer,
    roam::{Gait, Wander},
    site::Exhibit,
};
use crate::assets::{
    AnimationBinding, AssetCatalog, AssetId, play_animation, request_lod, spawn_asset,
};
use crate::game::{
    GameFrame,
    ambient_life::{AmbientCall, AmbientCalls},
    living::Living,
    settings::SettingsState,
    world_dressing::Dressing,
};

const SPAWN_M: f32 = 60.0;
/// Animals already drawn count as this much closer, so the cap's edge does not flicker.
const KEEP_BONUS_M: f32 = 10.0;
/// A visitor this close to a slot's viewing point is watched.
const WATCH_M: f32 = 7.0;
const CALL_REACH_M: f32 = 30.0;

/// Marks a ranch animal on display; never an authoritative entity.
#[derive(Component)]
pub(in crate::game) struct ExhibitAnimal {
    slot: usize,
    lod: usize,
    walking: bool,
}

#[derive(Default)]
pub(in crate::game) struct Herd {
    region: Option<RegionId>,
    drawn: BTreeMap<usize, Entity>,
    wander: BTreeMap<usize, Wander>,
    next_call: f32,
    turn: usize,
}

fn gait(family: ExhibitFamily) -> Gait {
    match family {
        ExhibitFamily::Raptor => Gait {
            speed: 1.2,
            turn: 1.8,
        },
        ExhibitFamily::Carnotaurus => Gait {
            speed: 1.0,
            turn: 1.2,
        },
        _ => Gait {
            speed: 0.55,
            turn: 0.8,
        },
    }
}

/// The family's voice and the events it takes turns calling.
fn voice(family: ExhibitFamily) -> (&'static str, &'static [&'static str]) {
    match family {
        ExhibitFamily::Raptor => ("raptor", &["call", "call", "alert"]),
        ExhibitFamily::Carnotaurus => ("carnotaurus", &["call"]),
        _ => ("ankylosaurus", &["call"]),
    }
}

/// The distance tier, never past the model's last published LOD (mounts ship only LOD0, and a
/// missing LOD would show the placeholder).
fn lod(distance: f32, last: usize) -> usize {
    let tier = match distance {
        d if d < 22.0 => 0,
        d if d < 45.0 => 1,
        _ => 2,
    };
    tier.min(last)
}

fn last_lod(catalog: &AssetCatalog, model: Option<&str>) -> usize {
    model
        .and_then(AssetId::parse)
        .and_then(|id| catalog.entry(&id))
        .map_or(0, |entry| entry.lods.len().saturating_sub(1))
}

/// The slots to draw: the nearest shown animals within reach, at most `cap`.
fn wanted(
    exhibits: &[Exhibit],
    drawn: &BTreeMap<usize, Entity>,
    at: Vec2,
    cap: usize,
) -> Vec<usize> {
    let mut near: Vec<(f32, usize)> = exhibits
        .iter()
        .enumerate()
        .filter(|(_, e)| e.model.is_some())
        .map(|(i, e)| {
            let bonus = if drawn.contains_key(&i) {
                KEEP_BONUS_M
            } else {
                0.0
            };
            (e.home.distance(at) - bonus, i)
        })
        .filter(|(d, _)| *d < SPAWN_M)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter().take(cap).map(|(_, i)| i).collect()
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn update(
    mut commands: Commands,
    time: Res<Time>,
    frame: Res<GameFrame>,
    ranch: Res<Ranch>,
    settings: Res<SettingsState>,
    ground: Res<Dressing>,
    catalog: Res<AssetCatalog>,
    calls: Option<ResMut<AmbientCalls>>,
    mut herd: Local<Herd>,
    mut bodies: Query<(
        &mut ExhibitAnimal,
        &mut Transform,
        Option<&mut Living>,
        Option<&AnimationBinding>,
    )>,
) {
    if herd.region != ranch.region {
        for (_, e) in std::mem::take(&mut herd.drawn) {
            commands.entity(e).despawn();
        }
        herd.wander.clear();
        herd.region = ranch.region;
    }
    let (Some(site), Some(player)) = (ranch.site.as_ref(), explorer(&frame)) else {
        return;
    };
    let keep = wanted(&site.exhibits, &herd.drawn, player, caps(settings.detail).0);
    herd.drawn.retain(|slot, e| {
        let stay = keep.contains(slot);
        if !stay {
            commands.entity(*e).despawn();
        }
        stay
    });
    for &slot in &keep {
        spawn(
            &mut commands,
            &mut herd,
            &site.exhibits[slot],
            slot,
            &ground,
        );
    }
    let (now, dt) = (time.elapsed_secs(), time.delta_secs().min(0.1));
    let spots: Vec<(usize, usize, Vec2)> = herd
        .wander
        .iter()
        .filter(|(slot, _)| herd.drawn.contains_key(slot))
        .map(|(&slot, w)| (slot, site.exhibits[slot].pen, w.target))
        .collect();
    let Herd { drawn, wander, .. } = &mut *herd;
    for (&slot, &entity) in drawn.iter() {
        let exhibit = &site.exhibits[slot];
        let Some(w) = wander.get_mut(&slot) else {
            continue;
        };
        let mates: Vec<Vec2> = spots
            .iter()
            .filter(|(other, pen, _)| *other != slot && *pen == exhibit.pen)
            .map(|(.., spot)| *spot)
            .chain(exhibit.post)
            .collect();
        let visitor = (player.distance(exhibit.inspect) < WATCH_M).then_some(player);
        w.step(
            exhibit.area,
            &mates,
            visitor,
            gait(exhibit.family),
            (now, dt),
        );
        let Ok((mut animal, mut tr, body, binding)) = bodies.get_mut(entity) else {
            continue;
        };
        let distance = w.at.distance(player);
        tr.translation = w.at.extend(ground.height_at(w.at).unwrap_or(0.0)).xzy();
        tr.rotation = Quat::from_rotation_y(w.yaw);
        if w.moving() != animal.walking {
            animal.walking = w.moving();
            play_animation(
                &mut commands,
                entity,
                if animal.walking { "walk" } else { "idle" },
            );
        }
        let wanted_lod = lod(distance, last_lod(&catalog, exhibit.model.as_deref()));
        if wanted_lod != animal.lod {
            animal.lod = wanted_lod;
            request_lod(&mut commands, entity, wanted_lod);
        }
        if let Some(mut body) = body {
            body.on_display(slot as u64 + 1, (w.yaw, w.moving()), distance, dt, binding);
        }
    }
    if let Some(calls) = calls {
        call(
            &mut herd,
            site.exhibits.as_slice(),
            player,
            now,
            calls,
            &mut bodies,
        );
    }
}

fn spawn(
    commands: &mut Commands,
    herd: &mut Herd,
    exhibit: &Exhibit,
    slot: usize,
    ground: &Dressing,
) {
    if herd.drawn.contains_key(&slot) {
        return;
    }
    let Some(id) = exhibit.model.as_deref().and_then(AssetId::parse) else {
        return;
    };
    let w = herd
        .wander
        .entry(slot)
        .or_insert_with(|| Wander::new(exhibit.home, exhibit.yaw, slot as u64 + 0x5241_4e43));
    let at = w.at.extend(ground.height_at(w.at).unwrap_or(0.0)).xzy();
    let entity = spawn_asset(
        commands,
        id,
        Transform::from_translation(at).with_rotation(Quat::from_rotation_y(w.yaw)),
    );
    commands.entity(entity).insert((
        Name::new(format!("Ranch exhibit {}", exhibit.key)),
        ExhibitAnimal {
            slot,
            lod: 0,
            walking: false,
        },
    ));
    play_animation(commands, entity, "idle");
    herd.drawn.insert(slot, entity);
}

/// Now and then the nearest animals take turns calling; the jaw opens with the sound.
fn call(
    herd: &mut Herd,
    exhibits: &[Exhibit],
    player: Vec2,
    now: f32,
    mut calls: ResMut<AmbientCalls>,
    bodies: &mut Query<(
        &mut ExhibitAnimal,
        &mut Transform,
        Option<&mut Living>,
        Option<&AnimationBinding>,
    )>,
) {
    if now < herd.next_call {
        return;
    }
    let near: Vec<(usize, Entity, Vec2)> = herd
        .drawn
        .iter()
        .filter_map(|(&slot, &e)| Some((slot, e, herd.wander.get(&slot)?.at)))
        .filter(|(.., at)| at.distance(player) < CALL_REACH_M)
        .collect();
    if near.is_empty() {
        return;
    }
    herd.turn = herd.turn.wrapping_add(1);
    let (slot, entity, at) = near[herd.turn % near.len()];
    let (key, events) = voice(exhibits[slot].family);
    calls.push(AmbientCall::new(
        key,
        events[herd.turn % events.len()],
        at,
        0.75,
    ));
    if let Ok((animal, _, Some(mut body), _)) = bodies.get_mut(entity)
        && animal.slot == slot
    {
        body.voice();
    }
    // An uneven pause from a cheap decorative hash of the turn.
    let jitter = ((herd.turn as f32 * 12.9898).sin() * 43_758.547)
        .fract()
        .abs();
    herd.next_call = now + 7.0 + 9.0 * jitter;
}
