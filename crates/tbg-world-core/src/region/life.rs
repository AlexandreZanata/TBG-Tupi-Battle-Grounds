//! ECO06 independent life: the explorer's own health and each owned dinosaur's, kept apart
//! from the entity, which shows whichever body is in the world now. Mounting, dismounting,
//! swapping, gear, Evolution and respawn move health between the entity and its pool; none of
//! them heals. A dinosaur brought to zero is incapacitated and its rider thrown clear alive.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{RegionState, mount_individual::HpPolicy};
use crate::entity::{EntityKind, Riding};
use crate::{CharacterId, EntityHandle, MovePose, Tick, WorldError};

/// The explorer's maximum health until human progression exists (ECO06, Proposed).
pub const DEFAULT_HUMAN_HP: u16 = 120;
/// How long a fallen dinosaur stays on the ground before it is led to the stable (3 s).
const FALLEN_TICKS: u64 = 60;
/// Share of each installed piece's full durability an incapacitation costs (ECO06, Proposed).
pub const INCAPACITATION_WEAR_PERCENT: u16 = 10;
/// Share of each carried weapon's full durability a death costs: in the wild, and to another
/// explorer (ECO06, Proposed).
pub const PVE_DEATH_WEAR_PERCENT: u16 = 5;
pub const PVP_DEATH_WEAR_PERCENT: u16 = 10;

pub(super) fn worn(durability: u16, max: u16, percent: u16) -> u16 {
    let cost = (u32::from(max) * u32::from(percent)).div_ceil(100);
    durability.saturating_sub(u16::try_from(cost).unwrap_or(u16::MAX))
}

/// The explorer's own health, never the dinosaur's.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HumanVitals {
    pub hp: u16,
    pub max_hp: u16,
}

impl Default for HumanVitals {
    fn default() -> Self {
        Self {
            hp: DEFAULT_HUMAN_HP,
            max_hp: DEFAULT_HUMAN_HP,
        }
    }
}

/// One owned dinosaur's health. `hp` is `None` until it is first measured, which reads as
/// full; an incapacitated dinosaur cannot be ridden until the stable recovers it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct MountHealth {
    pub hp: Option<u16>,
    pub incapacitated: bool,
}

/// What the authority must settle durably: who fell, and who brought them down.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LifeEvent {
    MountIncapacitated {
        character: CharacterId,
        instance: u64,
        by: Option<CharacterId>,
    },
    HumanDefeated {
        character: CharacterId,
        /// The explorer's life counter for this death: a stable death identity.
        life: u32,
        by: Option<CharacterId>,
        /// Authoritative death location and risk tier recorded at defeat (`ADR-0057`).
        region: crate::RegionId,
        position: crate::Position,
        risk: crate::RiskTier,
        /// Active mount instance whose commercial cargo is subject to territorial loot policy.
        mount_instance: Option<u64>,
    },
}

impl RegionState {
    /// The explorer's health and every owned dinosaur's, live (the active body read from
    /// its entity).
    pub fn life(
        &self,
        handle: EntityHandle,
    ) -> Result<(HumanVitals, BTreeMap<u64, MountHealth>), WorldError> {
        let entity = self.entity(handle)?;
        let actor = entity.character()?;
        // ADR-0070: an arena fighter's live pools are temporary; its durable health is held.
        if let Some(entrant) = actor.arena.as_ref() {
            return Ok((entrant.held_human, entrant.held_mounts.clone()));
        }
        let mut human = actor.human;
        let mut mounts = actor.mount_health.clone();
        match actor.riding {
            Riding::Mounted | Riding::Dismounting { .. } => {
                if let Some(instance) = actor.ridden_instance() {
                    let health = mounts.entry(instance).or_default();
                    health.hp = Some(entity.vitals.hp);
                }
            }
            _ => {
                human.hp = entity.vitals.hp;
                human.max_hp = entity.vitals.max_hp;
            }
        }
        Ok((human, mounts))
    }

