//! Scheduled perception, pursuit, return, and creature lifetime boundaries.

use crate::{
    EntityHandle, Facing, MovePose, Position, Tick,
    combat::{Vitals, after, elapsed},
    content::CreatureTuning,
    movement::steer_to,
    spatial::in_radius,
};

use super::RegionState;
use crate::entity::Entity;

/// A bounded report from the single authored encounter slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EncounterEvent {
    ReturnObstructedReset,
    ReturnInvalidHome,
    ReturnCounterExhausted,
    SpawnCapacity,
    SpawnOccupied,
    SpawnInvalidHome,
    SpawnCounterExhausted,
    SpawnInvariant,
}

impl EncounterEvent {
    pub const COUNT: usize = Self::SpawnInvariant as usize + 1;
}

#[derive(Clone, Copy)]
pub(crate) struct Encounter {
    pub home: Position,
    tuning: CreatureTuning,
    pub creature: Option<EntityHandle>,
    mode: Mode,
    planned: Tick,
    progressed: Tick,
    respawn: Option<Tick>,
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
enum Mode {
    Idle,
    Pursuing { focus: EntityHandle, aim: Position },
    Returning,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EncounterImage {
    creature: Option<EntityHandle>,
    mode: Mode,
    planned: Tick,
    progressed: Tick,
    respawn: Option<Tick>,
}

impl Encounter {
    pub(super) fn checkpoint(self) -> EncounterImage {
        EncounterImage {
            creature: self.creature,
            mode: self.mode,
            planned: self.planned,
            progressed: self.progressed,
            respawn: self.respawn,
        }
    }

    pub(super) fn restore(&mut self, image: EncounterImage) {
        self.creature = image.creature;
        self.mode = image.mode;
        self.planned = image.planned;
        self.progressed = image.progressed;
        self.respawn = image.respawn;
    }

    pub fn new(home: Position, tuning: CreatureTuning, tick: Tick) -> Self {
        Self {
            home,
            tuning,
            creature: None,
            mode: Mode::Idle,
            planned: tick,
            progressed: tick,
            respawn: None,
        }
    }

    pub fn contains(self, pose: Position) -> bool {
        let half = i64::from(self.tuning.habitat_half_extent_cm);
        (i64::from(pose.x_cm) - i64::from(self.home.x_cm)).abs() <= half
            && (i64::from(pose.z_cm) - i64::from(self.home.z_cm)).abs() <= half
    }

    pub fn focus(self) -> Option<EntityHandle> {
        match self.mode {
            Mode::Pursuing { focus, .. } => Some(focus),
            _ => None,
        }
    }

    pub fn spawned(&mut self, handle: EntityHandle, tick: Tick) {
        self.creature = Some(handle);
        self.reset(tick);
        self.respawn = None;
    }

    pub fn engage(&mut self, target: EntityHandle, aim: Position, tick: Tick) {
        if matches!(self.mode, Mode::Idle) {
            self.mode = Mode::Pursuing { focus: target, aim };
            self.planned = tick;
            self.progressed = tick;
        }
    }

    fn reset(&mut self, tick: Tick) {
        self.mode = Mode::Idle;
        self.planned = tick;
        self.progressed = tick;
    }

    pub fn defeated(&mut self, tick: Tick) {
        self.creature = None;
        self.respawn = after(tick, self.tuning.respawn_ticks);
        self.reset(tick);
    }

    pub fn returning(&mut self, tick: Tick) {
        if !matches!(self.mode, Mode::Returning) {
            self.mode = Mode::Returning;
            self.progressed = tick;
        }
    }
}

pub(super) fn squared_distance(from: Position, to: Position) -> i128 {
    let dx = i128::from(to.x_cm) - i128::from(from.x_cm);
    let dz = i128::from(to.z_cm) - i128::from(from.z_cm);
    dx * dx + dz * dz
}

fn face(pose: MovePose, target: Position) -> MovePose {
    MovePose {
        facing: Facing::from_displacement(
            i64::from(target.x_cm) - i64::from(pose.position.x_cm),
            i64::from(target.z_cm) - i64::from(pose.position.z_cm),
        )
        .unwrap_or(pose.facing),
        ..pose
    }
}

impl RegionState {
    pub(crate) fn creature_respawn_due(&self) -> Option<Tick> {
        let encounter = self.encounter?;
        encounter
            .respawn
            .filter(|due| encounter.creature.is_none() && self.tick >= *due)
    }

