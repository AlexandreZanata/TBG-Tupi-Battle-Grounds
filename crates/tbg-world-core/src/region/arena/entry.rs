//! Stepping onto and off the arena field: eligibility, held durable health, temporary
//! combat pools, and the safe return to a preparation point (ADR-0070).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{ArenaEvent, ArenaRefusal};
use crate::entity::Riding;
use crate::region::{HumanVitals, MountHealth, RegionState, Reputation};
use crate::{CharacterId, EntityAction, EntityHandle, Facing, MovePose, Position, Tick};

/// What an entrant carries while it fights: the durable health it had when it stepped on,
/// returned untouched when it steps off. The live pools meanwhile are temporary.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArenaEntrant {
    pub(crate) held_human: HumanVitals,
    pub(crate) held_mounts: BTreeMap<u64, MountHealth>,
    /// The live body's health at entry, for a mounted legacy character with no roster pools.
    pub(crate) held_body_hp: u16,
    /// The bout this entrant fights in; `None` fights on the free field.
    pub(crate) bout: Option<u32>,
    pub(crate) side: u8,
}

/// Why an entrant left the field.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Departure {
    /// Brought to zero on the field: sent to a preparation point.
    Knockout,
    /// Walked off the field.
    Walked,
    /// Lost control (disconnected) or was fenced: sent to a preparation point.
    Withdrawn,
    /// The bout ended: sent to the side's preparation point.
    BoutOver,
}

impl RegionState {
    /// Whether `handle` fights on the field now.
    pub fn arena_entrant(&self, handle: EntityHandle) -> bool {
        self.entity(handle)
            .and_then(|e| e.character())
            .is_ok_and(|c| c.arena.is_some())
    }

    /// Ask to fight on the free field. Inside the field the explorer becomes an entrant at
    /// once; near it (within the entry margin) it is cleared to step on for a short while.
    pub fn arena_enter(&mut self, handle: EntityHandle) -> Result<(), ArenaRefusal> {
        let arena = self
            .definition
            .arena()
            .ok_or(ArenaRefusal::NoArena)?
            .clone();
        let tuning = arena.tuning();
        let character = self.arena_ready(handle)?;
        if self.arena_entrant(handle) {
            return Ok(());
        }
        let position = self
            .entity(handle)
            .map_err(|_| ArenaRefusal::NotHere)?
            .pose
            .position;
        if !arena
            .field()
            .contains_with_margin(position, tuning.entry_margin_cm())
        {
            return Err(ArenaRefusal::NotHere);
        }
        if arena.field().contains(position) {
            self.become_entrant(handle, None, 0);
        } else {
            let until = later(self.tick, tuning.clearance_ticks());
            self.arena.clearances.insert(character, until);
            self.arena.touch();
        }
        Ok(())
    }

    /// Step off the field on request: back to the nearest preparation point.
    pub fn arena_leave(&mut self, handle: EntityHandle) -> Result<(), ArenaRefusal> {
        if self.definition.arena().is_none() {
            return Err(ArenaRefusal::NoArena);
        }
        let character = self
            .entity(handle)
            .and_then(|e| e.character())
            .map_err(|_| ArenaRefusal::NotHere)?
            .id;
        if self.arena.clearances.remove(&character).is_some() {
            self.arena.touch();
        }
        if self.arena_entrant(handle) {
            self.release_entrant(handle, Departure::Withdrawn);
        }
        Ok(())
    }

    /// The common gate for entering, challenging and accepting: present, in control, alive,
    /// out of combat, not mid-mount, not a fugitive, not cooling down.
    pub(super) fn arena_ready(&self, handle: EntityHandle) -> Result<CharacterId, ArenaRefusal> {
        let entity = self.entity(handle).map_err(|_| ArenaRefusal::NotHere)?;
        let actor = entity.character().map_err(|_| ArenaRefusal::NotHere)?;
        let calm = self.tick >= entity.vitals.pvp_tag_until
            && self.tick >= entity.vitals.locked_until
            && entity.vitals.hp > 0
            && !actor.passage_fenced
            && actor.lease.is_some()
            && actor.riding.moving();
        if !calm {
            return Err(ArenaRefusal::InCombat);
        }
        if actor.standing.reputation == Reputation::Fugitive {
            return Err(ArenaRefusal::Fugitive);
        }
        if actor.arena.as_ref().is_some_and(|a| a.bout.is_some()) {
            return Err(ArenaRefusal::Busy);
        }
        if self
            .arena
            .cooldowns
            .get(&actor.id)
            .is_some_and(|until| self.tick < *until)
        {
            return Err(ArenaRefusal::Cooldown);
        }
        Ok(actor.id)
    }

