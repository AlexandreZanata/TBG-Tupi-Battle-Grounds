//! Ambient Wildlife Core (ENV13): small birds, ground animals and dragonflies that make the
//! world feel inhabited, entirely on the client.
//!
//! None of these animals exists on the server: no HP, loot, experience, coins, persistence or
//! snapshots, and the server pays nothing for them. A population manager keeps each group
//! (birds, ground animals, insects) under the graphics profile's cap, spawns only out of the
//! player's view near micro-habitats and ponds of the current region, releases what falls far
//! behind into a hidden pool, and clears everything on a region change. Decorative randomness
//! comes from a local generator, never from the authoritative simulation's streams. Calls are
//! queued with the animal's real position for the spatial audio mixer (ENV15).

mod flock;
mod ground;
mod species;

use std::collections::HashMap;

use bevy::prelude::*;
use tbg_world_core::RegionId;

use crate::{
    assets::{AnimationRequest, AssetCatalog, AssetId, spawn_asset},
    game::{
        GameFrame,
        avatar::{AvatarState, AvatarTarget},
        scene::{Pooled, WorldCamera},
        settings::SettingsState,
        world_dressing::Dressing,
    },
    scenery::canopy::CanopyGroup,
};
use flock::Flock;
use ground::{Critter, Darter};
use species::{Group, Perch, SPECIES, Species};

/// Census cadence; the simulation itself runs every frame.
const CENSUS_S: f32 = 0.5;
/// Groups spawn between these distances from the player, always out of view.
const SPAWN_NEAR_M: f32 = 14.0;
const SPAWN_FAR_M: f32 = 58.0;
/// Groups farther than this are released back to the pool.
const RELEASE_M: f32 = 78.0;
/// Cosine of the half-angle treated as "in view" (wider than the real frustum).
const VIEW_COS: f32 = 0.66;
const VIEW_FAR_M: f32 = 70.0;
const MAX_QUEUED_CALLS: usize = 8;

pub(in crate::game) struct AmbientLifePlugin;

impl Plugin for AmbientLifePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AmbientCalls>()
            .init_resource::<Population>()
            .add_systems(Update, live);
    }
}

/// One positioned ambient sound waiting for the audio driver.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct AmbientCall {
    pub(in crate::game) key: &'static str,
    events: [&'static str; 3],
    count: usize,
    pub(in crate::game) at: Vec2,
    pub(in crate::game) gain: f32,
}

impl AmbientCall {
    /// The events to try, first preferred.
    pub(in crate::game) fn events(&self) -> &[&'static str] {
        &self.events[..self.count]
    }
}

/// Calls queued by ambient animals and spot ambience, drained by the audio driver each frame.
#[derive(Resource, Default)]
pub(in crate::game) struct AmbientCalls(Vec<AmbientCall>);

impl AmbientCalls {
    pub(in crate::game) fn drain(&mut self) -> std::vec::Drain<'_, AmbientCall> {
        self.0.drain(..)
    }
}

/// Marks a decorative ambient animal.
#[derive(Component)]
struct AmbientAnimal;

/// xorshift64*: decorative randomness kept apart from every authoritative stream.
pub(super) struct Dice(u64);

impl Default for Dice {
    fn default() -> Self {
        Self(0x9e37_79b9_7f4a_7c15)
    }
}

impl Dice {
    pub(super) fn unit(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1_u64 << 24) as f32
    }

    pub(super) fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

/// What one simulation frame may read and emit.
pub(super) struct Step<'a> {
    pub(super) now: f32,
    pub(super) dt: f32,
    pub(super) player: Vec3,
    pub(super) dice: &'a mut Dice,
    dressing: &'a Dressing,
    calls: &'a mut AmbientCalls,
    placed: &'a mut Vec<(Entity, Transform)>,
    clips: &'a mut Vec<(Entity, &'static str, bool)>,
}