    pub(crate) fn disable_creature_respawn(&mut self) {
        if let Some(encounter) = self.encounter.as_mut() {
            encounter.respawn = None;
        }
    }

    pub(super) fn creature_threat(&self, recipient: EntityHandle) -> Option<EntityHandle> {
        let encounter = self.encounter?;
        (encounter.focus() == Some(recipient))
            .then_some(encounter.creature)
            .flatten()
    }

    pub(super) fn encounter_target(
        &self,
        encounter: Encounter,
        target: EntityHandle,
        tick: Tick,
    ) -> Option<Position> {
        let entity = self.entity(target).ok()?;
        let character = entity.character().ok()?;
        (entity.vitals.hp > 0
            && !character.passage_fenced
            && encounter.contains(entity.pose.position)
            && (character.lease.is_some()
                || (!character.retention_expired && tick < entity.vitals.locked_until)))
            .then_some(entity.pose.position)
    }

    fn perceive(&self, encounter: Encounter, center: Position) -> Option<(EntityHandle, Position)> {
        self.spatial
            .nearby(center, encounter.tuning.perception_cm)
            .filter_map(|handle| {
                let candidate = self.entity(handle).ok()?;
                let character = candidate.character().ok()?;
                let position = candidate.pose.position;
                (character.lease.is_some()
                    && candidate.vitals.hp > 0
                    && !character.passage_fenced
                    && encounter.contains(position)
                    && in_radius(center, position, encounter.tuning.perception_cm))
                .then_some((handle, position))
            })
            .min_by_key(|&(handle, position)| (squared_distance(center, position), handle))
    }

    pub(super) fn advance_creature(&mut self, tick: Tick) -> Option<EncounterEvent> {
        let mut encounter = self.encounter?;
        let handle = encounter.creature?;
        let creature = self.entity(handle).ok()?;
        let initial_pose = creature.pose;
        let profile = creature.profile;
        let creature_extent = profile.half_extent_cm();

        // One authored encounter occupies one noncritical decision slot.
        if matches!(encounter.mode, Mode::Idle)
            && elapsed(tick, encounter.planned, encounter.tuning.idle_period_ticks)
        {
            encounter.planned = tick;
            if let Some((focus, position)) = self.perceive(encounter, initial_pose.position) {
                encounter.engage(focus, position, tick);
            }
        }
        let mut pose = initial_pose;
        if let Mode::Pursuing { focus, aim } = encounter.mode {
            if let Some(target) = self.encounter_target(encounter, focus, tick) {
                let focus_extent = self.extent(focus);
                if self.contact_at(initial_pose.position, creature_extent, target, focus_extent)
                    || self.contact_reach(handle, initial_pose, focus, self.attack.range_cm)
                {
                    pose = face(initial_pose, target);
                    encounter.progressed = tick;
                } else {
                    let mut aim = aim;
                    if elapsed(
                        tick,
                        encounter.planned,
                        encounter.tuning.pursuit_period_ticks,
                    ) {
                        aim = target;
                        encounter.mode = Mode::Pursuing { focus, aim };
                        encounter.planned = tick;
                    }
                    if !elapsed(
                        tick,
                        encounter.planned,
                        encounter.tuning.max_steering_age_ticks,
                    ) {
                        pose = steer_to(&self.definition, initial_pose, profile, aim);
                    }
                    if pose.position != initial_pose.position {
                        encounter.progressed = tick;
                    } else if elapsed(tick, encounter.progressed, encounter.tuning.stall_ticks) {
                        encounter.returning(tick);
                    }
                }
            } else {
                encounter.returning(tick);
            }
        }
        if matches!(encounter.mode, Mode::Returning) {
            pose = steer_to(&self.definition, initial_pose, profile, encounter.home);
            if pose.position == encounter.home {
                self.restore_creature_vitals(handle);
                encounter.reset(tick);
            } else if pose.position != initial_pose.position {
                encounter.progressed = tick;
            } else if elapsed(tick, encounter.progressed, encounter.tuning.stall_ticks) {
                let event = self.reset_stalled_creature(&mut encounter, handle, tick);
                self.encounter = Some(encounter);
                return event;
            }
        }
        let returning = matches!(encounter.mode, Mode::Returning);
        if let Ok(creature) = self.entity_mut(handle) {
            creature.pose = pose;
            creature.vitals.returning = returning;
            self.spatial
                .update(handle, initial_pose.position, pose.position);
        }
        self.encounter = Some(encounter);
        None
    }

