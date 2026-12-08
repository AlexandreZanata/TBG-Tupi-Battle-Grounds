//! Organised bouts: placing both sides on their marks, the countdown, the live window,
//! defeats that count against a side, and the result (ADR-0070).

use std::collections::BTreeSet;

use super::entry::{Departure, later};
use super::{ArenaEvent, ArenaRefusal, Bout, BoutKind, BoutPhase, BoutRecord, Knockout, MAX_BOUTS};
use crate::region::RegionState;
use crate::{CharacterId, EntityHandle, Position, Tick};

/// Lateral spacing between members of one group side on their team mark.
const GROUP_SPACING_CM: i32 = 220;

impl RegionState {
    /// Start a bout between two sides that both agreed to it. Every fighter must be ready;
    /// a duel takes a free lane, a group bout the team marks (one group bout at a time).
    pub(super) fn start_bout(
        &mut self,
        kind: BoutKind,
        sides: [Vec<CharacterId>; 2],
    ) -> Result<u32, ArenaRefusal> {
        let arena = self
            .definition
            .arena()
            .ok_or(ArenaRefusal::NoArena)?
            .clone();
        let tuning = arena.tuning();
        let limit = match kind {
            BoutKind::Duel => 1,
            BoutKind::Group => usize::from(tuning.max_group_side()),
        };
        let mut seen = BTreeSet::new();
        for side in &sides {
            if side.is_empty() || side.len() > limit {
                return Err(ArenaRefusal::InvalidSides);
            }
            if !side.iter().all(|c| seen.insert(*c)) {
                return Err(ArenaRefusal::InvalidSides);
            }
        }
        if self.arena.bouts.len() >= MAX_BOUTS {
            return Err(ArenaRefusal::Capacity);
        }
        let lane = match kind {
            BoutKind::Duel => Some(self.free_lane(arena.duel_marks().len())?),
            BoutKind::Group => {
                if self.arena.bouts.iter().any(|b| b.kind == BoutKind::Group) {
                    return Err(ArenaRefusal::Capacity);
                }
                None
            }
        };
        let mut handles: [Vec<EntityHandle>; 2] = [Vec::new(), Vec::new()];
        for (side, members) in sides.iter().enumerate() {
            for character in members {
                let handle = *self
                    .characters
                    .get(character)
                    .ok_or(ArenaRefusal::NotHere)?;
                self.arena_ready(handle)?;
                handles[side].push(handle);
            }
        }
        let marks: [Position; 2] = match lane {
            Some(lane) => arena.duel_marks()[usize::from(lane)].sides(),
            None => [arena.team_mark(0), arena.team_mark(1)],
        };
        let field = arena.field();
        let id = self.arena.allocate_id();
        for (side, members) in handles.iter().enumerate() {
            let count = members.len() as i32;
            // Members stand abreast, across the line to the other side, never in its way.
            let across_x =
                (marks[1].x_cm - marks[0].x_cm).abs() < (marks[1].z_cm - marks[0].z_cm).abs();
            for (index, &handle) in members.iter().enumerate() {
                let offset = (2 * index as i32 - (count - 1)) * GROUP_SPACING_CM / 2;
                let (dx, dz) = if across_x { (offset, 0) } else { (0, offset) };
                let spot = Position {
                    x_cm: marks[side].x_cm.saturating_add(dx),
                    z_cm: marks[side].z_cm.saturating_add(dz),
                };
                let spot = if field.contains(spot) {
                    spot
                } else {
                    marks[side]
                };
                self.become_entrant(handle, Some(id), side as u8);
                self.place_at(handle, spot);
                self.face(handle, marks[1 - side]);
            }
        }
        // Pending challenges from or to the fighters no longer stand.
        let fighters: BTreeSet<CharacterId> = sides.iter().flatten().copied().collect();
        self.arena
            .invites
            .retain(|i| !fighters.contains(&i.from) && !fighters.contains(&i.to));
        self.arena.bouts.push(Bout {
            id,
            kind,
            sides,
            knocked: BTreeSet::new(),
            knockouts: Vec::new(),
            phase: BoutPhase::Countdown {
                until: later(self.tick, tuning.countdown_ticks()),
            },
            started: self.tick,
            lane,
        });
        self.arena.touch();
        Ok(id)
    }

