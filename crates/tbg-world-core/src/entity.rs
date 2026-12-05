//! Resident entities, server-owned control leases and read-only public views.

use std::collections::BTreeMap;

use crate::combat::{EntityAction, Vitals};
use crate::content::{ContentId, DefinitionKind};

use crate::{
    CharacterId, CharacterRevision, ClientSeq, Direction, EntityHandle, EntityLife, MovePose,
    MoveProfile, RegionRunId, SessionGeneration, SpawnOrdinal, Tick, WorldError, WorldId,
};

/// The durable actor and generation authenticated for one connection.
#[derive(
    Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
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
#[derive(
    Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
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

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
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
    /// Equipped ranged weapon slot (0 Besta Tupi, 1 Bacamarte, 2 Carabina; ADR-0030).
    pub weapon_id: u8,
    /// Monotonic combat action sequence incremented per strike/shot (MOTION07).
    pub action_seq: u16,
    /// Public level of the creature or ridden dinosaur; zero when it has none (ADR-0035).
    pub level: u16,
    pub aim_target: Option<EntityHandle>,
    pub parked_mount: Option<EntityHandle>,
    pub climb_ticks_left: u16,
    pub landing: Option<crate::Position>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) enum EntityKind {
    Farmer(u8),
    Character(Character),
    Creature(CreatureLifetime),
    Fauna(FaunaMember),
    /// A mount its rider left standing (ADR-0027); the rider holds its handle.
    ParkedMount,
}

/// Whether a character rides its mount (ADR-0027). On foot, the entity's
/// content is the rider and the mount stands as its own parked entity.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Riding {
    #[default]
    Mounted,
    Dismounting {
        ticks_left: u16,
        landing: crate::Position,
    },
    OnFoot {
        mount: EntityHandle,
    },
    Mounting {
        ticks_left: u16,
        mount: EntityHandle,
    },
    /// An explorer who owns no dinosaur walks on foot for good (ADR-0035).
    Unmounted,
}

impl Riding {
    /// The parked mount this character owns, if any.
    pub(crate) fn parked(self) -> Option<EntityHandle> {
        match self {
            Self::OnFoot { mount } | Self::Mounting { mount, .. } => Some(mount),
            Self::Mounted | Self::Dismounting { .. } | Self::Unmounted => None,
        }
    }

    /// Movement waits while the rider climbs up or down.
    pub(crate) fn moving(self) -> bool {
        matches!(self, Self::Mounted | Self::OnFoot { .. } | Self::Unmounted)
    }
}

