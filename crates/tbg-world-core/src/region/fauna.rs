//! Farm fauna at runtime (ADR-0024, ADR-0025): territories place their
//! residents, pace respawns and promote an elite every so many spawns.
//! Members graze and wander; passive species flee from strikes, defensive
//! ones chase and strike back, territorial ones also engage characters
//! that come close and may charge after a visible windup. Animal bodies
//! never overlap: a step that would enter another animal slides or waits.

use crate::{
    Direction, EntityAction, EntityHandle, Facing, MovePose, MoveProfile, Position, Tick,
    WorldError,
    combat::after,
    content::{FaunaAttack, FaunaCharge, FaunaTuning, SpeciesDefinition, Temperament},
    entity::{EntityKind, FaunaMember},
    movement::{glide_to, step_movement},
    spatial::in_radius,
};

use super::RegionState;

/// How far ahead a frightened member aims while it runs.
const FLEE_REACH_CM: i64 = 600;
/// Spawn attempts per due member and tick before it waits for the next tick.
const SPAWN_ATTEMPTS: usize = 8;
/// Bodies keep this gap besides their footprints.
const BODY_GAP_CM: i32 = 10;
/// A strike stays visible to viewers this long (ADR-0025).
pub(super) const STRIKE_SHOWN_TICKS: u16 = 6;
/// Territorial members look for intruders this often.
const AGGRO_PERIOD_TICKS: u64 = 5;
/// After a charge the member stands still this long.
const RECOVER_TICKS: u16 = 12;

#[derive(Clone)]
struct Species {
    key: String,
    temperament: Temperament,
    walk: MoveProfile,
    run: MoveProfile,
    max_hp: u16,
    experience: u32,
    attack: Option<FaunaAttack>,
    charge: Option<FaunaCharge>,
    tuning: FaunaTuning,
    half_length: i32,
    half_width: i32,
}

impl Species {
    fn new(definition: &SpeciesDefinition) -> Option<Self> {
        let extent = definition.footprint_half_extent_cm();
        Some(Self {
            key: definition.key().to_owned(),
            temperament: definition.temperament(),
            walk: MoveProfile::new(definition.step_cm(), extent)?,
            run: MoveProfile::new(definition.run_step_cm(), extent)?,
            max_hp: definition.max_hp(),
            experience: definition.experience(),
            attack: definition.attack(),
            charge: definition.charge(),
            tuning: definition.tuning(),
            half_length: definition.body_half_length_cm(),
            half_width: definition.body_half_width_cm(),
        })
    }

    fn body(&self, center: Position, facing: Facing) -> BodyBox {
        BodyBox {
            center,
            half_length: i64::from(self.half_length),
            half_width: i64::from(self.half_width),
            facing,
        }
    }
}

/// An animal body as a box oriented along one of the eight facings.
#[derive(Clone, Copy)]
pub(super) struct BodyBox {
    center: Position,
    half_length: i64,
    half_width: i64,
    facing: Facing,
}

/// Unit axis scale for the integer separating-axis test.
const AXIS: i64 = 1_000;

impl BodyBox {
    /// Forward and sideways axes, scaled to `AXIS` (diagonals use 707).
    fn axes(self) -> [(i64, i64); 2] {
        let (x, z) = facing_vector(self.facing);
        let diagonal = x != 0 && z != 0;
        let scale = if diagonal { 707 } else { AXIS };
        let forward = (i64::from(x) * scale, i64::from(z) * scale);
        [forward, (-forward.1, forward.0)]
    }

    fn radius_along(self, axis: (i64, i64)) -> i64 {
        let [forward, side] = self.axes();
        let dot = |a: (i64, i64)| (a.0 * axis.0 + a.1 * axis.1).abs();
        (dot(forward) * self.half_length + dot(side) * self.half_width) / (AXIS * AXIS)
    }

    /// True when the boxes, grown by `gap`, overlap on every separating axis.
    fn overlaps(self, other: Self, gap: i64) -> bool {
        let dx = i64::from(other.center.x_cm) - i64::from(self.center.x_cm);
        let dz = i64::from(other.center.z_cm) - i64::from(self.center.z_cm);
        self.axes().into_iter().chain(other.axes()).all(|axis| {
            let distance = (dx * axis.0 + dz * axis.1).abs() / AXIS;
            distance <= self.radius_along(axis) + other.radius_along(axis) + gap
        })
    }
}