    pub(super) fn extent(&self, handle: EntityHandle) -> i32 {
        self.entity(handle)
            .map_or(0, |entity| entity.profile.half_extent_cm())
    }

    fn restore_creature_vitals(&mut self, handle: EntityHandle) {
        if let Ok(creature) = self.entity_mut(handle) {
            creature.vitals = Vitals::new(creature.vitals.max_hp);
        }
    }

    fn reset_stalled_creature(
        &mut self,
        encounter: &mut Encounter,
        handle: EntityHandle,
        tick: Tick,
    ) -> Option<EncounterEvent> {
        let creature = self.entity(handle).ok()?;
        let initial_pose = creature.pose;
        let placement_valid = self
            .definition
            .is_walkable(encounter.home, creature.profile.half_extent_cm());
        let fault = match (placement_valid, handle.generation.checked_next()) {
            (true, Some(generation)) => {
                let replacement = EntityHandle {
                    generation,
                    ..handle
                };
                let creature = self.entity_mut(handle).ok()?;
                creature.handle = replacement;
                creature.pose = MovePose {
                    position: encounter.home,
                    facing: Facing::North,
                };
                creature.vitals = Vitals::new(creature.vitals.max_hp);
                self.spatial.remove(handle, initial_pose.position);
                self.spatial.insert(replacement, encounter.home);
                self.clear_threats(handle);
                encounter.spawned(replacement, tick);
                return Some(EncounterEvent::ReturnObstructedReset);
            }
            (false, _) => EncounterEvent::ReturnInvalidHome,
            (true, None) => EncounterEvent::ReturnCounterExhausted,
        };
        let _ = self.despawn(handle);
        encounter.creature = None;
        encounter.respawn = None;
        Some(fault)
    }

    /// C012-I01 with ADR-0024 and ADR-0028: edge-to-edge distance plus clear
    /// line of sight at any melee or ranged weapon reach.
    pub(super) fn in_reach(&self, from: &Entity, to: &Entity, range_cm: i32) -> bool {
        if self.contact_reach(from.handle, from.pose, to.handle, range_cm) {
            return true;
        }
        if let Some(body) = self.colossal_body(to.handle) {
            let (center, radius) = body.nearest_spine(from.pose.position);
            return self.in_reach_at(
                from.pose.position,
                from.profile.half_extent_cm(),
                center,
                radius,
                range_cm,
            );
        }
        self.in_reach_at(
            from.pose.position,
            from.profile.half_extent_cm(),
            to.pose.position,
            to.profile.half_extent_cm(),
            range_cm,
        )
    }

    pub(super) fn contact_at(
        &self,
        from: Position,
        from_extent_cm: i32,
        to: Position,
        to_extent_cm: i32,
    ) -> bool {
        self.in_reach_at(from, from_extent_cm, to, to_extent_cm, self.attack.range_cm)
    }

    pub(super) fn in_reach_at(
        &self,
        from: Position,
        from_extent_cm: i32,
        to: Position,
        to_extent_cm: i32,
        range_cm: i32,
    ) -> bool {
        let reach = range_cm
            .saturating_add(from_extent_cm)
            .saturating_add(to_extent_cm);
        in_radius(from, to, reach) && self.definition.clear_attack_line(from, to)
    }
}
