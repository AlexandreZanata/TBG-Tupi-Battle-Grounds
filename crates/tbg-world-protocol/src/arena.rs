//! Wire 1.34 Ancestral Arena (`ADR-0070`, `C007`): the explorer's arena requests and the
//! private arena view — its own standing, challenges, the bouts on the field, the explorers
//! it may challenge and its record. Bounded rows; names are display names, never accounts.

use serde::{Deserialize, Serialize};

use crate::{
    WireError,
    codec::{Reader, Writer, require_nonzero},
};

/// Challenges listed each way (incoming and outgoing).
pub const MAX_ARENA_INVITES: usize = 8;
/// Bouts the field holds at once (`tbg_world_core::MAX_BOUTS`).
pub const MAX_ARENA_BOUTS: usize = 8;
/// Fighters one side of a bout lists.
pub const MAX_ARENA_SIDE: usize = 8;
/// Explorers listed as challengeable.
pub const MAX_ARENA_DUELISTS: usize = 63;
/// A display name on an arena row.
pub const MAX_ARENA_NAME_BYTES: usize = 48;

/// One arena request.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ArenaAction {
    /// Ask for the current view.
    Inspect,
    /// Fight on the free field (inside it, or cleared from its edge).
    Enter,
    /// Leave the field: back to a preparation point.
    Leave,
    /// Challenge an explorer in this region to a duel, or leader to leader to a group bout.
    Invite { character_id: u64, group: bool },
    /// Accept a challenge received.
    Accept { invite: u32 },
    /// Decline a challenge received or withdraw one sent.
    Dismiss { invite: u32 },
    /// Welcome or refuse challenges.
    SetInvites { accepting: bool },
}

/// The outcome of the request this view answers, or `Ready` for a pushed view.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ArenaResult {
    Ready,
    Applied,
    NoArena,
    NotHere,
    InCombat,
    Busy,
    Cooldown,
    Fugitive,
    InvitesOff,
    UnknownInvite,
    Capacity,
    InvalidSides,
    /// A group challenge needs a party led by the challenger, and one by the challenged.
    NoParty,
    Unavailable,
}

/// A challenge, seen from the receiving or the sending side.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArenaInviteRow {
    pub invite: u32,
    /// The other explorer: the challenger for incoming rows, the challenged for outgoing.
    pub character_id: u64,
    pub name: String,
    pub group: bool,
    pub seconds_left: u16,
}

/// One fighter on a bout card.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArenaFighterRow {
    pub character_id: u64,
    pub name: String,
    pub knocked: bool,
}

/// One bout on the field.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArenaBoutRow {
    pub bout: u32,
    pub group: bool,
    /// `false` while the countdown runs.
    pub live: bool,
    /// Seconds to the gong, or to the time limit once live.
    pub seconds_left: u16,
    pub sides: [Vec<ArenaFighterRow>; 2],
}

/// An explorer who may be challenged now.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArenaDuelistRow {
    pub character_id: u64,
    pub name: String,
}

/// The viewer's arena record: bouts only, free-field knockouts are not counted.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct ArenaRecord {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    pub knockouts: u32,
}

/// The private arena view, pushed on entering the arena region, on every change the viewer
/// can see, and in answer to each request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArenaView {
    pub epoch: u64,
    pub result: ArenaResult,
    pub region_id: u16,
    pub entrant: bool,
    /// The viewer's bout and side.
    pub bout: Option<(u32, u8)>,
    pub cooldown_seconds: u16,
    pub clearance_seconds: u16,
    pub invites_off: bool,
    pub free_fighters: u8,
    pub record: ArenaRecord,
    pub incoming: Vec<ArenaInviteRow>,
    pub outgoing: Vec<ArenaInviteRow>,
    pub bouts: Vec<ArenaBoutRow>,
    pub duelists: Vec<ArenaDuelistRow>,
}

fn valid_name(name: &str) -> bool {
    name.len() <= MAX_ARENA_NAME_BYTES && !name.chars().any(char::is_control)
}

fn valid_id(id: u64) -> bool {
    id > 0 && id <= i64::MAX as u64
}

impl ArenaAction {
    pub(crate) fn validate(self) -> Result<(), WireError> {
        let ok = match self {
            Self::Inspect | Self::Enter | Self::Leave | Self::SetInvites { .. } => true,
            Self::Invite { character_id, .. } => valid_id(character_id),
            Self::Accept { invite } | Self::Dismiss { invite } => invite > 0,
        };
        ok.then_some(()).ok_or(WireError::InvalidIdentity)
    }
}

