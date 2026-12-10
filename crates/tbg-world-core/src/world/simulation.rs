//! World input routing, cross-region passage transfers, and fixed-step ticking.

use crate::region::{LoadoutCommand, RideCommand};
use crate::{
    AttackCandidate, AttackKind, CharacterReservation, CharacterRevision, ClientSeq, CombatAction,
    ControlLease, DefeatEvent, Direction, EncounterEvent, EntityHandle, IngressOrder, PassageEntry,
    Position, RegionId, RegionState, StepResult, Tick,
};

use super::{PassageDestination, WorldError, WorldState};

impl WorldState {
    /// Recheck a previous completed movement step before assigning destination authority.
    pub fn passage_destination(
        &self,
        entry: PassageEntry,
    ) -> Result<PassageDestination, WorldError> {
        let handle = entry.lease.entity();
        if handle.world != self.id {
            return Err(WorldError::WrongRegion);
        }
        let source = self
            .region(handle.region)
            .ok_or(WorldError::UnknownRegion)?;
        let (passage, entity) = source.passage_for(entry)?;
        let at = entity.pose.position;
        let destination = self
            .regions()
            .find(|region| region.definition().key() == passage.destination_region())
            .ok_or(WorldError::InvalidPassage)?;
        let dest = destination.definition();
        let (position, extent) = if source.definition().road_seam_goal(passage).is_some() {
            let from = source.definition().world_origin();
            let to = dest.world_origin();
            let local = |value: i32, from: i32, to: i32| {
                i32::try_from(i64::from(value) + i64::from(from) - i64::from(to))
                    .map_err(|_| WorldError::InvalidPosition)
            };
            let point = Position::new(
                local(at.x_cm, from.x_cm, to.x_cm)?,
                local(at.z_cm, from.z_cm, to.z_cm)?,
            );
            (point, entity.profile.half_extent_cm())
        } else {
            let extent = self.mount.movement.half_extent_cm();
            let pad = dest
                .spawn_pad_bounds(passage.destination_pad())
                .ok_or(WorldError::InvalidPosition)?;
            (passage.arrival(at, pad, extent), extent)
        };
        if !dest.is_walkable(position, extent) {
            return Err(WorldError::InvalidPosition);
        }
        Ok(PassageDestination {
            region: destination.id(),
            position,
        })
    }

    /// The authoritative passage key for a candidate before the source is fenced.
    pub fn passage_key(&self, entry: PassageEntry) -> Option<&str> {
        let region = self.region(entry.lease.entity().region)?;
        region
            .passage_for(entry)
            .ok()
            .map(|(passage, _)| passage.key())
    }

    pub fn fence_passage(&mut self, entry: PassageEntry) -> Result<(), WorldError> {
        self.owning_region(entry.lease.entity())?
            .fence_passage(entry)
    }

    pub fn resume_passage(&mut self, source: EntityHandle) -> Result<(), WorldError> {
        self.owning_region(source)?.resume_passage(source)
    }

