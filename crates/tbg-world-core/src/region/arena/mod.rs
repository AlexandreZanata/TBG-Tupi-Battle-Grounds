//! Ancestral Arena authority (ADR-0070): who may fight on the field, bouts, invitations,
//! and competitive defeat that never touches crime, wear, loot or durable health.
//!
//! The region keeps the arena's shared state here; each entrant carries its own
//! `ArenaEntrant` (the durable health held aside while it fights on temporary pools).

mod bouts;
mod engage;
mod entry;
mod guard;
mod invites;
mod view;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::RegionState;
use crate::{CharacterId, Tick};

pub(crate) use engage::Engagement;
pub use entry::ArenaEntrant;
pub use view::{ArenaStatus, BoutView, FighterView};

/// Bouts and invitations a region may hold at once.
pub const MAX_BOUTS: usize = 8;
pub const MAX_INVITES: usize = 32;
/// Incoming invitations one explorer may hold.
pub const MAX_INCOMING_INVITES: usize = 4;

/// The organised forms of competitive combat. Free combat on the field needs no bout.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum BoutKind {
    Duel = 0,
    Group = 1,
}

/// Where a bout is in its life: the gong has not sounded yet, or blows count.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum BoutPhase {
    Countdown { until: Tick },
    Live { until: Tick },
}

/// One organised bout between two sides on the field.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Bout {
    pub(super) id: u32,
    pub(super) kind: BoutKind,
    pub(super) sides: [Vec<CharacterId>; 2],
    pub(super) knocked: BTreeSet<CharacterId>,
    pub(super) knockouts: Vec<Knockout>,
    pub(super) phase: BoutPhase,
    pub(super) started: Tick,
    pub(super) lane: Option<u8>,
}

/// A pending challenge from one explorer to another.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArenaInvite {
    pub id: u32,
    pub kind: BoutKind,
    pub from: CharacterId,
    pub to: CharacterId,
    pub expires: Tick,
}

/// Why an arena request was refused. Every refusal changes nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArenaRefusal {
    /// This region has no arena.
    NoArena,
    /// Not close enough to the field, or the named explorer is not in the region.
    NotHere,
    /// In combat, combat-locked, fenced for a passage, fallen or mid-mount.
    InCombat,
    /// Already in a bout, or the other side is.
    Busy,
    /// The rejoin interval after a defeat or an exit has not passed.
    Cooldown,
    /// A fugitive cannot shelter on the field (ADR-0070).
    Fugitive,
    /// The invited explorer has switched challenges off.
    InvitesOff,
    /// No such invitation, or it expired.
    UnknownInvite,
    /// The arena holds as many bouts or invitations as it allows.
    Capacity,
    /// A group side is empty, too large, repeats someone or mixes the sides.
    InvalidSides,
}

/// One competitive defeat inside a bout or on the free field.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Knockout {
    pub character: CharacterId,
    pub by: Option<CharacterId>,
}

/// A finished bout, for records, statistics and Chronicles objectives.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoutRecord {
    pub id: u32,
    pub kind: BoutKind,
    pub sides: [Vec<CharacterId>; 2],
    /// The side that won; `None` is a draw (time ran out or both sides fell together).
    pub winner: Option<u8>,
    pub started: Tick,
    pub ended: Tick,
    pub knockouts: Vec<Knockout>,
}

/// What the authority reports after a tick so the server can persist and notify.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ArenaEvent {
    Entered {
        character: CharacterId,
    },
    Knockout {
        knockout: Knockout,
        bout: Option<u32>,
    },
    BoutFinished(BoutRecord),
}

/// The region's arena state. Empty and idle in regions without an arena.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct ArenaState {
    /// Explorers cleared to step onto the field, until the tick shown.
    #[serde(default)]
    clearances: BTreeMap<CharacterId, Tick>,
    /// Explorers who may not rejoin before the tick shown.
    #[serde(default)]
    cooldowns: BTreeMap<CharacterId, Tick>,
    /// Explorers who refuse challenges.
    #[serde(default)]
    invites_off: BTreeSet<CharacterId>,
    #[serde(default)]
    invites: Vec<ArenaInvite>,
    #[serde(default)]
    bouts: Vec<Bout>,
    #[serde(default)]
    next_id: u32,
    /// Bumped on every visible change so views are pushed only when something moved.
    #[serde(default)]
    revision: u64,
    #[serde(skip)]
    events: Vec<ArenaEvent>,
}

impl ArenaState {
    /// Whether there is nothing worth carrying in a checkpoint image.
    pub(crate) fn is_idle(&self) -> bool {
        self.clearances.is_empty()
            && self.cooldowns.is_empty()
            && self.invites_off.is_empty()
            && self.invites.is_empty()
            && self.bouts.is_empty()
    }

    fn allocate_id(&mut self) -> u32 {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.next_id
    }

    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
}

impl RegionState {
    /// The arena revision: it moves whenever an arena view could differ.
    pub fn arena_revision(&self) -> u64 {
        self.arena.revision
    }

    /// Hand the arena's events of this tick to the authority.
    pub(crate) fn take_arena_events(&mut self) -> Vec<ArenaEvent> {
        std::mem::take(&mut self.arena.events)
    }

    pub(crate) fn arena_image(&self) -> Option<ArenaState> {
        (!self.arena.is_idle()).then(|| self.arena.clone())
    }

    pub(crate) fn restore_arena(&mut self, image: Option<ArenaState>) {
        self.arena = image.unwrap_or_default();
    }

    /// Per tick: expire clearances, cooldowns and invitations, move bouts through their
    /// phases, admit cleared explorers who stepped onto the field and release those who left.
    pub(super) fn advance_arena(&mut self, tick: Tick) {
        if self.definition.arena().is_none() {
            return;
        }
        self.forget_departed();
        self.expire_arena_timers(tick);
        self.admit_cleared(tick);
        self.release_departed_entrants(tick);
        self.escort_trespassers(tick);
        self.advance_bouts(tick);
    }

    fn forget_departed(&mut self) {
        let present = &self.characters;
        let before = self.arena.invites.len();
        self.arena.clearances.retain(|c, _| present.contains_key(c));
        self.arena.invites_off.retain(|c| present.contains_key(c));
        self.arena
            .invites
            .retain(|i| present.contains_key(&i.from) && present.contains_key(&i.to));
        if self.arena.invites.len() != before {
            self.arena.touch();
        }
    }

    fn expire_arena_timers(&mut self, tick: Tick) {
        let counts = |a: &ArenaState| (a.invites.len(), a.clearances.len(), a.cooldowns.len());
        let before = counts(&self.arena);
        self.arena.clearances.retain(|_, until| tick < *until);
        self.arena.cooldowns.retain(|_, until| tick < *until);
        self.arena.invites.retain(|invite| tick < invite.expires);
        if before != counts(&self.arena) {
            self.arena.touch();
        }
    }
}

#[cfg(test)]
mod tests;