struct Population {
    regular: Species,
    elite: Option<Species>,
    elite_every: u16,
    /// Regular spawns since the last elite.
    since_elite: u16,
    respawn_ticks: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
    Graze,
    Wander(Position),
    Flee(EntityHandle),
    Pursue(EntityHandle),
    Windup(EntityHandle, Facing),
    Charge(EntityHandle, Facing),
    Recover(EntityHandle),
    Return(Position),
}

#[derive(Clone, Copy)]
struct Member {
    population: usize,
    elite: bool,
    handle: Option<EntityHandle>,
    plan: Plan,
    until: Tick,
    /// The end of the current chase, if any.
    chase_until: Tick,
    next_charge: Tick,
    remove_at: Option<Tick>,
    respawn_at: Option<Tick>,
    /// Characters a charge already hit.
    charged: [Option<EntityHandle>; 4],
}

pub(super) struct Territory {
    home: Position,
    habitat: i32,
    spread: i32,
    spawn_interval: u16,
    next_spawn: Tick,
    populations: Vec<Population>,
    members: Vec<Member>,
}

impl Territory {
    fn contains(&self, position: Position) -> bool {
        let half = i64::from(self.habitat);
        (i64::from(position.x_cm) - i64::from(self.home.x_cm)).abs() <= half
            && (i64::from(position.z_cm) - i64::from(self.home.z_cm)).abs() <= half
    }

    fn clamp(&self, position: Position, extent: i32) -> Position {
        let reach = self.habitat - extent;
        let clamp = |value: i32, center: i32| value.clamp(center - reach, center + reach);
        Position::new(
            clamp(position.x_cm, self.home.x_cm),
            clamp(position.z_cm, self.home.z_cm),
        )
    }

    fn species(&self, member: &Member) -> &Species {
        let population = &self.populations[member.population];
        match (&population.elite, member.elite) {
            (Some(elite), true) => elite,
            _ => &population.regular,
        }
    }

    fn elite_alive(&self) -> bool {
        self.members
            .iter()
            .any(|member| member.elite && member.handle.is_some())
    }
}

impl RegionState {
    pub(crate) fn configure_territory(
        &mut self,
        territory: &crate::content::TerritoryDefinition,
    ) -> Result<(), WorldError> {
        let definition = &self.definition;
        let home = definition
            .spawn_pad_position(territory.home_pad_key())
            .ok_or(WorldError::InvalidContent)?;
        let mut populations = Vec::new();
        let mut members = Vec::new();
        for resident in territory.residents() {
            let species = definition
                .species_named(resident.species_key())
                .ok_or(WorldError::InvalidContent)?;
            let population = Population {
                regular: Species::new(species).ok_or(WorldError::InvalidContent)?,
                elite: match species.elite() {
                    Some(elite) => Some(Species::new(elite).ok_or(WorldError::InvalidContent)?),
                    None => None,
                },
                elite_every: species.elite_every_spawns(),
                since_elite: 0,
                respawn_ticks: resident.respawn_ticks(),
            };
            for _ in 0..resident.count() {
                members.push(Member {
                    population: populations.len(),
                    elite: false,
                    handle: None,
                    plan: Plan::Graze,
                    until: Tick::ZERO,
                    chase_until: Tick::ZERO,
                    next_charge: Tick::ZERO,
                    remove_at: None,
                    respawn_at: Some(Tick::ZERO),
                    charged: [None; 4],
                });
            }
            populations.push(population);
        }
        self.territories.push(Territory {
            home,
            habitat: territory.habitat_half_extent_cm(),
            spread: territory.spread_cm(),
            spawn_interval: territory.spawn_interval_ticks(),
            next_spawn: Tick::ZERO,
            populations,
            members,
        });
        Ok(())
    }

    pub(super) fn advance_fauna(&mut self, tick: Tick) {
        for territory in 0..self.territories.len() {
            for slot in 0..self.territories[territory].members.len() {
                self.advance_member(territory, slot, tick);
            }
        }
    }