impl Step<'_> {
    pub(super) fn ground(&self, at: Vec2) -> f32 {
        self.dressing.height_at(at).unwrap_or(0.0)
    }

    pub(super) fn call(&mut self, key: &'static str, events: &[&'static str], at: Vec2, gain: f32) {
        if self.calls.0.len() >= MAX_QUEUED_CALLS || events.is_empty() {
            return;
        }
        let mut list = [""; 3];
        let count = events.len().min(3);
        list[..count].copy_from_slice(&events[..count]);
        self.calls.0.push(AmbientCall {
            key,
            events: list,
            count,
            at,
            gain,
        });
    }

    pub(super) fn animate(&mut self, entity: Entity, clip: &'static str, looped: bool) {
        self.clips.push((entity, clip, looped));
    }

    pub(super) fn place(&mut self, entity: Entity, transform: Transform) {
        self.placed.push((entity, transform));
    }
}

#[derive(Resource, Default)]
struct Population {
    region: Option<RegionId>,
    flocks: Vec<Flock>,
    critters: Vec<Critter>,
    darters: Vec<Darter>,
    pool: HashMap<&'static str, Vec<Entity>>,
    dice: Dice,
    next_census: f32,
    next_spot: f32,
    rotation: usize,
    placed: Vec<(Entity, Transform)>,
    clips: Vec<(Entity, &'static str, bool)>,
}

impl Population {
    fn counts(&self) -> [usize; 3] {
        let birds = self.flocks.iter().map(|f| f.members.len()).sum();
        [birds, self.critters.len(), self.darters.len()]
    }

    fn release(&mut self, commands: &mut Commands, species: usize, entity: Entity) {
        commands.entity(entity).insert(Visibility::Hidden);
        self.pool
            .entry(SPECIES[species].id)
            .or_default()
            .push(entity);
    }

    fn release_all(&mut self, commands: &mut Commands) {
        for flock in std::mem::take(&mut self.flocks) {
            for member in flock.members {
                self.release(commands, flock.species, member.entity);
            }
        }
        for critter in std::mem::take(&mut self.critters) {
            self.release(commands, critter.species, critter.entity);
        }
        for darter in std::mem::take(&mut self.darters) {
            self.release(commands, darter.species, darter.entity);
        }
    }

