//! Character combat retention queries and respawn resets inside a region (`C012`).

use crate::{
    CharacterId, CharacterRevision, ControlLease, EntityAction, EntityHandle, Facing, MovePose,
    Position, Tick, WorldError, combat::Vitals,
};

use super::RegionState;

impl RegionState {
    pub fn retained_combat(&self, handle: EntityHandle) -> bool {
        self.entity(handle).is_ok_and(|entity| {
            entity.character().is_ok_and(|character| {
                character.lease.is_none()
                    && !character.retention_expired
                    && entity.vitals.hp > 0
                    && self.tick < entity.vitals.locked_until
            })
        })
    }

    pub(crate) fn expire_detached_combat(
        &mut self,
        handle: EntityHandle,
    ) -> Result<(), WorldError> {
        let character = self.entity_mut(handle)?.character_mut()?;
        if character.lease.is_none() {
            character.retention_expired = true;
        }
        Ok(())
    }

    pub fn respawn_plan(&self, handle: EntityHandle) -> Option<(CharacterRevision, Position)> {
        let entity = self.entity(handle).ok()?;
        let character = entity.character().ok()?;
        let pad = self.definition.default_spawn_position();
        (entity.vitals.hp == 0
            && entity.vitals.respawn_at.is_some_and(|due| self.tick >= due)
            && self
                .definition
                .is_walkable(pad, entity.profile.half_extent_cm()))
        .then_some((character.revision, pad))
    }

    pub(crate) fn respawn_character(
        &mut self,
        handle: EntityHandle,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<(EntityHandle, Option<ControlLease>), WorldError> {
        let Some((expected, pad)) = self.respawn_plan(handle) else {
            return Err(WorldError::InvalidPosition);
        };
        if position != pad || expected.checked_next() != Some(revision) {
            return Err(WorldError::StaleRevision);
        }
        let replacement = EntityHandle {
            generation: handle
                .generation
                .checked_next()
                .ok_or(WorldError::CounterExhausted)?,
            ..handle
        };
        let run = self.run;
        let entity = self.entity_mut(handle)?;
        let from = entity.pose.position;
        let actor = entity.character_mut()?;
        if actor.id != character {
            return Err(WorldError::StaleEntity);
        }
        let lease = actor
            .lease
            .map(|old| ControlLease::new(replacement, character, old.generation(), run));
        actor.revision = revision;
        actor.replace_control(lease);
        entity.handle = replacement;
        entity.pose = MovePose {
            position,
            facing: Facing::North,
        };
        entity.vitals = Vitals::new(entity.vitals.max_hp);
        entity.action = EntityAction::None;
        entity.action_until = Tick::ZERO;
        entity.reload_until = Tick::ZERO;
        self.spatial.remove(handle, from);
        self.spatial.insert(replacement, position);
        self.characters.insert(character, replacement);
        self.clear_threats(handle);
        self.remount(replacement);
        Ok((replacement, lease))
    }
}
