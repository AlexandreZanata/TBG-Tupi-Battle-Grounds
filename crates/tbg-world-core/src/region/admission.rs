//! Region character reservations, spawning, despawning, control leases, and rehydration.

use crate::combat::Vitals;
use crate::entity::{Character, Entity, EntityKind};
use crate::{
    CharacterId, CharacterRevision, ControlLease, CreatureLifetime, EntityGeneration, EntityHandle,
    Facing, MovePose, MoveProfile, Position, SessionGeneration, Tick, WorldError,
};

use super::{
    CharacterReservation, MAX_CHARACTERS_PER_REGION, MAX_ENTITIES_PER_REGION, RegionState,
};

impl RegionState {
    pub(super) fn check_entity_capacity(&self) -> Result<(), WorldError> {
        if self.entities.len() + self.reservations.len() >= MAX_ENTITIES_PER_REGION {
            return Err(WorldError::EntityCapacity);
        }
        Ok(())
    }

    pub(crate) fn reserve_character(
        &mut self,
        character: CharacterId,
    ) -> Result<CharacterReservation, WorldError> {
        if self.characters.contains_key(&character) || self.reservations.contains(&character) {
            return Err(WorldError::DuplicateCharacter);
        }
        self.check_character_capacity()?;
        self.check_entity_capacity()?;
        self.reservations.insert(character);
        Ok(CharacterReservation {
            world: self.world,
            region: self.id,
            run: self.run,
            character,
        })
    }

    pub(crate) fn release_reservation(
        &mut self,
        reservation: CharacterReservation,
    ) -> Result<(), WorldError> {
        self.check_reservation(&reservation)?;
        self.reservations.remove(&reservation.character);
        Ok(())
    }

    pub(super) fn check_reservation(
        &self,
        reservation: &CharacterReservation,
    ) -> Result<(), WorldError> {
        if reservation.world == self.world
            && reservation.region == self.id
            && reservation.run == self.run
            && self.reservations.contains(&reservation.character)
        {
            Ok(())
        } else {
            Err(WorldError::InvalidReservation)
        }
    }

