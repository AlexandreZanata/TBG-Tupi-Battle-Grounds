//! What one explorer may see of the arena: its own standing, the challenges for and from it,
//! the bouts on the field and who may be challenged (ADR-0070).

use super::{ArenaInvite, BoutKind, BoutPhase};
use crate::region::{RegionState, Reputation};
use crate::{CharacterId, EntityHandle, Tick};

/// One fighter on a bout card.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FighterView {
    pub character: CharacterId,
    pub knocked: bool,
}

/// One bout as the stands see it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoutView {
    pub id: u32,
    pub kind: BoutKind,
    pub sides: [Vec<FighterView>; 2],
    pub phase: BoutPhase,
    pub started: Tick,
    pub lane: Option<u8>,
}

/// The arena as `viewer` sees it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArenaStatus {
    pub revision: u64,
    /// Whether the viewer fights on the field now.
    pub entrant: bool,
    /// The bout the viewer fights in, and its side.
    pub bout: Option<(u32, u8)>,
    pub clearance_until: Option<Tick>,
    pub cooldown_until: Option<Tick>,
    pub invites_off: bool,
    pub incoming: Vec<ArenaInvite>,
    pub outgoing: Vec<ArenaInvite>,
    pub bouts: Vec<BoutView>,
    /// Fighters on the free field.
    pub free_fighters: Vec<CharacterId>,
    /// Explorers here who may be challenged now: not in a bout, welcoming challenges, not
    /// fugitives. The viewer is never listed.
    pub duelists: Vec<CharacterId>,
}

impl RegionState {
    /// The arena status for `viewer`; `None` where the region has no arena.
    pub fn arena_status(&self, viewer: EntityHandle) -> Option<ArenaStatus> {
        self.definition.arena()?;
        let me = self.entity(viewer).ok()?.character().ok()?;
        let arena = &self.arena;
        let bouts = arena
            .bouts
            .iter()
            .map(|b| BoutView {
                id: b.id,
                kind: b.kind,
                sides: [0, 1].map(|side| {
                    b.sides[side]
                        .iter()
                        .map(|c| FighterView {
                            character: *c,
                            knocked: b.knocked.contains(c),
                        })
                        .collect()
                }),
                phase: b.phase,
                started: b.started,
                lane: b.lane,
            })
            .collect();
        let mut free_fighters = Vec::new();
        let mut duelists = Vec::new();
        for (&character, &handle) in &self.characters {
            let Ok(other) = self.entity(handle).and_then(|e| e.character()) else {
                continue;
            };
            let in_bout = other.arena.as_ref().is_some_and(|a| a.bout.is_some());
            if other.arena.is_some() && !in_bout {
                free_fighters.push(character);
            }
            if character != me.id
                && !in_bout
                && !arena.invites_off.contains(&character)
                && other.standing.reputation != Reputation::Fugitive
            {
                duelists.push(character);
            }
        }
        Some(ArenaStatus {
            revision: arena.revision,
            entrant: me.arena.is_some(),
            bout: me
                .arena
                .as_ref()
                .and_then(|a| a.bout.map(|id| (id, a.side))),
            clearance_until: arena.clearances.get(&me.id).copied(),
            cooldown_until: arena
                .cooldowns
                .get(&me.id)
                .copied()
                .filter(|until| self.tick < *until),
            invites_off: arena.invites_off.contains(&me.id),
            incoming: arena
                .invites
                .iter()
                .filter(|i| i.to == me.id)
                .copied()
                .collect(),
            outgoing: arena
                .invites
                .iter()
                .filter(|i| i.from == me.id)
                .copied()
                .collect(),
            bouts,
            free_fighters,
            duelists,
        })
    }
}