    fn advance_member(&mut self, territory: usize, slot: usize, tick: Tick) {
        let member = self.territories[territory].members[slot];
        let Some(handle) = member.handle else {
            if member.respawn_at.is_some_and(|due| tick >= due) {
                self.respawn_member(territory, slot, tick);
            }
            return;
        };
        if let Some(remove_at) = member.remove_at {
            if tick >= remove_at {
                let _ = self.despawn(handle);
                let state = &mut self.territories[territory];
                let respawn = state.populations[member.population].respawn_ticks;
                let member = &mut state.members[slot];
                member.handle = None;
                member.remove_at = None;
                member.respawn_at = after(tick, respawn);
            }
            return;
        }
        let Ok(pose) = self.entity(handle).map(|entity| entity.pose) else {
            self.territories[territory].members[slot].handle = None;
            return;
        };
        let next = self.plan_step(territory, slot, handle, pose, tick);
        if next.position != pose.position {
            self.spatial.update(handle, pose.position, next.position);
        }
        if let Ok(entity) = self.entity_mut(handle) {
            entity.pose = next;
        }
    }

    fn plan_step(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        tick: Tick,
    ) -> MovePose {
        let member = self.territories[territory].members[slot];
        let species = self.territories[territory].species(&member).clone();
        if species.temperament == Temperament::Territorial
            && matches!(member.plan, Plan::Graze | Plan::Wander(_))
            && tick.get() % AGGRO_PERIOD_TICKS == 0
            && let Some(intruder) = self.intruder(territory, pose.position, species.tuning.aggro_cm)
        {
            self.chase(territory, slot, intruder, tick);
        }
        let member = self.territories[territory].members[slot];
        match member.plan {
            Plan::Graze => {
                if tick >= member.until {
                    self.choose_plan(territory, slot, tick);
                }
                pose
            }
            Plan::Wander(to) | Plan::Return(to) => {
                let moved = self.body_step(handle, pose, species.walk, to);
                if moved.position == to || moved.position == pose.position || tick >= member.until {
                    self.graze(territory, slot, tick);
                }
                moved
            }
            Plan::Flee(threat) => self.flee_step(territory, slot, handle, pose, threat, tick),
            Plan::Pursue(target) => self.pursue_step(territory, slot, handle, pose, target, tick),
            Plan::Windup(target, facing) => {
                if tick >= member.until {
                    self.start_charge(territory, slot, handle, target, facing, tick);
                } else {
                    self.act(handle, EntityAction::Windup, 2, tick);
                }
                MovePose { facing, ..pose }
            }
            Plan::Charge(target, facing) => {
                self.charge_step(territory, slot, handle, pose, (target, facing), tick)
            }
            Plan::Recover(target) => {
                if tick >= member.until {
                    let state = &mut self.territories[territory].members[slot];
                    state.plan = if tick < state.chase_until {
                        Plan::Pursue(target)
                    } else {
                        Plan::Graze
                    };
                }
                pose
            }
        }
    }

    /// A strike landed on a farm member (C012 rules already checked).
    pub(super) fn fauna_struck(&mut self, target: EntityHandle, hitter: EntityHandle, tick: Tick) {
        let Ok(entity) = self.entity(target) else {
            return;
        };
        let Some(FaunaMember { territory, slot }) = entity.fauna_member() else {
            return;
        };
        let (position, defeated) = (entity.pose.position, entity.vitals.hp == 0);
        let member = self.territories[territory].members[slot];
        let species = self.territories[territory].species(&member).clone();
        if defeated {
            let member = &mut self.territories[territory].members[slot];
            member.remove_at = Some(after(tick, species.tuning.corpse_ticks).unwrap_or(tick));
            member.plan = Plan::Graze;
            self.grant_experience(hitter, species.experience);
        } else {
            self.react(territory, slot, hitter, tick);
        }
        self.alarm(territory, slot, position, hitter, tick);
    }

