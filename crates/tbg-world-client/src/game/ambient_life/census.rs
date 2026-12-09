//! Population census of the ambient wildlife (ENV13): release what the player left behind
//! and spawn new groups out of view, within each group's cap, at the sites `habitat.rs` offers.

use bevy::prelude::*;

use super::{
    AmbientCalls, Dice, Population, Step, View,
    flock::Flock,
    ground::{Critter, Darter},
    habitat::Habitat,
    species::{self, Group, SPECIES},
    step::VIEW_FAR_SOARING_M,
};
use crate::{
    assets::{AssetCatalog, AssetId},
    game::{settings::SettingsState, world_dressing::Dressing},
};

/// Groups spawn between these distances from the player, always out of view.
const SPAWN_NEAR_M: f32 = 14.0;
const SPAWN_FAR_M: f32 = 58.0;
/// Groups farther than this are released back to the pool.
const RELEASE_M: f32 = 78.0;

#[allow(clippy::too_many_arguments)]
pub(super) fn census(
    population: &mut Population,
    commands: &mut Commands,
    settings: &SettingsState,
    dressing: &Dressing,
    assets: &AssetCatalog,
    view: &View,
    player: Vec3,
    now: f32,
) {
    release_far(population, commands, view, player);
    let caps = species::caps(settings.detail);
    let counts = population.counts();
    let Some(registry) = assets.registry() else {
        return;
    };
    for group in Group::ALL {
        if counts[group.index()] >= caps[group.index()] {
            continue;
        }
        // One new group per census and kind; the group's species take turns leading.
        let room = caps[group.index()] - counts[group.index()];
        let turn = population.rotation[group.index()];
        population.rotation[group.index()] = turn.wrapping_add(1);
        for index in species::rotation(group, population.habitat.biome(), turn) {
            let kind = &SPECIES[index];
            if !AssetId::parse(kind.id).is_some_and(|id| registry.get(&id).is_some()) {
                continue;
            }
            if spawn(
                population, commands, dressing, view, player, now, index, room,
            ) {
                break;
            }
        }
    }
}

/// Release groups the player has left far behind, and ground animals that ran off unseen.
fn release_far(population: &mut Population, commands: &mut Commands, view: &View, player: Vec3) {
    let far = |at: Vec3| at.xz().distance(player.xz()) > RELEASE_M;
    let mut released = Vec::new();
    population.flocks.retain(|flock| {
        let seen = |at: Vec3| sees(view, flock.species, at);
        let keep = !far(flock.anchor()) || flock.members.iter().any(|m| seen(m.at));
        if !keep {
            released.extend(flock.members.iter().map(|m| (flock.species, m.entity)));
        }
        keep
    });
    population.critters.retain(|critter| {
        let at = critter.at.extend(player.y).xzy();
        let keep = !(far(at) || critter.gone && !view.sees(at));
        if !keep {
            released.push((critter.species, critter.entity));
        }
        keep
    });
    population.darters.retain(|darter| {
        let keep = !far(darter.at);
        if !keep {
            released.push((darter.species, darter.entity));
        }
        keep
    });
    for (species, entity) in released {
        population.release(commands, species, entity);
    }
}

