//! Population census of the ambient wildlife (ENV13): release what the player left behind
//! and spawn new groups out of view, within each group's cap.

use bevy::prelude::*;

use super::{
    AmbientCalls, Dice, Population, Step, View,
    flock::Flock,
    ground::{Critter, Darter},
    species::{self, Group, SPECIES, Species},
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
        // One new group per census and kind, rotating through the species.
        let room = caps[group.index()] - counts[group.index()];
        let start = population.rotation;
        population.rotation = population.rotation.wrapping_add(1);
        for offset in 0..SPECIES.len() {
            let index = (start + offset) % SPECIES.len();
            let kind = &SPECIES[index];
            let known = AssetId::parse(kind.id).is_some_and(|id| registry.get(&id).is_some());
            if kind.group != group || !known {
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
        let keep = !far(flock.anchor()) || flock.members.iter().any(|m| view.sees(m.at));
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

/// Habitat sites of one species in the current region: micro-habitats of its themes and,
/// for water lovers, every pond.
fn sites(kind: &Species, dressing: &Dressing) -> Vec<(Vec2, f32)> {
    let mut sites: Vec<(Vec2, f32)> = dressing
        .micro()
        .iter()
        .filter(|micro| kind.themes.contains(&micro.theme))
        .map(|micro| (micro.center, micro.radius))
        .collect();
    if kind.water {
        sites.extend(
            dressing
                .ponds()
                .iter()
                .map(|pond| (pond.center(), pond.half_size().max_element() + 2.0)),
        );
    }
    sites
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
    let mut candidates: Vec<(Vec2, f32)> = sites(kind, dressing)
        .into_iter()
        .filter(|(center, radius)| {
            let distance = center.distance(player.xz());
            distance - radius < SPAWN_FAR_M && distance + radius > SPAWN_NEAR_M
        })
        .collect();
    if kind.roams {
        let heading = Vec2::from_angle(dice.unit() * std::f32::consts::TAU);
        candidates.push((player.xz() + heading * dice.range(26.0, 40.0), 14.0));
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
    let loop_radius = (radius * 0.8).clamp(8.0, 20.0);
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
        if !view.sees(entry.extend(ground + kind.altitude.1).xzy()) {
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

/// A point inside a site, on dry ground (or along a shore for water lovers), out of view.
#[allow(clippy::too_many_arguments)]
fn ground_spot(
    dice: &mut Dice,
    dressing: &Dressing,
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
        (ground_ok && hidden && (SPAWN_NEAR_M..SPAWN_FAR_M).contains(&distance)).then_some(at)
    })
}