    /// Passive members flee; the others chase the striker.
    fn react(&mut self, territory: usize, slot: usize, threat: EntityHandle, tick: Tick) {
        let member = self.territories[territory].members[slot];
        if matches!(member.plan, Plan::Windup(..) | Plan::Charge(..)) {
            return;
        }
        let species = self.territories[territory].species(&member).clone();
        match species.temperament {
            Temperament::Passive => {
                let member = &mut self.territories[territory].members[slot];
                member.plan = Plan::Flee(threat);
                member.until = member
                    .until
                    .max(after(tick, species.tuning.flee_ticks).unwrap_or(tick));
            }
            Temperament::Defensive | Temperament::Territorial => {
                self.chase(territory, slot, threat, tick);
            }
        }
    }

    fn chase(&mut self, territory: usize, slot: usize, target: EntityHandle, tick: Tick) {
        let member = self.territories[territory].members[slot];
        let pursue = self.territories[territory]
            .species(&member)
            .tuning
            .pursue_ticks;
        let member = &mut self.territories[territory].members[slot];
        member.plan = Plan::Pursue(target);
        member.chase_until = after(tick, pursue).unwrap_or(tick);
    }

    /// Live members near the struck one react to the same striker.
    fn alarm(
        &mut self,
        territory: usize,
        struck: usize,
        origin: Position,
        threat: EntityHandle,
        tick: Tick,
    ) {
        for slot in 0..self.territories[territory].members.len() {
            let member = self.territories[territory].members[slot];
            let radius = self.territories[territory].species(&member).tuning.alarm_cm;
            let Some(handle) = member.handle.filter(|_| member.remove_at.is_none()) else {
                continue;
            };
            if slot != struck
                && self
                    .entity(handle)
                    .is_ok_and(|entity| in_radius(origin, entity.pose.position, radius))
            {
                self.react(territory, slot, threat, tick);
            }
        }
    }

    fn flee_step(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        threat: EntityHandle,
        tick: Tick,
    ) -> MovePose {
        let member = self.territories[territory].members[slot];
        let threat_position = self.entity(threat).ok().map(|entity| entity.pose.position);
        let Some(from) = threat_position.filter(|_| tick < member.until) else {
            self.graze(territory, slot, tick);
            return pose;
        };
        let away_x = i64::from(pose.position.x_cm) - i64::from(from.x_cm);
        let away_z = i64::from(pose.position.z_cm) - i64::from(from.z_cm);
        let length = (away_x * away_x + away_z * away_z).isqrt().max(1);
        let aim = Position::new(
            (i64::from(pose.position.x_cm) + away_x * FLEE_REACH_CM / length) as i32,
            (i64::from(pose.position.z_cm) + away_z * FLEE_REACH_CM / length) as i32,
        );
        let species = self.territories[territory].species(&member).clone();
        let aim = self.territories[territory].clamp(aim, species.run.half_extent_cm());
        self.body_step(handle, pose, species.run, aim)
    }

    fn pursue_step(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        target: EntityHandle,
        tick: Tick,
    ) -> MovePose {
        let member = self.territories[territory].members[slot];
        let species = self.territories[territory].species(&member).clone();
        let target_state = self.entity(target).ok().and_then(|entity| {
            let character = entity.character().ok()?;
            (entity.vitals.hp > 0 && !character.passage_fenced)
                .then_some((entity.pose.position, entity.profile.half_extent_cm()))
        });
        // The leash: a chase ends with time or when the target leaves the habitat.
        let Some((at, extent)) = target_state.filter(|(at, _)| {
            tick < member.chase_until && self.territories[territory].contains(*at)
        }) else {
            let home = self.territories[territory].home;
            let member = &mut self.territories[territory].members[slot];
            member.plan = Plan::Return(home);
            member.until = after(tick, 400).unwrap_or(tick);
            return pose;
        };
        if let Some(charge) = species.charge
            && tick >= member.next_charge
            && self.charge_window(pose.position, at, charge)
            && let Some(facing) = facing_toward(pose.position, at)
        {
            let member = &mut self.territories[territory].members[slot];
            member.plan = Plan::Windup(target, facing);
            member.until = after(tick, charge.windup_ticks).unwrap_or(tick);
            member.next_charge = after(tick, charge.cooldown_ticks).unwrap_or(tick);
            self.act(handle, EntityAction::Windup, 2, tick);
            return MovePose { facing, ..pose };
        }
        let Some(attack) = species.attack else {
            return pose;
        };
        let edge = i64::from(pose.position.x_cm - at.x_cm).pow(2)
            + i64::from(pose.position.z_cm - at.z_cm).pow(2);
        // The head is half a body length ahead of the center: strike from
        // there, so a long animal does not walk into its target.
        let front = species.half_length.max(species.run.half_extent_cm());
        let reach = i64::from(attack.range_cm + front + extent);
        if edge <= reach * reach && self.definition.clear_attack_line(pose.position, at) {
            self.fauna_strike(handle, target, attack, tick);
            return MovePose {
                facing: facing_toward(pose.position, at).unwrap_or(pose.facing),
                ..pose
            };
        }
        self.body_step(handle, pose, species.run, at)
    }