    /// Hold the explorer's durable health aside and give it full temporary pools.
    pub(super) fn become_entrant(&mut self, handle: EntityHandle, bout: Option<u32>, side: u8) {
        if self.arena_entrant(handle) {
            // A free fighter called into a bout keeps its held health.
            if let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut())
                && let Some(entrant) = actor.arena.as_mut()
            {
                entrant.bout = bout;
                entrant.side = side;
            }
            self.refill_temporary(handle);
            self.arena.touch();
            return;
        }
        self.stash_body(handle);
        let Ok(entity) = self.entity_mut(handle) else {
            return;
        };
        let held_body_hp = entity.vitals.hp;
        let Ok(actor) = entity.character_mut() else {
            return;
        };
        let character = actor.id;
        actor.arena = Some(ArenaEntrant {
            held_human: actor.human,
            held_mounts: actor.mount_health.clone(),
            held_body_hp,
            bout,
            side,
        });
        self.refill_temporary(handle);
        self.arena.clearances.remove(&character);
        self.arena.events.push(ArenaEvent::Entered { character });
        self.arena.touch();
    }

    /// Temporary pools: the explorer and every standing dinosaur at full health.
    fn refill_temporary(&mut self, handle: EntityHandle) {
        if let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut()) {
            actor.human.hp = actor.human.max_hp;
            for health in actor.mount_health.values_mut() {
                if !health.incapacitated {
                    health.hp = None;
                }
            }
        }
        if let Ok(entity) = self.entity_mut(handle) {
            entity.vitals.hp = u16::MAX;
        }
        self.load_body(handle);
        if let Ok(entity) = self.entity_mut(handle) {
            entity.vitals.hp = entity.vitals.hp.min(entity.vitals.max_hp);
        }
    }

    /// Give back the held durable health, discard the temporary pools, and (unless the
    /// explorer simply walked off) return it to a preparation point. Starts the rejoin wait.
    pub(super) fn release_entrant(&mut self, handle: EntityHandle, why: Departure) {
        let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut()) else {
            return;
        };
        let Some(entrant) = actor.arena.take() else {
            return;
        };
        let character = actor.id;
        actor.human.hp = entrant.held_human.hp.min(actor.human.max_hp);
        actor.mount_health = entrant.held_mounts;
        let incapacitated = actor
            .ridden_instance()
            .and_then(|id| actor.mount_health.get(&id))
            .is_some_and(|h| h.incapacitated);
        let legacy_mounted =
            !actor.roster && matches!(actor.riding, Riding::Mounted | Riding::Dismounting { .. });
        let now = self.tick;
        if let Ok(entity) = self.entity_mut(handle) {
            // The field's exchanges end at its edge: no lock follows the explorer out.
            entity.vitals.locked_until = entity.vitals.locked_until.min(now);
            // A legacy rider's body has no pool to reload from: it gets back what it held.
            entity.vitals.hp = if legacy_mounted {
                entrant.held_body_hp.min(entity.vitals.max_hp).max(1)
            } else {
                entity.vitals.hp.max(1)
            };
        }
        if incapacitated {
            self.throw_clear(handle, false);
        } else {
            self.load_body(handle);
        }
        if why != Departure::Walked
            && let Some(arena) = self.definition.arena()
        {
            let at = self.entity(handle).map(|e| e.pose.position).ok();
            let point = match why {
                Departure::BoutOver | Departure::Knockout if entrant.bout.is_some() => {
                    arena.preparation(usize::from(entrant.side))
                }
                _ => at.map_or(arena.preparation(0), |p| arena.nearest_preparation(p)),
            };
            self.place_at(handle, point);
        }
        let rejoin = self
            .definition
            .arena()
            .map_or(0, |a| a.tuning().rejoin_ticks());
        self.arena
            .cooldowns
            .insert(character, later(self.tick, rejoin));
        self.arena.touch();
    }

    /// Move a body within the region without a new life: used to bring fighters to their
    /// marks and defeated ones back to safety.
    pub(super) fn place_at(&mut self, handle: EntityHandle, position: Position) {
        let Ok(entity) = self.entity_mut(handle) else {
            return;
        };
        let from = entity.pose.position;
        let facing = entity.pose.facing;
        entity.pose = MovePose { position, facing };
        entity.action = EntityAction::None;
        if let Ok(actor) = entity.character_mut() {
            actor.held_direction = crate::Direction::NEUTRAL;
            actor.aim_target = None;
        }
        self.spatial.update(handle, from, position);
        self.clear_threats(handle);
    }

    /// Turn a fighter to face `toward` at its mark.
    pub(super) fn face(&mut self, handle: EntityHandle, toward: Position) {
        if let Ok(entity) = self.entity_mut(handle) {
            let dx = toward.x_cm - entity.pose.position.x_cm;
            let dz = toward.z_cm - entity.pose.position.z_cm;
            entity.pose.facing = if dx.abs() >= dz.abs() {
                if dx >= 0 { Facing::East } else { Facing::West }
            } else if dz >= 0 {
                Facing::North
            } else {
                Facing::South
            };
        }
    }

    /// Cleared explorers who stepped onto the field become entrants.
    pub(super) fn admit_cleared(&mut self, _tick: Tick) {
        let Some(field) = self.definition.arena().map(|a| a.field()) else {
            return;
        };
        let cleared: Vec<CharacterId> = self.arena.clearances.keys().copied().collect();
        for character in cleared {
            let Some(&handle) = self.characters.get(&character) else {
                continue;
            };
            let inside = self
                .entity(handle)
                .is_ok_and(|e| field.contains(e.pose.position));
            if inside && self.arena_ready(handle).is_ok() {
                self.become_entrant(handle, None, 0);
            }
        }
    }

    /// Entrants who walked off the field, lost control, fell to zero outside a blow, or were
    /// fenced for a passage leave the arena (a bout counts it as their defeat).
    pub(super) fn release_departed_entrants(&mut self, _tick: Tick) {
        let Some(field) = self.definition.arena().map(|a| a.field()) else {
            return;
        };
        let mut handles = std::mem::take(&mut self.scratch_handles);
        handles.clear();
        handles.extend(self.characters.values().copied());
        for &handle in &handles {
            let Ok(entity) = self.entity(handle) else {
                continue;
            };
            let Ok(actor) = entity.character() else {
                continue;
            };
            let Some(entrant) = actor.arena.as_ref() else {
                continue;
            };
            let departure = if actor.lease.is_none() || actor.passage_fenced {
                Some(Departure::Withdrawn)
            } else if !field.contains(entity.pose.position) {
                Some(Departure::Walked)
            } else {
                None
            };
            let Some(why) = departure else {
                continue;
            };
            let (character, bout) = (actor.id, entrant.bout);
            self.release_entrant(handle, why);
            if let Some(id) = bout {
                self.record_bout_loss(id, character, None);
            }
        }
        self.scratch_handles = handles;
    }

    /// A stored location on the field is not a safe place to wake up: an explorer who logs
    /// in there starts at the nearest preparation point instead.
    pub(crate) fn arena_safe_arrival(&self, position: Position) -> Position {
        match self.definition.arena() {
            Some(arena) if arena.field().contains(position) => arena.nearest_preparation(position),
            _ => position,
        }
    }
}

pub(super) fn later(tick: Tick, ticks: u32) -> Tick {
    Tick::new(tick.get().saturating_add(u64::from(ticks)))
}