    /// Install health persistence confirmed (a login). The active body is loaded at once.
    pub(crate) fn set_life(
        &mut self,
        handle: EntityHandle,
        human_hp: u16,
        mounts: BTreeMap<u64, MountHealth>,
        life: u32,
    ) -> Result<(), WorldError> {
        let actor = self.entity_mut(handle)?.character_mut()?;
        actor.human.hp = human_hp.min(actor.human.max_hp);
        // Deaths are identified by the life they ended: the counter never goes back.
        actor.life = actor.life.max(life);
        actor.mount_health = mounts;
        let incapacitated = actor
            .ridden_instance()
            .and_then(|id| actor.mount_health.get(&id))
            .is_some_and(|h| h.incapacitated);
        if incapacitated {
            self.throw_clear(handle, false);
        } else {
            self.load_body(handle);
        }
        Ok(())
    }

    /// Keep the entity's live health in the pool of the body it shows now.
    pub(super) fn stash_body(&mut self, handle: EntityHandle) {
        let Ok(entity) = self.entity_mut(handle) else {
            return;
        };
        let (hp, max) = (entity.vitals.hp, entity.vitals.max_hp);
        let Ok(actor) = entity.character_mut() else {
            return;
        };
        match actor.riding {
            Riding::Mounted | Riding::Dismounting { .. } => {
                if let Some(instance) = actor.ridden_instance() {
                    actor.mount_health.entry(instance).or_default().hp = Some(hp);
                }
            }
            _ => {
                actor.human.hp = hp.min(actor.human.max_hp);
                actor.human.max_hp = actor.human.max_hp.max(1);
                let _ = max;
            }
        }
    }

    /// Show the pool of the body the explorer is in now: the ridden dinosaur's (its maximum
    /// from genes, level, Evolution and gear), else the explorer's own.
    pub(super) fn load_body(&mut self, handle: EntityHandle) {
        let Ok(entity) = self.entity_mut(handle) else {
            return;
        };
        let Ok(actor) = entity.character_mut() else {
            return;
        };
        let human = actor.human;
        let mounted = matches!(actor.riding, Riding::Mounted | Riding::Dismounting { .. });
        let pool = actor
            .ridden_instance()
            .and_then(|id| actor.mount_health.get(&id))
            .and_then(|h| h.hp);
        if mounted && actor.roster {
            // A dinosaur never measured is full; the refresh clamps to its maximum.
            entity.vitals.hp = pool.unwrap_or(u16::MAX);
            entity.vitals.max_hp = entity.vitals.max_hp.max(1);
            self.refresh_mount(handle, HpPolicy::Keep);
            if let Ok(entity) = self.entity_mut(handle)
                && pool.is_none()
            {
                entity.vitals.hp = entity.vitals.max_hp;
            }
        } else if !mounted {
            entity.vitals.max_hp = human.max_hp;
            entity.vitals.hp = human.hp.min(human.max_hp);
        }
    }