    fn charge_window(&self, from: Position, to: Position, charge: FaunaCharge) -> bool {
        let dx = i64::from(to.x_cm) - i64::from(from.x_cm);
        let dz = i64::from(to.z_cm) - i64::from(from.z_cm);
        let distance = (dx * dx + dz * dz).isqrt();
        (i64::from(charge.min_cm)..=i64::from(charge.max_cm)).contains(&distance)
            && self.definition.clear_attack_line(from, to)
    }

    fn start_charge(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        target: EntityHandle,
        facing: Facing,
        tick: Tick,
    ) {
        let member = self.territories[territory].members[slot];
        let Some(charge) = self.territories[territory].species(&member).charge else {
            return;
        };
        let member = &mut self.territories[territory].members[slot];
        member.plan = Plan::Charge(target, facing);
        member.until = after(tick, charge.charge_ticks).unwrap_or(tick);
        member.charged = [None; 4];
        self.act(handle, EntityAction::Charge, charge.charge_ticks, tick);
    }

    /// A straight run along the telegraphed heading that hits each character once.
    fn charge_step(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        (target, facing): (EntityHandle, Facing),
        tick: Tick,
    ) -> MovePose {
        let member = self.territories[territory].members[slot];
        let species = self.territories[territory].species(&member).clone();
        let Some(charge) = species.charge else {
            return pose;
        };
        let profile =
            MoveProfile::new(charge.step_cm, species.run.half_extent_cm()).unwrap_or(species.run);
        let (x, z) = facing_vector(facing);
        let direction = Direction::new(x, z).unwrap_or(Direction::NEUTRAL);
        let mut next = step_movement(&self.definition, pose, profile, direction);
        let territory_state = &self.territories[territory];
        if !territory_state.contains(next.position)
            || self.overlaps_animal(Some(handle), species.body(next.position, facing))
        {
            next = pose;
        }
        next.facing = facing;
        self.charge_hits(
            territory,
            slot,
            handle,
            next.position,
            profile.half_extent_cm(),
            charge,
            tick,
        );
        if tick >= member.until || next.position == pose.position {
            let member = &mut self.territories[territory].members[slot];
            member.plan = Plan::Recover(target);
            member.until = after(tick, RECOVER_TICKS).unwrap_or(tick);
        }
        next
    }

    #[allow(clippy::too_many_arguments)]
    fn charge_hits(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        at: Position,
        extent: i32,
        charge: FaunaCharge,
        tick: Tick,
    ) {
        let struck: Vec<EntityHandle> = self
            .spatial
            .candidates(at)
            .filter(|other| {
                self.entity(*other).is_ok_and(|entity| {
                    entity
                        .character()
                        .is_ok_and(|character| !character.passage_fenced)
                        && entity.vitals.hp > 0
                        && in_radius(
                            at,
                            entity.pose.position,
                            extent + entity.profile.half_extent_cm() + BODY_GAP_CM,
                        )
                })
            })
            .collect();
        for target in struck {
            let member = &mut self.territories[territory].members[slot];
            if member.charged.contains(&Some(target)) {
                continue;
            }
            if let Some(free) = member.charged.iter_mut().find(|entry| entry.is_none()) {
                *free = Some(target);
            }
            if let Some(times) = self.strike_times(tick) {
                self.apply_damage(handle, target, times, charge.damage_hp);
            }
        }
    }