/// A farm creature: its territory and its slot there (ADR-0024, ADR-0025).
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct FaunaMember {
    pub(crate) territory: usize,
    pub(crate) slot: usize,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Character {
    pub(crate) id: CharacterId,
    pub(crate) revision: CharacterRevision,
    pub(crate) held_direction: Direction,
    pub(crate) lease: Option<ControlLease>,
    pub(crate) latest_enqueued: Option<ClientSeq>,
    pub(crate) passage_fenced: bool,
    pub(crate) retention_expired: bool,
    /// Experience of the selected mount `mount_key` (ADR-0024, ADR-0031).
    pub(crate) experience: u32,
    /// Experience left with this character's other mounts, by mount key (ADR-0031).
    pub(crate) stabled_experience: BTreeMap<String, u32>,
    pub(crate) riding: Riding,
    /// Equipped ranged weapon slot index (0 = starter Besta Tupi; ADR-0030).
    pub(crate) weapon_id: u8,
    pub(crate) carried_weapons: u16,
    /// Selected dinosaur mount family key (`starter-mount` or Casa da Montaria key).
    pub(crate) mount_key: String,
    pub(crate) aim_target: Option<EntityHandle>,
    pub(crate) shot: Option<(EntityHandle, u8)>,
    /// The ridden individual's natural attack (ADR-0035); `None` uses the authored attack.
    #[serde(default)]
    pub(crate) natural_damage: Option<u16>,
    /// The ridden individual's armor; a rider on foot keeps it at zero.
    #[serde(default)]
    pub(crate) defense: u16,
    /// Owned dinosaurs by coat key (ADR-0035); filled when the server admits a roster.
    #[serde(default)]
    pub(crate) individuals: BTreeMap<String, crate::region::MountIndividual>,
    /// Whether ownership comes from the server's roster rather than the legacy rules.
    #[serde(default)]
    pub(crate) roster: bool,
    /// The selected dinosaur's level, also while its rider walks.
    #[serde(default)]
    pub(crate) mount_level: u16,
    /// Weapons this character may carry or store, by catalog ordinal bit (ADR-0035).
    #[serde(default = "every_weapon")]
    pub(crate) entitled_weapons: u16,
    /// ECO04: the carried weapon instances; `None` keeps the legacy catalog-slot rules.
    #[serde(default)]
    pub(crate) arsenal: Option<crate::region::Arsenal>,
    /// ECO05: the gear installed on each owned dinosaur, by mount instance.
    #[serde(default)]
    pub(crate) gear: BTreeMap<u64, Vec<crate::region::GearPiece>>,
    /// ECO06: the explorer's own health, apart from any dinosaur's.
    #[serde(default)]
    pub(crate) human: crate::region::HumanVitals,
    /// ECO06: each owned dinosaur's health, by mount instance.
    #[serde(default)]
    pub(crate) mount_health: BTreeMap<u64, crate::region::MountHealth>,
    /// ECO06: the explorer's lives so far; a death is identified by the life it ended.
    #[serde(default)]
    pub(crate) life: u32,
    /// ECO06: the criminal record and who struck this explorer recently (self-defense).
    #[serde(default)]
    pub(crate) standing: crate::region::Standing,
    #[serde(default)]
    pub(crate) aggressors: BTreeMap<CharacterId, crate::Tick>,
    /// ADR-0048: the pieces the explorer wears, by slot, with their live wear.
    #[serde(default)]
    pub(crate) outfit: Vec<crate::region::WornPiece>,
    /// ADR-0048: the revision of what others see the explorer wear.
    #[serde(default)]
    pub(crate) attire_revision: u32,
}

fn every_weapon() -> u16 {
    u16::MAX
}

impl Character {
    pub(crate) fn carries(&self, id: u8) -> bool {
        1u16.checked_shl(u32::from(id))
            .is_some_and(|bit| self.carried_weapons & bit != 0)
    }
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
            stabled_experience: BTreeMap::new(),
            riding: Riding::Mounted,
            aim_target: None,
            shot: None,
            natural_damage: None,
            defense: 0,
            individuals: BTreeMap::new(),
            roster: false,
            mount_level: 0,
            entitled_weapons: u16::MAX,
            arsenal: None,
            gear: BTreeMap::new(),
            human: crate::region::HumanVitals::default(),
            mount_health: BTreeMap::new(),
            life: 0,
            standing: crate::region::Standing::default(),
            outfit: Vec::new(),
            attire_revision: 0,
            aggressors: BTreeMap::new(),
            weapon_id: 0,
            carried_weapons: 3,
            mount_key: "starter-mount".to_owned(),
        }
    }

    /// ADR-0031. Leave the ridden mount's experience with it and take up what
    /// `mount_key` earned before. Selecting the ridden mount changes nothing.
    pub(crate) fn swap_mount(&mut self, mount_key: &str) {
        if self.mount_key == mount_key {
            return;
        }
        let arriving = self.stabled_experience.remove(mount_key).unwrap_or(0);
        let leaving = std::mem::replace(&mut self.mount_key, mount_key.to_owned());
        if self.experience > 0 || leaving != "starter-mount" {
            self.stabled_experience.insert(leaving, self.experience);
        }
        self.experience = arriving;
    }

    /// The loadout a replacement lifetime keeps: weapon, mount and every mount's experience.
    pub(crate) fn inherit_loadout(&mut self, previous: &Character) {
        self.experience = previous.experience;
        self.stabled_experience = previous.stabled_experience.clone();
        self.weapon_id = previous.weapon_id;
        self.carried_weapons = previous.carried_weapons;
        self.mount_key = previous.mount_key.clone();
        self.individuals = previous.individuals.clone();
        self.roster = previous.roster;
        self.mount_level = previous.mount_level;
        self.entitled_weapons = previous.entitled_weapons;
        self.arsenal = previous.arsenal.clone();
        self.gear = previous.gear.clone();
        self.human = previous.human;
        self.mount_health = previous.mount_health.clone();
        self.life = previous.life;
        self.standing = previous.standing;
        self.aggressors = previous.aggressors.clone();
        self.outfit = previous.outfit.clone();
        self.attire_revision = previous.attire_revision;
        if previous.riding == Riding::Unmounted {
            self.riding = Riding::Unmounted;
        }
    }

    /// Every mount's experience: the selected mount first, then the others by key.
    pub(crate) fn mount_experience(&self) -> impl Iterator<Item = (&str, u32)> {
        std::iter::once((self.mount_key.as_str(), self.experience)).chain(
            self.stabled_experience
                .iter()
                .filter(|(_, experience)| **experience > 0)
                .map(|(key, experience)| (key.as_str(), *experience)),
        )
    }

    pub(crate) fn replace_control(&mut self, lease: Option<ControlLease>) {
        self.lease = lease;
        self.retention_expired = false;
        self.held_direction = Direction::NEUTRAL;
        self.latest_enqueued = None;
        self.aim_target = None;
        self.shot = None;
    }

    pub(crate) fn verify(&self, lease: ControlLease) -> Result<(), WorldError> {
        if self.lease == Some(lease) {
            Ok(())
        } else {
            Err(WorldError::StaleLease)
        }
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Entity {
    pub(crate) handle: EntityHandle,
    pub(crate) kind: EntityKind,
    pub(crate) pose: MovePose,
    pub(crate) content_key: String,
    pub(crate) profile: MoveProfile,
    pub(crate) vitals: Vitals,
    pub(crate) action: EntityAction,
    pub(crate) action_until: Tick,
    /// Tick when the equipped ranged weapon reload phase finishes (ADR-0028).
    pub(crate) reload_until: Tick,
    /// Monotonic counter incremented whenever this entity fires a shot or melee strike (MOTION07).
    pub(crate) action_seq: u16,
    /// A creature's or ridden dinosaur's public level; zero when it has none (ADR-0035).
    #[serde(default)]
    pub(crate) level: u16,
}

impl Entity {
    pub(crate) fn character(&self) -> Result<&Character, WorldError> {
        match &self.kind {
            EntityKind::Character(character) => Ok(character),
            _ => Err(WorldError::NotCharacter),
        }
    }

    pub(crate) fn character_mut(&mut self) -> Result<&mut Character, WorldError> {
        match &mut self.kind {
            EntityKind::Character(character) => Ok(character),
            _ => Err(WorldError::NotCharacter),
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
        let riding = self.character().map(|character| character.riding).ok();
        let kind = match (&self.kind, riding) {
            (EntityKind::Farmer(_), _) => DefinitionKind::Farmer,
            (
                EntityKind::Character(_),
                Some(Riding::OnFoot { .. } | Riding::Mounting { .. } | Riding::Unmounted),
            ) => DefinitionKind::Rider,
            (EntityKind::Character(_) | EntityKind::ParkedMount, _) => DefinitionKind::Mount,
            (EntityKind::Creature(_) | EntityKind::Fauna(_), _) => DefinitionKind::Creature,
        };
        let action = match riding {
            Some(Riding::Mounting { .. }) => EntityAction::Mounting,
            Some(Riding::Dismounting { .. }) => EntityAction::Dismounting,
            _ if tick < self.action_until => self.action,
            _ if tick < self.reload_until => EntityAction::Reload,
            _ => EntityAction::None,
        };
        let character = self.character().ok();
        let shot = character
            .filter(|_| matches!(action, EntityAction::Shoot | EntityAction::DualAttack))
            .and_then(|c| c.shot);
        EntityView {
            handle: self.handle,
            content: ContentId {
                kind,
                key: &self.content_key,
            },
            pose: self.pose,
            hp: self.vitals.hp,
            max_hp: self.vitals.max_hp,
            life: match self.kind {
                // ECO06: a fallen dinosaur lies defeated until it is led to the stable.
                EntityKind::ParkedMount if self.vitals.hp > 0 => EntityLife::Parked,
                _ => self.vitals.life(),
            },
            experience: self.character().map_or(0, |character| character.experience),
            action,
            weapon_id: shot.map_or_else(|| character.map_or(0, |c| c.weapon_id), |shot| shot.1),
            action_seq: self.action_seq,
            level: self.level,
            aim_target: shot
                .map(|shot| shot.0)
                .or_else(|| character.and_then(|c| c.aim_target)),
            parked_mount: riding.and_then(Riding::parked),
            climb_ticks_left: match riding {
                Some(
                    Riding::Mounting { ticks_left, .. } | Riding::Dismounting { ticks_left, .. },
                ) => ticks_left,
                _ => 0,
            },
            landing: match riding {
                Some(Riding::Dismounting { landing, .. }) => Some(landing),
                _ => None,
            },
        }
    }
}