    /// Call after the matching PostgreSQL transfer commits. The destination
    /// reservation is returned when the authoritative view cannot be materialized.
    pub fn move_reserved_character(
        &mut self,
        source: EntityHandle,
        reservation: CharacterReservation,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<(EntityHandle, Option<ControlLease>), (WorldError, CharacterReservation)> {
        if source.world != self.id || source.region == reservation.region {
            return Err((WorldError::WrongRegion, reservation));
        }
        // Hold both region owners exclusively for one synchronous mutation.
        let Some(mut destination) = self.regions.remove(&reservation.region) else {
            return Err((WorldError::UnknownRegion, reservation));
        };
        let result = self
            .regions
            .get_mut(&source.region)
            .ok_or(WorldError::UnknownRegion)
            .and_then(|owner| {
                owner.transfer_to(&mut destination, source, &reservation, revision, position)
            });
        self.regions.insert(destination.id(), destination);
        result.map_err(|error| (error, reservation))
    }

    /// Queue a held direction at a walking pace.
    pub fn enqueue_movement(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        direction: Direction,
    ) -> Result<IngressOrder, WorldError> {
        self.enqueue_paced_movement(lease, client_seq, direction, crate::Pace::Walk)
    }

    /// ADR-0062: queue a held direction and the pace asked for it.
    pub fn enqueue_paced_movement(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        direction: Direction,
        pace: crate::Pace,
    ) -> Result<IngressOrder, WorldError> {
        self.owning_region(lease.entity())?
            .enqueue_movement(lease, client_seq, direction, pace)
    }

    /// ADR-0027: queue a mount or dismount request in movement order.
    pub fn enqueue_ride(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        command: RideCommand,
    ) -> Result<IngressOrder, WorldError> {
        self.owning_region(lease.entity())?
            .enqueue_ride(lease, client_seq, command)
    }

    /// ADR-0030: queue a Hunter's Bag weapon switch or Casa da Montaria mount swap.
    pub fn enqueue_loadout(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        command: LoadoutCommand,
    ) -> Result<IngressOrder, WorldError> {
        self.owning_region(lease.entity())?
            .enqueue_loadout(lease, client_seq, command)
    }

    pub fn step(&mut self, region: RegionId, tick: Tick) -> Result<StepResult, WorldError> {
        self.step_with_attacks(region, tick, &[], &mut |_| false)
    }

    pub fn step_with_attacks(
        &mut self,
        region: RegionId,
        tick: Tick,
        attacks: &[AttackCandidate],
        reserve: &mut dyn FnMut(DefeatEvent) -> bool,
    ) -> Result<StepResult, WorldError> {
        let actions: Vec<CombatAction> = attacks
            .iter()
            .copied()
            .map(|candidate| CombatAction {
                candidate,
                kind: AttackKind::Melee,
            })
            .collect();
        self.step_with_combat(region, tick, &actions, reserve)
    }

    /// Resolve ordered melee strikes and ranged weapon shots on one region tick (ADR-0028).
    pub fn step_with_combat(
        &mut self,
        region: RegionId,
        tick: Tick,
        actions: &[CombatAction],
        reserve: &mut dyn FnMut(DefeatEvent) -> bool,
    ) -> Result<StepResult, WorldError> {
        let mut result = self.step_with_hunting(region, tick, actions, &mut |event| {
            !event.encounter || reserve(event)
        })?;
        result.defeats.retain(|event| event.encounter);
        Ok(result)
    }

    /// Include physical hunting drops in the same lethal-strike admission decision.
    pub fn step_with_hunting(
        &mut self,
        region: RegionId,
        tick: Tick,
        actions: &[CombatAction],
        reserve: &mut dyn FnMut(DefeatEvent) -> bool,
    ) -> Result<StepResult, WorldError> {
        let mut result = self
            .regions
            .get_mut(&region)
            .ok_or(WorldError::UnknownRegion)?
            .step(tick, actions, reserve)?;
        if region == self.creature_region
            && let Some(due) = self
                .region(region)
                .and_then(RegionState::creature_respawn_due)
            && let Err(error) = self.spawn_creature()
        {
            let (event, pending) = self.creature_spawn_failure(region, error);
            result.encounter_event = Some(event);
            if pending {
                result.oldest_spawn_due_ticks = tick.get().saturating_sub(due.get());
            }
        }
        Ok(result)
    }

    fn creature_spawn_failure(
        &mut self,
        region: RegionId,
        error: WorldError,
    ) -> (EncounterEvent, bool) {
        let event = match error {
            WorldError::EntityCapacity => return (EncounterEvent::SpawnCapacity, true),
            WorldError::CreatureOccupied => return (EncounterEvent::SpawnOccupied, true),
            WorldError::InvalidPosition => EncounterEvent::SpawnInvalidHome,
            WorldError::CounterExhausted => EncounterEvent::SpawnCounterExhausted,
            _ => EncounterEvent::SpawnInvariant,
        };
        if let Some(owner) = self.regions.get_mut(&region) {
            owner.disable_creature_respawn();
        }
        (event, false)
    }
}