    fn fauna_strike(
        &mut self,
        handle: EntityHandle,
        target: EntityHandle,
        attack: FaunaAttack,
        tick: Tick,
    ) {
        let ready = self
            .entity(handle)
            .is_ok_and(|entity| tick >= entity.vitals.next_attack);
        if !ready {
            return;
        }
        if let Some(times) = self.strike_times(tick) {
            self.apply_damage(handle, target, times, attack.damage_hp);
        }
        if let Ok(entity) = self.entity_mut(handle) {
            entity.vitals.next_attack = after(tick, attack.cooldown_ticks).unwrap_or(tick);
        }
        self.act(handle, EntityAction::Strike, STRIKE_SHOWN_TICKS, tick);
    }

    /// The nearest live character inside the territory within `radius`.
    fn intruder(&self, territory: usize, from: Position, radius: i32) -> Option<EntityHandle> {
        self.spatial
            .candidates(from)
            .filter_map(|handle| {
                let entity = self.entity(handle).ok()?;
                let character = entity.character().ok()?;
                let at = entity.pose.position;
                (character.lease.is_some()
                    && !character.passage_fenced
                    && entity.vitals.hp > 0
                    && self.territories[territory].contains(at)
                    && in_radius(from, at, radius))
                .then_some((handle, at))
            })
            .min_by_key(|&(handle, at)| (super::encounter::squared_distance(from, at), handle))
            .map(|(handle, _)| handle)
    }

    pub(super) fn act(
        &mut self,
        handle: EntityHandle,
        action: EntityAction,
        ticks: u16,
        tick: Tick,
    ) {
        if let Ok(entity) = self.entity_mut(handle) {
            entity.action = action;
            entity.action_until = after(tick, ticks).unwrap_or(tick);
        }
    }

    /// One step toward `to` that never enters another animal's body:
    /// the full step, else one axis, else none.
    fn body_step(
        &self,
        handle: EntityHandle,
        pose: MovePose,
        profile: MoveProfile,
        to: Position,
    ) -> MovePose {
        let moved = glide_to(&self.definition, pose, profile, to);
        let Some(species) = self.species_of(handle) else {
            return moved;
        };
        if !self.overlaps_animal(Some(handle), species.body(moved.position, moved.facing)) {
            return moved;
        }
        let along_x = Position::new(moved.position.x_cm, pose.position.z_cm);
        let along_z = Position::new(pose.position.x_cm, moved.position.z_cm);
        for slide in [along_x, along_z] {
            if slide != pose.position
                && !self.overlaps_animal(Some(handle), species.body(slide, moved.facing))
            {
                return MovePose {
                    position: slide,
                    facing: moved.facing,
                };
            }
        }
        pose
    }

    /// Another animal's body (besides `own`) would touch this body.
    pub(super) fn overlaps_animal(&self, own: Option<EntityHandle>, body: BodyBox) -> bool {
        self.spatial.candidates(body.center).any(|other| {
            own.is_none_or(|own| other.id != own.id)
                && self
                    .animal_body(other)
                    .is_some_and(|other| body.overlaps(other, i64::from(BODY_GAP_CM)))
        })
    }

    /// The species of a farm member.
    fn species_of(&self, handle: EntityHandle) -> Option<Species> {
        let member = self.entity(handle).ok()?.fauna_member()?;
        let territory = self.territories.get(member.territory)?;
        let state = territory.members.get(member.slot)?;
        Some(territory.species(state).clone())
    }

    /// An animal's body box; the forest creature is a square of its footprint.
    pub(super) fn animal_body(&self, handle: EntityHandle) -> Option<BodyBox> {
        let entity = self.entity(handle).ok()?;
        if !entity.is_animal() {
            return None;
        }
        Some(match self.species_of(handle) {
            Some(species) => species.body(entity.pose.position, entity.pose.facing),
            None => {
                let extent = i64::from(entity.profile.half_extent_cm());
                BodyBox {
                    center: entity.pose.position,
                    half_length: extent,
                    half_width: extent,
                    facing: Facing::North,
                }
            }
        })
    }

    fn graze(&mut self, territory: usize, slot: usize, tick: Tick) {
        let member = self.territories[territory].members[slot];
        let ticks = self.jitter(
            self.territories[territory]
                .species(&member)
                .tuning
                .graze_ticks,
        );
        let member = &mut self.territories[territory].members[slot];
        member.plan = Plan::Graze;
        member.until = after(tick, ticks).unwrap_or(tick);
    }