    fn check_character_capacity(&self) -> Result<(), WorldError> {
        if self.characters.len() + self.reservations.len() >= MAX_CHARACTERS_PER_REGION {
            return Err(WorldError::CharacterCapacity);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn_character(
        &mut self,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
        content_key: &str,
        profile: MoveProfile,
        max_hp: u16,
        experience: u32,
    ) -> Result<EntityHandle, WorldError> {
        if self.characters.contains_key(&character) || self.reservations.contains(&character) {
            return Err(WorldError::DuplicateCharacter);
        }
        self.check_character_capacity()?;
        let mut actor = Character::new(character, revision);
        actor.carried_weapons &= self.catalog_weapon_mask();
        actor.experience = experience;
        // ADR-0070: nobody wakes up on the arena field.
        let position = self.arena_safe_arrival(position);
        let handle = self.spawn(
            EntityKind::Character(actor),
            position,
            content_key,
            profile,
            max_hp,
        )?;
        self.characters.insert(character, handle);
        self.evolve_characters();
        Ok(handle)
    }

    /// ADR-0031. Restore what a character's other mounts earned before this
    /// lifetime. Keys the catalog no longer offers stay in storage untouched.
    pub(crate) fn stable_experience(
        &mut self,
        handle: EntityHandle,
        stabled: &[(String, u32)],
    ) -> Result<(), WorldError> {
        let known: Vec<&(String, u32)> = stabled
            .iter()
            .filter(|(key, _)| self.is_stable_mount(key))
            .collect();
        let actor = self.entity_mut(handle)?.character_mut()?;
        for (key, experience) in known {
            if *key != actor.mount_key {
                actor.stabled_experience.insert(key.clone(), *experience);
            }
        }
        Ok(())
    }

    /// A mount a character may select: the starter line or a Casa da Montaria entry.
    pub(crate) fn is_stable_mount(&self, key: &str) -> bool {
        self.forms.first().is_some_and(|base| base.key == key)
            || self.stable_mounts.iter().any(|entry| entry.key == key)
    }

    pub(crate) fn spawn_creature(
        &mut self,
        position: Position,
        content_key: &str,
        profile: MoveProfile,
        max_hp: u16,
    ) -> Result<EntityHandle, WorldError> {
        if self.creature_handle().is_some() {
            return Err(WorldError::CreatureOccupied);
        }
        let ordinal = self.next_spawn.ok_or(WorldError::CounterExhausted)?;
        i64::try_from(ordinal.get()).map_err(|_| WorldError::CounterExhausted)?;
        let lifetime = CreatureLifetime {
            region_run: self.run,
            ordinal,
        };
        let handle = self.spawn(
            EntityKind::Creature(lifetime),
            position,
            content_key,
            profile,
            max_hp,
        )?;
        self.next_spawn = ordinal.checked_next();
        if let Some(encounter) = self.encounter.as_mut() {
            encounter.spawned(handle, self.tick);
        }
        Ok(handle)
    }

    pub(super) fn spawn(
        &mut self,
        kind: EntityKind,
        position: Position,
        content_key: &str,
        profile: MoveProfile,
        max_hp: u16,
    ) -> Result<EntityHandle, WorldError> {
        self.check_entity_capacity()?;
        if !self
            .definition
            .is_walkable(position, profile.half_extent_cm())
        {
            return Err(WorldError::InvalidPosition);
        }
        let handle = self.allocate_handle()?;
        self.spatial.insert(handle, position);
        self.entities.insert(
            handle.id,
            Entity {
                handle,
                kind,
                pose: MovePose {
                    position,
                    facing: Facing::North,
                },
                content_key: content_key.to_owned(),
                profile,
                vitals: Vitals::new(max_hp),
                action: crate::EntityAction::None,
                action_until: Tick::ZERO,
                reload_until: Tick::ZERO,
                action_seq: 0,
                level: 0,
            },
        );
        Ok(handle)
    }

    pub(super) fn allocate_handle(&mut self) -> Result<EntityHandle, WorldError> {
        let (id, generation) = if let Some(reusable) = self.reusable_generations.pop_first() {
            reusable
        } else {
            let id = self.next_entity.ok_or(WorldError::CounterExhausted)?;
            self.next_entity = id.checked_next();
            (id, EntityGeneration::FIRST)
        };
        Ok(EntityHandle {
            world: self.world,
            region: self.id,
            id,
            generation,
        })
    }

    pub(crate) fn despawn(&mut self, handle: EntityHandle) -> Result<(), WorldError> {
        self.remove_entity(handle).map(drop)
    }

    pub(super) fn remove_entity(&mut self, handle: EntityHandle) -> Result<Entity, WorldError> {
        let entity = self.entity(handle)?;
        let character = entity.character().ok().map(|actor| actor.id);
        // A rider's parked mount leaves with it (ADR-0027).
        if let Some(mount) = entity
            .character()
            .ok()
            .and_then(|actor| actor.riding.parked())
        {
            let _ = self.despawn(mount);
        }
        let entity = self.entity(handle)?;
        self.spatial.remove(handle, entity.pose.position);
        let removed = self
            .entities
            .remove(&handle.id)
            .ok_or(WorldError::StaleEntity)?;
        if let Some(character) = character {
            self.characters.remove(&character);
        }
        self.clear_threats(handle);
        if let Some(generation) = handle.generation.checked_next() {
            self.reusable_generations.insert(handle.id, generation);
        }
        Ok(removed)
    }

    pub(super) fn clear_threats(&mut self, handle: EntityHandle) {
        self.threats.remove(&handle);
        self.threats.retain(|_, threats| {
            threats.retain(|threat| *threat != handle);
            !threats.is_empty()
        });
    }

    pub(crate) fn rehydrate_character(
        &mut self,
        handle: EntityHandle,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<EntityHandle, WorldError> {
        let entity = self.entity(handle)?;
        let actor = entity.character()?;
        if actor.id != character {
            return Err(WorldError::StaleEntity);
        }
        if actor.lease.is_some() {
            return Err(WorldError::StaleLease);
        }
        if revision < actor.revision {
            return Err(WorldError::StaleRevision);
        }
        if !self
            .definition
            .is_walkable(position, entity.profile.half_extent_cm())
        {
            return Err(WorldError::InvalidPosition);
        }
        let replacement = EntityHandle {
            generation: handle
                .generation
                .checked_next()
                .ok_or(WorldError::CounterExhausted)?,
            ..handle
        };
        let from = entity.pose.position;
        let mut renewed = Character::new(character, revision);
        renewed.inherit_loadout(actor);
        let entity = self.entity_mut(handle)?;
        // C018-I02/I03. Replace the old public lifetime only once every
        // rehydration precondition is known to hold.
        entity.handle = replacement;
        entity.kind = EntityKind::Character(renewed);
        entity.pose = MovePose {
            position,
            facing: Facing::North,
        };
        self.spatial.remove(handle, from);
        self.spatial.insert(replacement, position);
        self.characters.insert(character, replacement);
        self.clear_threats(handle);
        Ok(replacement)
    }

    pub(crate) fn attach(
        &mut self,
        handle: EntityHandle,
        generation: SessionGeneration,
    ) -> Result<ControlLease, WorldError> {
        let run = self.run;
        let actor = self.entity_mut(handle)?.character_mut()?;
        let lease = ControlLease::new(handle, actor.id, generation, run);
        actor.replace_control(Some(lease));
        Ok(lease)
    }

    pub(crate) fn detach(&mut self, lease: ControlLease) -> Result<(), WorldError> {
        let actor = self.current_actor(lease)?;
        actor.replace_control(None);
        Ok(())
    }

    pub(crate) fn confirm_checkpoint(
        &mut self,
        handle: EntityHandle,
        character: CharacterId,
        expected: CharacterRevision,
        committed: CharacterRevision,
    ) -> Result<(), WorldError> {
        let actor = self.entity_mut(handle)?.character_mut()?;
        if actor.id != character {
            return Err(WorldError::StaleEntity);
        }
        if actor.revision != expected || expected.checked_next() != Some(committed) {
            return Err(WorldError::StaleRevision);
        }
        actor.revision = committed;
        Ok(())
    }
}