    /// A pooled body or a new instance of `species`, placed at `at`.
    fn body(&mut self, commands: &mut Commands, species: usize, at: Vec3) -> Option<Entity> {
        let kind = &SPECIES[species];
        let transform = Transform::from_translation(at);
        if let Some(entity) = self.pool.get_mut(kind.id).and_then(Vec::pop) {
            commands
                .entity(entity)
                .insert((transform, Visibility::Inherited));
            return Some(entity);
        }
        let id = AssetId::parse(kind.id)?;
        let entity = spawn_asset(commands, id, transform);
        commands.entity(entity).insert(AmbientAnimal);
        Some(entity)
    }
}

/// The player's camera, for "never spawn in view".
struct View {
    eye: Vec3,
    forward: Vec3,
}

impl View {
    fn sees(&self, at: Vec3) -> bool {
        let to = at - self.eye;
        let distance = to.length();
        distance < VIEW_FAR_M && to.dot(self.forward) > VIEW_COS * distance
    }
}

#[allow(clippy::too_many_arguments)]
fn live(
    mut commands: Commands,
    time: Res<Time>,
    frame: Res<GameFrame>,
    settings: Res<SettingsState>,
    dressing: Res<Dressing>,
    assets: Res<AssetCatalog>,
    camera: Single<&Transform, (With<WorldCamera>, Without<AmbientAnimal>)>,
    avatars: Query<(&AvatarTarget, &AvatarState), Without<Pooled>>,
    canopies: Query<&CanopyGroup>,
    mut bodies: Query<&mut Transform, (With<AmbientAnimal>, Without<WorldCamera>)>,
    mut calls: ResMut<AmbientCalls>,
    mut population: ResMut<Population>,
) {
    let population = &mut *population;
    if population.region != frame.region_id {
        population.region = frame.region_id;
        population.release_all(&mut commands);
    }
    let Some(player) = avatars.iter().find(|(a, _)| a.local).map(|(_, s)| s.shown) else {
        return;
    };
    if dressing.height_at(player.xz()).is_none() {
        return;
    }
    let now = time.elapsed_secs();
    let view = View {
        eye: camera.translation,
        forward: *camera.forward(),
    };
    if now >= population.next_census {
        population.next_census = now + CENSUS_S;
        census(
            population,
            &mut commands,
            &settings,
            &dressing,
            &assets,
            &view,
            player,
            now,
        );
    }
    simulate(
        population,
        &dressing,
        &canopies,
        &mut calls,
        player,
        now,
        time.delta_secs(),
    );
    for (entity, transform) in population.placed.drain(..) {
        if let Ok(mut body) = bodies.get_mut(entity) {
            *body = transform;
        }
    }
    for (entity, clip, looped) in population.clips.drain(..) {
        commands.entity(entity).insert(AnimationRequest {
            state: clip.to_owned(),
            looped,
            speed: 1.0,
            paused: false,
            restart: !looped,
        });
    }
    spot_ambience(population, &dressing, &mut calls, player, now);
}

fn simulate(
    population: &mut Population,
    dressing: &Dressing,
    canopies: &Query<&CanopyGroup>,
    calls: &mut AmbientCalls,
    player: Vec3,
    now: f32,
    dt: f32,
) {
    let Population {
        flocks,
        critters,
        darters,
        dice,
        placed,
        clips,
        ..
    } = population;
    let mut step = Step {
        now,
        dt,
        player,
        dice,
        dressing,
        calls,
        placed,
        clips,
    };
    for flock in flocks.iter_mut() {
        let kind = &SPECIES[flock.species];
        let center = flock.center;
        flock.update(kind, &mut step, || {
            perch_for(kind, center, player, dressing, canopies)
        });
    }
    for critter in critters.iter_mut() {
        critter.update(&SPECIES[critter.species], &mut step);
    }
    for darter in darters.iter_mut() {
        darter.update(&SPECIES[darter.species], &mut step);
    }
}

/// Where a flock circling `center` would settle: a crown top or open ground, never close to
/// the player.
fn perch_for(
    kind: &Species,
    center: Vec2,
    player: Vec3,
    dressing: &Dressing,
    canopies: &Query<&CanopyGroup>,
) -> Option<Vec3> {
    let clear = |at: Vec3| at.xz().distance(player.xz()) > kind.flee_m * 1.6;
    match kind.perch {
        Perch::Crown => canopies
            .iter()
            .filter_map(CanopyGroup::perch)
            .filter(|top| top.xz().distance(center) < 22.0 && clear(*top))
            .min_by(|a, b| {
                a.xz()
                    .distance_squared(center)
                    .total_cmp(&b.xz().distance_squared(center))
            }),
        Perch::Ground => {
            let ground = dressing.height_at(center)?;
            let spot = center.extend(ground).xzy();
            (clear(spot) && dressing.pond_distance(center) > 0.6).then_some(spot)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn census(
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
    match kind.group {
        Group::Bird => spawn_flock(
            population, commands, dressing, view, now, index, center, radius, size,
        ),
        Group::Ground => spawn_critters(
            population, commands, dressing, view, player, now, index, center, radius, size,
        ),
        Group::Insect => spawn_darters(
            population, commands, dressing, view, player, now, index, center, radius, size,
        ),
    }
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

/// Spot ambience: now and then, a one-shot from a nearby micro-habitat (frogs in the marsh,
/// drips in the fern grove, creaking conifers, pebbles on the fossil slopes).
fn spot_ambience(
    population: &mut Population,
    dressing: &Dressing,
    calls: &mut AmbientCalls,
    player: Vec3,
    now: f32,
) {
    if now < population.next_spot {
        return;
    }
    population.next_spot = now + population.dice.range(7.0, 15.0);
    let nearest = dressing
        .micro()
        .iter()
        .filter_map(|micro| species::spot(micro.theme).map(|spot| (micro, spot)))
        .map(|(micro, spot)| {
            (
                micro.center.distance(player.xz()) - micro.radius,
                micro,
                spot,
            )
        })
        .filter(|(distance, ..)| *distance < 28.0)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, micro, (key, events))) = nearest else {
        return;
    };
    let dice = &mut population.dice;
    let at = micro.center
        + Vec2::from_angle(dice.unit() * std::f32::consts::TAU)
            * dice.unit().sqrt()
            * micro.radius
            * 0.7;
    let event = events[(dice.unit() * events.len() as f32) as usize % events.len()];
    if calls.0.len() < MAX_QUEUED_CALLS {
        calls.0.push(AmbientCall {
            key,
            events: [event, events[0], ""],
            count: 2,
            at,
            gain: 0.7,
        });
    }
}