    /// Keep grazing, or walk to a fresh spot near home.
    fn choose_plan(&mut self, territory: usize, slot: usize, tick: Tick) {
        if self.rng.next_u64() % 3 == 0 {
            self.graze(territory, slot, tick);
            return;
        }
        let member = self.territories[territory].members[slot];
        let species = self.territories[territory].species(&member).clone();
        let spot = self.random_spot(territory, species.walk.half_extent_cm());
        let member = &mut self.territories[territory].members[slot];
        member.plan = Plan::Wander(spot);
        member.until = after(tick, species.tuning.wander_ticks.saturating_mul(3)).unwrap_or(tick);
    }

    /// Between half and one and a half times the authored duration.
    fn jitter(&mut self, ticks: u16) -> u16 {
        let base = u64::from(ticks);
        (base / 2 + self.rng.next_u64() % (base + 1)).min(u64::from(u16::MAX)) as u16
    }

    fn random_spot(&mut self, territory: usize, extent: i32) -> Position {
        let spread = self.territories[territory].spread;
        let span = 2 * u64::try_from(spread).unwrap_or(0) + 1;
        let dx = (self.rng.next_u64() % span) as i32 - spread;
        let dz = (self.rng.next_u64() % span) as i32 - spread;
        let home = self.territories[territory].home;
        self.territories[territory].clamp(Position::new(home.x_cm + dx, home.z_cm + dz), extent)
    }

    /// The territory paces respawns; the first population fills at once.
    fn respawn_member(&mut self, territory: usize, slot: usize, tick: Tick) {
        let state = &self.territories[territory];
        let member = state.members[slot];
        let initial = member.respawn_at == Some(Tick::ZERO);
        if !initial && tick < state.next_spawn {
            return;
        }
        let population = &state.populations[member.population];
        let elite = population.elite.is_some()
            && population.since_elite.saturating_add(1) > population.elite_every
            && !state.elite_alive();
        let species = if elite {
            population.elite.clone()
        } else {
            Some(population.regular.clone())
        };
        let Some(species) = species else {
            return;
        };
        for _ in 0..SPAWN_ATTEMPTS {
            let position = self.random_spot(territory, species.walk.half_extent_cm());
            if self.overlaps_animal(None, species.body(position, Facing::North)) {
                continue;
            }
            // Capacity or placement failures retry on a later tick.
            let Ok(handle) = self.spawn(
                EntityKind::Fauna(FaunaMember { territory, slot }),
                position,
                &species.key,
                species.walk,
                species.max_hp,
            ) else {
                return;
            };
            let state = &mut self.territories[territory];
            let population = &mut state.populations[member.population];
            population.since_elite = if elite {
                0
            } else {
                population.since_elite.saturating_add(1)
            };
            if !initial {
                state.next_spawn = after(tick, state.spawn_interval).unwrap_or(tick);
            }
            let member = &mut state.members[slot];
            member.handle = Some(handle);
            member.elite = elite;
            member.respawn_at = None;
            member.plan = Plan::Graze;
            self.graze(territory, slot, tick);
            return;
        }
    }
}

/// The eight-way heading closest to a displacement (C007 facing order).
fn facing_toward(from: Position, to: Position) -> Option<Facing> {
    let dx = i64::from(to.x_cm) - i64::from(from.x_cm);
    let dz = i64::from(to.z_cm) - i64::from(from.z_cm);
    if dx == 0 && dz == 0 {
        return None;
    }
    // Snap to the nearest octant using the tangent of 22.5 degrees (~ 5/12).
    let (ax, az) = (dx.abs(), dz.abs());
    let x = if ax * 12 >= az * 5 { dx.signum() } else { 0 };
    let z = if az * 12 >= ax * 5 { dz.signum() } else { 0 };
    Facing::from_displacement(x, z)
}

fn facing_vector(facing: Facing) -> (i8, i8) {
    match facing {
        Facing::North => (0, 1),
        Facing::NorthEast => (1, 1),
        Facing::East => (1, 0),
        Facing::SouthEast => (1, -1),
        Facing::South => (0, -1),
        Facing::SouthWest => (-1, -1),
        Facing::West => (-1, 0),
        Facing::NorthWest => (-1, 1),
    }
}
