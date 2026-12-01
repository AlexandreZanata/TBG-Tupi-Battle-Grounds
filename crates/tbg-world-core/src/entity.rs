//! Resident entities, server-owned control leases and read-only public views.

use crate::combat::{EntityAction, Vitals};
use crate::content::{ContentId, DefinitionKind};

use crate::{
    CharacterId, CharacterRevision, ClientSeq, Direction, EntityHandle, EntityLife, MovePose,
    MoveProfile, RegionRunId, SessionGeneration, SpawnOrdinal, Tick, WorldError, WorldId,
};

/// The durable actor and generation authenticated for one connection.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SessionBinding {
    world: WorldId,
    character: CharacterId,
    generation: SessionGeneration,
}

impl SessionBinding {
    pub const fn world(self) -> WorldId {
        self.world
    }

    pub const fn character(self) -> CharacterId {
        self.character
    }

    pub const fn generation(self) -> SessionGeneration {
        self.generation
    }
}

/// The currently authorized entity and region run for a connection.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ControlLease {
    entity: EntityHandle,
    binding: SessionBinding,
    run: RegionRunId,
}

impl ControlLease {
    pub(crate) fn new(
        entity: EntityHandle,
        character: CharacterId,
        generation: SessionGeneration,
        run: RegionRunId,
    ) -> Self {
        Self {
            entity,
            binding: SessionBinding {
                world: entity.world,
                character,
                generation,
            },
            run,
        }
    }

    pub const fn binding(self) -> SessionBinding {
        self.binding
    }

    pub const fn entity(self) -> EntityHandle {
        self.entity
    }

    pub const fn character(self) -> CharacterId {
        self.binding.character()
    }

    pub const fn generation(self) -> SessionGeneration {
        self.binding.generation()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CreatureLifetime {
    pub region_run: RegionRunId,
    pub ordinal: SpawnOrdinal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EntityView<'a> {
    pub handle: EntityHandle,
    pub content: ContentId<'a>,
    pub pose: MovePose,
    pub hp: u16,
    pub max_hp: u16,
    pub life: EntityLife,
    /// A character's experience (ADR-0024); zero for creatures.
    pub experience: u32,
    /// The visible action at the projected tick (ADR-0025).
    pub action: EntityAction,
}

pub(crate) enum EntityKind {
    Character(Character),
    Creature(CreatureLifetime),
    Fauna(FaunaMember),
}

/// A farm creature: its territory and its slot there (ADR-0024, ADR-0025).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FaunaMember {
    pub(crate) territory: usize,
    pub(crate) slot: usize,
}

pub(crate) struct Character {
    pub(crate) id: CharacterId,
    pub(crate) revision: CharacterRevision,
    pub(crate) held_direction: Direction,
    pub(crate) lease: Option<ControlLease>,
    pub(crate) latest_enqueued: Option<ClientSeq>,
    pub(crate) passage_fenced: bool,
    pub(crate) retention_expired: bool,
    pub(crate) experience: u32,
}

impl Character {
    pub(crate) fn new(id: CharacterId, revision: CharacterRevision) -> Self {
        Self {
            id,
            revision,
            held_direction: Direction::NEUTRAL,
            lease: None,
            latest_enqueued: None,
            passage_fenced: false,
            retention_expired: false,
            experience: 0,
        }
    }

    pub(crate) fn replace_control(&mut self, lease: Option<ControlLease>) {
        self.lease = lease;
        self.retention_expired = false;
        self.held_direction = Direction::NEUTRAL;
        self.latest_enqueued = None;
    }

    pub(crate) fn verify(&self, lease: ControlLease) -> Result<(), WorldError> {
        if self.lease == Some(lease) {
            Ok(())
        } else {
            Err(WorldError::StaleLease)
        }
    }
}

pub(crate) struct Entity {
    pub(crate) handle: EntityHandle,
    pub(crate) kind: EntityKind,
    pub(crate) pose: MovePose,
    pub(crate) content_key: String,
    pub(crate) profile: MoveProfile,
    pub(crate) vitals: Vitals,
    pub(crate) action: EntityAction,
    pub(crate) action_until: Tick,
}

impl Entity {
    pub(crate) fn character(&self) -> Result<&Character, WorldError> {
        match &self.kind {
            EntityKind::Character(character) => Ok(character),
            EntityKind::Creature(_) | EntityKind::Fauna(_) => Err(WorldError::NotCharacter),
        }
    }

    pub(crate) fn character_mut(&mut self) -> Result<&mut Character, WorldError> {
        match &mut self.kind {
            EntityKind::Character(character) => Ok(character),
            EntityKind::Creature(_) | EntityKind::Fauna(_) => Err(WorldError::NotCharacter),
        }
    }

    pub(crate) fn fauna_member(&self) -> Option<FaunaMember> {
        match self.kind {
            EntityKind::Fauna(member) => Some(member),
            _ => None,
        }
    }

    /// Creatures, farm or not, keep their bodies apart (ADR-0025).
    pub(crate) fn is_animal(&self) -> bool {
        matches!(self.kind, EntityKind::Creature(_) | EntityKind::Fauna(_))
    }

    pub(crate) fn view(&self, tick: Tick) -> EntityView<'_> {
        EntityView {
            handle: self.handle,
            content: ContentId {
                kind: match self.kind {
                    EntityKind::Character(_) => DefinitionKind::Mount,
                    EntityKind::Creature(_) | EntityKind::Fauna(_) => DefinitionKind::Creature,
                },
                key: &self.content_key,
            },
            pose: self.pose,
            hp: self.vitals.hp,
            max_hp: self.vitals.max_hp,
            life: self.vitals.life(),
            experience: self.character().map_or(0, |character| character.experience),
            action: if tick < self.action_until {
                self.action
            } else {
                EntityAction::None
            },
        }
    }
}
