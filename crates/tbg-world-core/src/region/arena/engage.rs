//! Arena combat policy: which player blows the field allows, and competitive defeat that
//! skips wear, crime, loot and death (ADR-0070, amends C012 and C021).

use super::entry::Departure;
use super::{ArenaEvent, BoutPhase, Knockout};
use crate::region::RegionState;
use crate::{CharacterId, EntityHandle, Tick};

/// How the arena judges one player blow.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Engagement {
    /// Neither fighter is on the field or an entrant: the region's ordinary rules apply.
    Outside,
    /// A blow the arena allows: no crime, no wear, temporary pools only.
    Allowed,
    /// A blow that touches the field without the arena's leave (a spectator, an outsider
    /// striking in, an entrant striking out, a bout not yet live, an interloper).
    Refused,
}

impl RegionState {
    /// Judge a blow from `hitter` on `target`. Arena rules apply as soon as either body is on
    /// the field or either is an entrant; then both must be entrants on the field, and either
    /// both free fighters or opposite sides of one live bout.
    pub(crate) fn arena_engagement(
        &self,
        hitter: EntityHandle,
        target: EntityHandle,
        tick: Tick,
    ) -> Engagement {
        let Some(field) = self.definition.arena().map(|a| a.field()) else {
            return Engagement::Outside;
        };
        let (Ok(a), Ok(b)) = (self.entity(hitter), self.entity(target)) else {
            return Engagement::Outside;
        };
        let (Ok(attacker), Ok(victim)) = (a.character(), b.character()) else {
            return Engagement::Outside;
        };
        let touches = field.contains(a.pose.position)
            || field.contains(b.pose.position)
            || attacker.arena.is_some()
            || victim.arena.is_some();
        if !touches {
            return Engagement::Outside;
        }
        let (Some(x), Some(y)) = (attacker.arena.as_ref(), victim.arena.as_ref()) else {
            return Engagement::Refused;
        };
        if !field.contains(a.pose.position) || !field.contains(b.pose.position) {
            return Engagement::Refused;
        }
        match (x.bout, y.bout) {
            (None, None) => Engagement::Allowed,
            (Some(p), Some(q)) if p == q && x.side != y.side && self.bout_live(p, tick) => {
                Engagement::Allowed
            }
            _ => Engagement::Refused,
        }
    }

    fn bout_live(&self, id: u32, tick: Tick) -> bool {
        self.arena
            .bouts
            .iter()
            .find(|b| b.id == id)
            .is_some_and(|b| matches!(b.phase, BoutPhase::Live { until } if tick < until))
    }

    /// Land an arena blow on the temporary pools. No gear or outfit wear, no death, no
    /// incapacitation, no life event: at zero the fighter is knocked out and leaves the field.
    pub(crate) fn apply_arena_damage(
        &mut self,
        target: EntityHandle,
        damage: u16,
        lock: Tick,
        hitter: Option<EntityHandle>,
    ) {
        let by = hitter
            .and_then(|h| self.entity(h).ok())
            .and_then(|e| e.character().ok())
            .map(|c| c.id);
        let Ok(entity) = self.entity_mut(target) else {
            return;
        };
        entity.vitals.hp = entity.vitals.hp.saturating_sub(damage);
        entity.vitals.locked_until = entity.vitals.locked_until.max(lock);
        let down = entity.vitals.hp == 0;
        self.arena.touch();
        if down {
            self.arena_knockout(target, by);
        }
    }

    /// A fighter brought to zero: record it, end its part in the bout, send it to safety.
    fn arena_knockout(&mut self, handle: EntityHandle, by: Option<CharacterId>) {
        let Some((character, bout)) = self
            .entity(handle)
            .and_then(|e| e.character())
            .ok()
            .and_then(|c| c.arena.as_ref().map(|a| (c.id, a.bout)))
        else {
            return;
        };
        if let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut()) {
            actor.held_direction = crate::Direction::NEUTRAL;
        }
        let knockout = Knockout { character, by };
        self.arena
            .events
            .push(ArenaEvent::Knockout { knockout, bout });
        // Released first, so a bout this defeat ends does not release it a second time.
        self.release_entrant(handle, Departure::Knockout);
        if let Some(id) = bout {
            self.record_bout_loss(id, character, by);
        }
    }
}