/// Whether the player could see an animal of `species` at `at`; soaring giants from farther.
fn sees(view: &View, species: usize, at: Vec3) -> bool {
    if SPECIES[species].soars {
        view.sees_within(at, VIEW_FAR_SOARING_M)
    } else {
        view.sees(at)
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn(
    population: &mut Population,
    commands: &mut Commands,
    dressing: &Dressing,
    view: &View,
    player: Vec3,
    now: f32,
    index: usize,
    room: usize,
) -> bool {
    let kind = &SPECIES[index];
    let dice = &mut population.dice;
    let mut candidates: Vec<(Vec2, f32)> = population
        .habitat
        .sites(kind, dressing)
        .into_iter()
        .filter(|(center, radius)| {
            let distance = center.distance(player.xz());
            distance - radius < SPAWN_FAR_M && distance + radius > SPAWN_NEAR_M
        })
        .collect();
    if let Some(site) = population.habitat.roaming(kind, player.xz(), dice) {
        candidates.push(site);
    }
    if candidates.is_empty() {
        return false;
    }
    let (center, radius) =
        candidates[(dice.unit() * candidates.len() as f32) as usize % candidates.len()];
    let size = (kind.size.0 + (dice.unit() * f32::from(kind.size.1 - kind.size.0 + 1)) as u8)
        .min(kind.size.1) as usize;
    let size = size.min(room).max(1);
    let before = population.counts()[kind.group.index()];
    let spawned = match kind.group {
        Group::Bird => spawn_flock(
            population, commands, dressing, view, now, index, center, radius, size,
        ),
        Group::Ground => spawn_critters(
            population, commands, dressing, view, player, now, index, center, radius, size,
        ),
        Group::Insect => spawn_darters(
            population, commands, dressing, view, player, now, index, center, radius, size,
        ),
    };
    if spawned {
        // Lets captures and reviewers see the population manager at work.
        let added = population.counts()[kind.group.index()] - before;
        debug!(species = kind.id, %center, added, "ambient spawn");
    }
    spawned
}

#[allow(clippy::too_many_arguments)]
fn spawn_flock(
    population: &mut Population,
    commands: &mut Commands,
    dressing: &Dressing,
    view: &View,
    now: f32,
    index: usize,
    center: Vec2,
    radius: f32,
    size: usize,
) -> bool {
    let kind = &SPECIES[index];
    let Some(ground) = dressing.height_at(center) else {
        return false;
    };
    let loop_radius = (radius * 0.8).clamp(kind.circle_m.0, kind.circle_m.1);
    // Enter the loop where the player cannot see the flock appear.
    let start = population.dice.unit() * std::f32::consts::TAU;
    let mut flock = None;
    for attempt in 0..8 {
        let phase = start + attempt as f32 * std::f32::consts::FRAC_PI_4;
        let candidate = Flock::new(
            index,
            kind,
            center,
            loop_radius,
            ground,
            phase,
            &mut population.dice,
            now,
        );
        let entry = center + Vec2::from_angle(phase) * loop_radius;
        if !sees(view, index, entry.extend(ground + kind.altitude.1).xzy()) {
            flock = Some(candidate);
            break;
        }
    }
    let Some(mut flock) = flock else {
        return false;
    };
    for _ in 0..size {
        let entry = flock.entry();
        let Some(entity) = population.body(commands, index, entry) else {
            break;
        };
        flock.join(entity, &mut population.dice);
    }
    let ok = !flock.members.is_empty();
    if ok {
        population.flocks.push(flock);
    }
    ok
}

#[allow(clippy::too_many_arguments)]
fn spawn_critters(
    population: &mut Population,
    commands: &mut Commands,
    dressing: &Dressing,
    view: &View,
    player: Vec3,
    now: f32,
    index: usize,
    center: Vec2,
    radius: f32,
    size: usize,
) -> bool {
    let kind = &SPECIES[index];
    let mut spawned = false;
    for _ in 0..size {
        let Some(at) = ground_spot(
            &mut population.dice,
            dressing,
            kind.ground.map(|_| &population.habitat),
            view,
            player,
            center,
            radius,
            kind.water,
        ) else {
            continue;
        };
        let height = dressing.height_at(at).unwrap_or(0.0);
        let Some(entity) = population.body(commands, index, at.extend(height).xzy()) else {
            break;
        };
        let mut placed = Vec::new();
        let mut clips = Vec::new();
        let mut calls = AmbientCalls::default();
        let mut step = Step {
            now,
            dt: 0.0,
            player,
            dice: &mut population.dice,
            dressing,
            calls: &mut calls,
            placed: &mut placed,
            clips: &mut clips,
        };
        let critter = Critter::new(index, entity, at, &mut step);
        population.critters.push(critter);
        spawned = true;
    }
    spawned
}

#[allow(clippy::too_many_arguments)]
fn spawn_darters(
    population: &mut Population,
    commands: &mut Commands,
    dressing: &Dressing,
    view: &View,
    player: Vec3,
    now: f32,
    index: usize,
    center: Vec2,
    radius: f32,
    size: usize,
) -> bool {
    let kind = &SPECIES[index];
    let mut spawned = false;
    for _ in 0..size {
        let Some(at) = ground_spot(
            &mut population.dice,
            dressing,
            kind.ground.map(|_| &population.habitat),
            view,
            player,
            center,
            radius,
            kind.water,
        ) else {
            continue;
        };
        let home = at
            .extend(dressing.height_at(at).unwrap_or(0.0) + kind.altitude.0 + 0.4)
            .xzy();
        let Some(entity) = population.body(commands, index, home) else {
            break;
        };
        let mut placed = Vec::new();
        let mut clips = Vec::new();
        let mut calls = AmbientCalls::default();
        let mut step = Step {
            now,
            dt: 0.0,
            player,
            dice: &mut population.dice,
            dressing,
            calls: &mut calls,
            placed: &mut placed,
            clips: &mut clips,
        };
        population
            .darters
            .push(Darter::new(index, entity, home, &mut step));
        spawned = true;
    }
    spawned
}

/// A point inside a site, on dry ground (or along a shore for water lovers), out of view;
/// far-biome animals also keep to open ground (`habitat`).
#[allow(clippy::too_many_arguments)]
fn ground_spot(
    dice: &mut Dice,
    dressing: &Dressing,
    habitat: Option<&Habitat>,
    view: &View,
    player: Vec3,
    center: Vec2,
    radius: f32,
    shore: bool,
) -> Option<Vec2> {
    (0..8).find_map(|_| {
        let at = center
            + Vec2::from_angle(dice.unit() * std::f32::consts::TAU) * dice.unit().sqrt() * radius;
        let distance = at.distance(player.xz());
        let height = dressing.height_at(at)?;
        let pond = dressing.pond_distance(at);
        let ground_ok = if shore {
            (0.2..2.5).contains(&pond)
        } else {
            pond > 0.8
        };
        let hidden = !view.sees(at.extend(height).xzy());
        let open = habitat.is_none_or(|habitat| habitat.open(at));
        (ground_ok && open && hidden && (SPAWN_NEAR_M..SPAWN_FAR_M).contains(&distance))
            .then_some(at)
    })
}