    /// The ridden dinosaur fell: it is incapacitated where it stands and its rider lands
    /// clear, alive, with the health they had. A blow's excess never carries over.
    pub(super) fn incapacitate_ridden(&mut self, handle: EntityHandle, by: Option<CharacterId>) {
        let Ok(entity) = self.entity(handle) else {
            return;
        };
        let Ok(actor) = entity.character() else {
            return;
        };
        let Some(instance) = actor.ridden_instance() else {
            return;
        };
        let character = actor.id;
        let (pose, key, profile, max_hp) = (
            entity.pose,
            entity.content_key.clone(),
            entity.profile,
            entity.vitals.max_hp,
        );
        if let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut()) {
            let health = actor.mount_health.entry(instance).or_default();
            health.hp = Some(0);
            health.incapacitated = true;
        }
        self.wear_incapacitated_gear(handle, instance);
        // The fallen body stays a moment for everyone to see, then goes to the stable.
        if let Ok(body) = self.spawn(
            EntityKind::ParkedMount,
            pose.position,
            &key,
            profile,
            max_hp,
        ) {
            if let Ok(fallen) = self.entity_mut(body) {
                fallen.pose.facing = pose.facing;
                fallen.vitals.hp = 0;
            }
            let until = self.tick.get().saturating_add(FALLEN_TICKS);
            self.fallen.push((body, Tick::new(until)));
        }
        self.throw_clear(handle, true);
        self.life_events.push(LifeEvent::MountIncapacitated {
            character,
            instance,
            by,
        });
    }

    /// Put the explorer on foot without a dinosaur to climb on, at a clear spot nearby
    /// (`landing`), showing their own health.
    pub(super) fn throw_clear(&mut self, handle: EntityHandle, landing: bool) {
        let Some(rules) = self.rider.clone() else {
            return;
        };
        let Ok(entity) = self.entity(handle) else {
            return;
        };
        let pose = entity.pose;
        let parked = entity.character().ok().and_then(|c| c.riding.parked());
        if let Some(parked) = parked {
            let hp = self.entity(parked).map(|p| p.vitals.hp).ok();
            if let (Some(hp), Ok(actor)) =
                (hp, self.entity_mut(handle).and_then(|e| e.character_mut()))
                && let Some(instance) = actor.ridden_instance()
            {
                actor.mount_health.entry(instance).or_default().hp = Some(hp);
            }
            let _ = self.despawn(parked);
        }
        let spot = if landing {
            self.landing(
                handle,
                pose,
                rules.profile.half_extent_cm(),
                rules.offset_cm,
            )
            .unwrap_or(pose.position)
        } else {
            pose.position
        };
        let Ok(entity) = self.entity_mut(handle) else {
            return;
        };
        entity.content_key = rules.key;
        entity.profile = rules.profile;
        entity.pose = MovePose {
            position: spot,
            facing: pose.facing,
        };
        if let Ok(actor) = entity.character_mut() {
            actor.riding = Riding::Unmounted;
            actor.held_direction = crate::Direction::NEUTRAL;
        }
        self.spatial.update(handle, pose.position, spot);
        self.refresh_mount(handle, HpPolicy::Keep);
        self.load_body(handle);
    }

    /// An incapacitation costs every installed piece of that dinosaur a share of its full
    /// durability, once (ECO06, Proposed); persistence writes it with the regular wear.
    fn wear_incapacitated_gear(&mut self, handle: EntityHandle, instance: u64) {
        let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut()) else {
            return;
        };
        if let Some(pieces) = actor.gear.get_mut(&instance) {
            for piece in pieces.iter_mut() {
                piece.durability = worn(
                    piece.durability,
                    piece.max_durability,
                    INCAPACITATION_WEAR_PERCENT,
                );
            }
        }
    }

    /// A death costs every carried weapon and worn piece a share of its full durability, once.
    pub(super) fn wear_on_death(&mut self, handle: EntityHandle, pvp: bool) {
        let percent = if pvp {
            PVP_DEATH_WEAR_PERCENT
        } else {
            PVE_DEATH_WEAR_PERCENT
        };
        let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut()) else {
            return;
        };
        if let Some(arsenal) = actor.arsenal.as_mut() {
            for weapon in &mut arsenal.weapons {
                weapon.durability = worn(weapon.durability, weapon.max_durability, percent);
            }
        }
        // ADR-0056: the outfit pays the same share.
        self.wear_outfit_on_death(handle, percent);
    }

    /// The stable recovered a dinosaur: it stands again with the health the authority gave
    /// it. An explorer left on foot by its fall rides it again where they stand.
    pub(crate) fn recover_mount(
        &mut self,
        handle: EntityHandle,
        instance: u64,
        hp: u16,
    ) -> Result<(), WorldError> {
        let actor = self.entity_mut(handle)?.character_mut()?;
        let active = actor.ridden_instance() == Some(instance);
        let health = actor.mount_health.entry(instance).or_default();
        if !health.incapacitated {
            return Err(WorldError::InvalidRide);
        }
        health.incapacitated = false;
        health.hp = Some(hp.max(1));
        if active && actor.riding == Riding::Unmounted {
            self.stash_body(handle);
            self.remount_in_place(handle);
        }
        Ok(())
    }

    /// Climb onto the selected, standing dinosaur where the explorer stands.
    pub(super) fn remount_in_place(&mut self, handle: EntityHandle) {
        if let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut()) {
            actor.riding = Riding::Mounted;
        }
        self.remount_form(handle);
        self.load_body(handle);
    }

    /// Whether the selected dinosaur can be ridden now.
    pub(crate) fn mount_standing(&self, handle: EntityHandle) -> bool {
        self.entity(handle)
            .and_then(|e| e.character())
            .is_ok_and(|actor| {
                actor
                    .ridden_instance()
                    .is_some_and(|id| actor.mount_health.get(&id).is_none_or(|h| !h.incapacitated))
            })
    }

    /// Fallen bodies leave once their moment is over.
    pub(super) fn clear_fallen(&mut self) {
        if self.fallen.is_empty() {
            return;
        }
        let tick = self.tick;
        if !self.fallen.iter().any(|(_, until)| *until <= tick) {
            return;
        }
        let (gone, kept): (Vec<_>, Vec<_>) =
            self.fallen.drain(..).partition(|(_, until)| *until <= tick);
        self.fallen = kept;
        for (body, _) in gone {
            let _ = self.despawn(body);
        }
    }

    /// Life outcomes since the last call, for durable settlement off the tick.
    pub fn take_life_events(&mut self) -> Vec<LifeEvent> {
        std::mem::take(&mut self.life_events)
    }

    /// Heal the explorer or one owned dinosaur by `amount`, never above its maximum; a fallen
    /// dinosaur or a dead explorer is never healed. Returns the health reached.
    pub(crate) fn heal(
        &mut self,
        handle: EntityHandle,
        mount: Option<u64>,
        amount: u16,
    ) -> Result<u16, WorldError> {
        if self.entity(handle)?.vitals.hp == 0 {
            return Err(WorldError::InvalidRide);
        }
        self.stash_body(handle);
        let max = match mount {
            Some(instance) => Some(
                self.mount_max_hp(handle, instance)
                    .ok_or(WorldError::InvalidRide)?,
            ),
            None => None,
        };
        let actor = self.entity_mut(handle)?.character_mut()?;
        let reached = match (mount, max) {
            (Some(instance), Some(max)) => {
                let health = actor.mount_health.entry(instance).or_default();
                if health.incapacitated {
                    return Err(WorldError::InvalidRide);
                }
                let hp = health
                    .hp
                    .unwrap_or(max)
                    .min(max)
                    .saturating_add(amount)
                    .min(max);
                health.hp = Some(hp);
                hp
            }
            _ => {
                actor.human.hp = actor
                    .human
                    .hp
                    .saturating_add(amount)
                    .min(actor.human.max_hp);
                actor.human.hp
            }
        };
        self.load_body(handle);
        Ok(reached)
    }

    /// The selected dinosaur's instance (ridden, parked or fallen).
    pub fn selected_mount(&self, handle: EntityHandle) -> Option<u64> {
        let actor = self.entity(handle).ok()?.character().ok()?;
        actor.ridden_instance()
    }

    /// The explorer's life counter: the lives started so far.
    pub fn lives(&self, handle: EntityHandle) -> u32 {
        self.entity(handle)
            .and_then(|e| e.character())
            .map_or(0, |c| c.life)
    }

    /// Whether the explorer is in combat (a recent player fight or a creature's blow), and
    /// for how many more seconds.
    pub fn combat_seconds(&self, handle: EntityHandle) -> u32 {
        self.entity(handle).map_or(0, |e| {
            let until = e.vitals.pvp_tag_until.max(e.vitals.locked_until);
            let ticks = until.get().saturating_sub(self.tick.get());
            u32::try_from(ticks.div_ceil(u64::from(crate::TICKS_PER_SECOND))).unwrap_or(u32::MAX)
        })
    }

    /// An owned dinosaur's maximum health with its gear.
    pub fn mount_max_hp(&self, handle: EntityHandle, instance: u64) -> Option<u16> {
        self.owned_mounts(handle)
            .ok()?
            .into_iter()
            .find(|v| v.individual.instance == instance)
            .map(|v| v.stats.max_hp)
    }
}