    fn free_lane(&self, lanes: usize) -> Result<u8, ArenaRefusal> {
        (0..lanes.min(usize::from(u8::MAX)) as u8)
            .find(|lane| !self.arena.bouts.iter().any(|b| b.lane == Some(*lane)))
            .ok_or(ArenaRefusal::Capacity)
    }

    /// Per tick: the gong after the countdown, the time limit, and fighters who vanished
    /// from the region (a logout counts as a defeat for their side).
    pub(super) fn advance_bouts(&mut self, tick: Tick) {
        let Some(tuning) = self.definition.arena().map(|a| a.tuning()) else {
            return;
        };
        let mut index = 0;
        while index < self.arena.bouts.len() {
            let bout = &mut self.arena.bouts[index];
            match bout.phase {
                BoutPhase::Countdown { until } if tick >= until => {
                    bout.phase = BoutPhase::Live {
                        until: later(tick, tuning.bout_limit_ticks()),
                    };
                    self.arena.touch();
                }
                BoutPhase::Live { until } if tick >= until => {
                    let winner = Self::leading_side(bout);
                    self.finish_bout(index, winner);
                    continue;
                }
                _ => {}
            }
            let id = self.arena.bouts[index].id;
            let missing: Vec<CharacterId> = {
                let bout = &self.arena.bouts[index];
                bout.sides
                    .iter()
                    .flatten()
                    .filter(|c| !bout.knocked.contains(c))
                    .filter(|c| !self.fights_in(**c, id))
                    .copied()
                    .collect()
            };
            let before = self.arena.bouts.len();
            for character in missing {
                self.record_bout_loss(id, character, None);
            }
            if self.arena.bouts.len() == before {
                index += 1;
            }
        }
    }

    /// Whether `character` is in the region and an entrant of bout `id`.
    fn fights_in(&self, character: CharacterId, id: u32) -> bool {
        self.characters
            .get(&character)
            .and_then(|h| self.entity(*h).ok())
            .and_then(|e| e.character().ok())
            .and_then(|c| c.arena.as_ref())
            .is_some_and(|a| a.bout == Some(id))
    }

    /// At the time limit the side with more fighters standing wins; equal is a draw.
    fn leading_side(bout: &Bout) -> Option<u8> {
        let standing = |side: usize| {
            bout.sides[side]
                .iter()
                .filter(|c| !bout.knocked.contains(c))
                .count()
        };
        match standing(0).cmp(&standing(1)) {
            std::cmp::Ordering::Greater => Some(0),
            std::cmp::Ordering::Less => Some(1),
            std::cmp::Ordering::Equal => None,
        }
    }

    /// Count `character` out of bout `id`; when a side has no one left standing the other
    /// side wins. Unknown bouts and fighters already counted change nothing.
    pub(super) fn record_bout_loss(
        &mut self,
        id: u32,
        character: CharacterId,
        by: Option<CharacterId>,
    ) {
        let Some(index) = self.arena.bouts.iter().position(|b| b.id == id) else {
            return;
        };
        let bout = &mut self.arena.bouts[index];
        if !bout.sides.iter().any(|s| s.contains(&character)) || !bout.knocked.insert(character) {
            return;
        }
        bout.knockouts.push(Knockout { character, by });
        let fallen = |side: usize| bout.sides[side].iter().all(|c| bout.knocked.contains(c));
        let result = match (fallen(0), fallen(1)) {
            (true, true) => Some(None),
            (true, false) => Some(Some(1)),
            (false, true) => Some(Some(0)),
            (false, false) => None,
        };
        self.arena.touch();
        if let Some(winner) = result {
            self.finish_bout(index, winner);
        }
    }

    /// Close the bout at `index`: report it and send every fighter still on it back to its
    /// side's preparation point with its held health.
    fn finish_bout(&mut self, index: usize, winner: Option<u8>) {
        let bout = self.arena.bouts.remove(index);
        for character in bout.sides.iter().flatten() {
            if self.fights_in(*character, bout.id)
                && let Some(&handle) = self.characters.get(character)
            {
                self.release_entrant(handle, Departure::BoutOver);
            }
        }
        self.arena.events.push(ArenaEvent::BoutFinished(BoutRecord {
            id: bout.id,
            kind: bout.kind,
            sides: bout.sides,
            winner,
            started: bout.started,
            ended: self.tick,
            knockouts: bout.knockouts,
        }));
        self.arena.touch();
    }
}
