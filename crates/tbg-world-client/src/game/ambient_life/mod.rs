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

mod census;
mod flock;
mod ground;
mod species;
mod spots;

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
use species::{Perch, SPECIES, Species};

/// Census cadence; the simulation itself runs every frame.
const CENSUS_S: f32 = 0.5;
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
    /// A single positioned one-shot of `key`'s `event`, as work sites queue them.
    pub(in crate::game) fn new(
        key: &'static str,
        event: &'static str,
        at: Vec2,
        gain: f32,
    ) -> Self {
        Self {
            key,
            events: [event, "", ""],
            count: 1,
            at,
            gain,
        }
    }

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

    /// Queue a call unless the frame's queue is already full.
    pub(in crate::game) fn push(&mut self, call: AmbientCall) {
        if self.0.len() < MAX_QUEUED_CALLS {
            self.0.push(call);
        }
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
    /// Census turn per group, so each species of a group leads in turn.
    rotation: [usize; 3],
    placed: Vec<(Entity, Transform)>,
    clips: Vec<(Entity, &'static str, bool)>,
}

impl Population {
    fn counts(&self) -> [usize; 3] {
        let birds = self.flocks.iter().map(|f| f.members.len()).sum();
        [birds, self.critters.len(), self.darters.len()]
    }

    fn release(&mut self, commands: &mut Commands, species: usize, entity: Entity) {
        commands
            .entity(entity)
            .insert(Visibility::Hidden)
            .remove::<crate::assets::AnimationRequest>();
        self.pool
            .entry(SPECIES[species].id)
            .or_default()
            .push(entity);
    }

    fn release_all(&mut self, commands: &mut Commands) {
        for flock in std::mem::take(&mut self.flocks) {
            for member in flock.members {
                commands.entity(member.entity).despawn();
            }
        }
        for critter in std::mem::take(&mut self.critters) {
            commands.entity(critter.entity).despawn();
        }
        for darter in std::mem::take(&mut self.darters) {
            commands.entity(darter.entity).despawn();
        }
        for (_, pooled) in std::mem::take(&mut self.pool) {
            for entity in pooled {
                commands.entity(entity).despawn();
            }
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
        census::census(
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
    spots::spot_ambience(population, &dressing, &mut calls, player, now);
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