impl ArenaView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.epoch, u64::from(self.region_id)])?;
        let invites = |rows: &[ArenaInviteRow]| {
            rows.len() <= MAX_ARENA_INVITES
                && rows
                    .iter()
                    .all(|r| r.invite > 0 && valid_id(r.character_id) && valid_name(&r.name))
        };
        let bouts = self.bouts.len() <= MAX_ARENA_BOUTS
            && self.bouts.iter().all(|b| {
                b.bout > 0
                    && b.sides.iter().all(|side| {
                        !side.is_empty()
                            && side.len() <= MAX_ARENA_SIDE
                            && side
                                .iter()
                                .all(|f| valid_id(f.character_id) && valid_name(&f.name))
                    })
            });
        let duelists = self.duelists.len() <= MAX_ARENA_DUELISTS
            && self
                .duelists
                .iter()
                .all(|d| valid_id(d.character_id) && valid_name(&d.name));
        let bout = self.bout.is_none_or(|(id, side)| id > 0 && side < 2);
        let valid = invites(&self.incoming)
            && invites(&self.outgoing)
            && bouts
            && duelists
            && bout
            && (self.bout.is_none() || self.entrant);
        valid.then_some(()).ok_or(WireError::InvalidCount)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(
            self.epoch,
            self.result,
            self.region_id,
            self.entrant,
            self.bout,
            self.cooldown_seconds,
            self.clearance_seconds,
            self.invites_off,
            self.free_fighters,
            self.record,
        ))?;
        for rows in [&self.incoming, &self.outgoing] {
            w.append(&(rows.len() as u8))?;
            for r in rows {
                w.append(&(r.invite, r.character_id, r.group, r.seconds_left))?;
                w.text(&r.name)?;
            }
        }
        w.append(&(self.bouts.len() as u8))?;
        for b in &self.bouts {
            w.append(&(b.bout, b.group, b.live, b.seconds_left))?;
            for side in &b.sides {
                w.append(&(side.len() as u8))?;
                for f in side {
                    w.append(&(f.character_id, f.knocked))?;
                    w.text(&f.name)?;
                }
            }
        }
        w.append(&(self.duelists.len() as u8))?;
        for d in &self.duelists {
            w.append(&d.character_id)?;
            w.text(&d.name)?;
        }
        Ok(())
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (
            epoch,
            result,
            region_id,
            entrant,
            bout,
            cooldown_seconds,
            clearance_seconds,
            invites_off,
            free_fighters,
            record,
        ) = r.take()?;
        let mut lists = [Vec::new(), Vec::new()];
        for list in &mut lists {
            let count = usize::from(r.take::<u8>()?);
            if count > MAX_ARENA_INVITES {
                return Err(WireError::InvalidCount);
            }
            for _ in 0..count {
                let (invite, character_id, group, seconds_left) = r.take()?;
                list.push(ArenaInviteRow {
                    invite,
                    character_id,
                    name: r.text(MAX_ARENA_NAME_BYTES)?,
                    group,
                    seconds_left,
                });
            }
        }
        let [incoming, outgoing] = lists;
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_ARENA_BOUTS {
            return Err(WireError::InvalidCount);
        }
        let mut bouts = Vec::with_capacity(count);
        for _ in 0..count {
            let (bout, group, live, seconds_left) = r.take()?;
            let mut sides = [Vec::new(), Vec::new()];
            for side in &mut sides {
                let count = usize::from(r.take::<u8>()?);
                if count > MAX_ARENA_SIDE {
                    return Err(WireError::InvalidCount);
                }
                for _ in 0..count {
                    let (character_id, knocked) = r.take()?;
                    side.push(ArenaFighterRow {
                        character_id,
                        name: r.text(MAX_ARENA_NAME_BYTES)?,
                        knocked,
                    });
                }
            }
            bouts.push(ArenaBoutRow {
                bout,
                group,
                live,
                seconds_left,
                sides,
            });
        }
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_ARENA_DUELISTS {
            return Err(WireError::InvalidCount);
        }
        let mut duelists = Vec::with_capacity(count);
        for _ in 0..count {
            let character_id = r.take()?;
            duelists.push(ArenaDuelistRow {
                character_id,
                name: r.text(MAX_ARENA_NAME_BYTES)?,
            });
        }
        Ok(Self {
            epoch,
            result,
            region_id,
            entrant,
            bout,
            cooldown_seconds,
            clearance_seconds,
            invites_off,
            free_fighters,
            record,
            incoming,
            outgoing,
            bouts,
            duelists,
        })
    }
}
