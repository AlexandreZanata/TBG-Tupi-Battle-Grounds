//! Match state, units, outcomes, and the events a tick produces.

use serde::{Deserialize, Serialize};

use crate::arcana::ArcanaPreset;
use crate::content::{self, Stats, OFFERS};
use crate::rng::Pcg32;
use crate::ruleset::Ruleset;
use crate::types::{Faction, Seat, Status, StrongholdKind, Tick, UnitId, UnitKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Countdown,
    Running,
    Overtime,
    Ended,
}

/// What an attack, heal, or event points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Unit(UnitId),
    Stronghold(Seat),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub id: UnitId,
    pub seat: Seat,
    pub kind: UnitKind,
    pub tier: u8,
    pub branch: u8,
    pub x: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub cooldown: u16,
    pub windup: Option<(Target, u16)>,
    pub status: Status,
    /// The Nester that hatched this summon (BR-U08); `None` for bought units.
    pub summoner: Option<UnitId>,
    /// Tick at which a summon disappears.
    pub expires_at: Option<Tick>,
    /// Ticks until a Nester's next hatch (0 for every other kind).
    pub hatch_cd: u16,
}

/// One seat's Stronghold: its frozen kind and current evolution (BR-SK05).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrongholdState {
    pub kind: StrongholdKind,
    pub tier: u8,
    pub branch: u8,
    pub max_hp: i32,
}

/// Everything frozen at pairing: the Arcanas and the Stronghold kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loadout {
    pub arcanas: ArcanaPreset,
    pub stronghold: StrongholdKind,
}

impl Loadout {
    /// The neutral practice/lab loadout: Classic tower, no Arcana bonus.
    pub const NEUTRAL: Loadout = Loadout {
        arcanas: ArcanaPreset::NEUTRAL,
        stronghold: StrongholdKind::Classic,
    };

    /// A pre-P17-A loadout: the given preset on the Classic tower.
    pub const fn arcanas_only(arcanas: ArcanaPreset) -> Loadout {
        Loadout {
            arcanas,
            stronghold: StrongholdKind::Classic,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerState {
    pub energy: u32,
    pub offers: [UnitKind; OFFERS],
    pub stronghold_hp: i32,
    pub stronghold_cooldown: u16,
    /// Frozen kind, evolution, and max HP of this seat's Stronghold.
    pub stronghold: StrongholdState,
    /// Synergy level (0..=2) per `Faction` index.
    pub synergy: [u8; 4],
    pub last_seq: u32,
    pub rng: Pcg32,
    /// Frozen for the whole match (BR-AR05); public once paired.
    pub arcanas: ArcanaPreset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndReason {
    StrongholdDestroyed,
    TimeUp,
    Forfeit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    /// `None` is a draw.
    pub winner: Option<Seat>,
    pub reason: EndReason,
}

/// Everything that happened in a tick; clients animate from these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Spawn {
        unit: UnitId,
        seat: Seat,
        kind: UnitKind,
    },
    AttackStart {
        from: Target,
        to: Target,
    },
    Hit {
        to: Target,
        amount: i32,
    },
    Heal {
        to: UnitId,
        amount: i32,
    },
    StatusApplied {
        unit: UnitId,
    },
    Death {
        unit: UnitId,
    },
    Evolved {
        unit: UnitId,
        tier: u8,
        branch: u8,
    },
    SynergyChanged {
        seat: Seat,
        faction: Faction,
        level: u8,
    },
    PhaseChanged {
        phase: Phase,
    },
    // P17-A (BR-SK06): appended; the client swaps the tower form on this event.
    StrongholdEvolved {
        seat: Seat,
        tier: u8,
        branch: u8,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchState {
    pub tick: Tick,
    pub phase: Phase,
    pub players: [PlayerState; 2],
    /// Always sorted by id (new units get the next, larger id).
    pub units: Vec<Unit>,
    pub next_unit_id: UnitId,
    pub outcome: Option<Outcome>,
    /// Events created by intentions, returned by the next `step()`.
    #[serde(skip)]
    pub(crate) pending: Vec<Event>,
    /// Balance numbers for this match: always `CANON` online (D-33). Not
    /// serialized, so hashes and views do not depend on it.
    #[serde(skip, default = "Ruleset::canon")]
    pub(crate) rules: &'static Ruleset,
}

/// x position of a seat's Stronghold.
pub fn stronghold_x(seat: Seat) -> i32 {
    match seat {
        Seat::A => 0,
        Seat::B => content::LANE_LEN,
    }
}

impl MatchState {
    pub fn rules(&self) -> &'static Ruleset {
        self.rules
    }

    pub fn player(&self, seat: Seat) -> &PlayerState {
        &self.players[seat.index()]
    }

    pub(crate) fn player_mut(&mut self, seat: Seat) -> &mut PlayerState {
        &mut self.players[seat.index()]
    }

    pub fn unit_index(&self, id: UnitId) -> Option<usize> {
        self.units.binary_search_by_key(&id, |u| u.id).ok()
    }

    pub fn is_live(&self) -> bool {
        matches!(self.phase, Phase::Running | Phase::Overtime)
    }

    /// A seat's living conventional units (BR-U07: informative, never a cap).
    pub fn army_size(&self, seat: Seat) -> usize {
        self.units
            .iter()
            .filter(|u| u.seat == seat && u.hp > 0 && !u.kind.is_summon())
            .count()
    }

    pub fn stats_of(&self, u: &Unit) -> Stats {
        // Summons never receive Synergy, Arcanas, or the Stronghold aura
        // (BR-U08, BR-SK04, D-40).
        if u.kind.is_summon() {
            return self.rules.effective_stats(u.kind, u.tier, u.branch, 0);
        }
        let p = self.player(u.seat);
        let level = p.synergy[self.rules.def(u.kind).faction.index()];
        let sh = p.stronghold;
        let aura = self.rules.stronghold_stats(sh.kind, sh.tier, sh.branch);
        let in_range = aura.aura_bp != 0 && (u.x - stronghold_x(u.seat)).abs() <= aura.aura_range;
        let aura_bp = if in_range { aura.aura_bp } else { 0 };
        self.rules
            .stats_with_aura(u.kind, u.tier, u.branch, level, &p.arcanas, aura_bp)
    }

    /// Stats of a seat's conventional unit: its Synergy level and Arcanas.
    pub fn stats_for(&self, seat: Seat, kind: UnitKind, tier: u8, branch: u8) -> Stats {
        let p = self.player(seat);
        let level = p.synergy[self.rules.def(kind).faction.index()];
        self.rules.stats_with(kind, tier, branch, level, &p.arcanas)
    }

    /// Recompute a unit's max HP, keeping its HP ratio (GAME-DESIGN §4).
    pub(crate) fn refresh_max_hp(&mut self, idx: usize) {
        let new_max = self.stats_of(&self.units[idx]).max_hp;
        let u = &mut self.units[idx];
        if new_max != u.max_hp && u.hp > 0 {
            u.hp = scale_hp(u.hp, u.max_hp, new_max);
            u.max_hp = new_max;
        }
    }
}

/// BR-SK07/GAME-DESIGN §4: keep the HP ratio on a max-HP change, at least 1
/// while alive. i64 so the largest values cannot overflow.
pub fn scale_hp(hp: i32, old_max: i32, new_max: i32) -> i32 {
    if hp <= 0 {
        return 0;
    }
    let scaled = i64::from(hp) * i64::from(new_max) / i64::from(old_max.max(1));
    scaled.clamp(1, i64::from(i32::MAX)) as i32
}
