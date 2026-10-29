//! `MatchState::new` and the fixed tick, in the order fixed by
//! docs/phases/P2-core-simulation.md ("step() order").

use crate::arcana::ArcanaPreset;
use crate::content::{self, MATCH_END, OVERTIME_START, RUNNING_START};
use crate::rng::Pcg32;
use crate::ruleset::{Ruleset, CANON};
use crate::state::{
    EndReason, Event, Loadout, MatchState, Outcome, Phase, PlayerState, StrongholdState,
};
use crate::types::Seat;
use crate::{combat, shop, summon, synergy};

impl MatchState {
    /// A match without Arcanas (tests and the lab's neutral baseline).
    pub fn new(seed: u64) -> MatchState {
        MatchState::with_rules(seed, &CANON)
    }

    /// The online match: each seat's frozen loadout (BR-AR05, BR-SK01).
    pub fn with_loadouts(seed: u64, loadouts: [Loadout; 2]) -> MatchState {
        MatchState::lab(seed, &CANON, loadouts)
    }

    /// The pre-P17-A entry point: Classic towers, one frozen preset per seat.
    pub fn with_arcanas(seed: u64, arcanas: [ArcanaPreset; 2]) -> MatchState {
        MatchState::lab(seed, &CANON, arcanas.map(Loadout::arcanas_only))
    }

    /// A match on another ruleset: the offline balance lab only (D-33).
    pub fn with_rules(seed: u64, rules: &'static Ruleset) -> MatchState {
        MatchState::lab(seed, rules, [Loadout::NEUTRAL; 2])
    }

    /// Any ruleset and loadouts: the lab's experiments (D-33, D-40, D-41).
    pub fn lab(seed: u64, rules: &'static Ruleset, loadouts: [Loadout; 2]) -> MatchState {
        let player = |i: usize| {
            let loadout = loadouts[i];
            let mut rng = Pcg32::new(seed, i as u64 + 1);
            let stats = rules.stronghold_stats(loadout.stronghold, 0, 0);
            PlayerState {
                energy: rules.energy_start,
                offers: shop::initial_offers(&mut rng),
                stronghold_hp: stats.max_hp,
                stronghold_cooldown: 0,
                stronghold: StrongholdState {
                    kind: loadout.stronghold,
                    tier: 0,
                    branch: 0,
                    max_hp: stats.max_hp,
                },
                synergy: [0; 4],
                last_seq: 0,
                rng,
                arcanas: loadout.arcanas,
            }
        };
        MatchState {
            tick: 0,
            phase: Phase::Countdown,
            players: [0, 1].map(player),
            units: Vec::new(),
            next_unit_id: 1,
            outcome: None,
            pending: Vec::new(),
            rules,
        }
    }

    /// Advance exactly one tick and return its events.
    pub fn step(&mut self) -> Vec<Event> {
        let mut ev = std::mem::take(&mut self.pending);
        if self.phase == Phase::Ended {
            return ev;
        }
        self.advance_phase(&mut ev);
        if self.phase != Phase::Ended {
            self.regen_energy();
            shop::rotate(self);
            synergy::update(self, &mut ev);
            combat::tick_timers(self);
            summon::expire(self);
            summon::hatch(self, &mut ev);
            combat::run_units(self, &mut ev);
            combat::stronghold_fire(self, &mut ev);
            combat::remove_dead(self, &mut ev);
            self.check_strongholds(&mut ev);
        }
        self.tick += 1;
        ev
    }

    /// The seat gives up (or its reconnect window expired): the other wins.
    pub fn forfeit(&mut self, seat: Seat) {
        if self.phase == Phase::Ended {
            return;
        }
        let mut ev = Vec::new();
        self.end(Some(seat.other()), EndReason::Forfeit, &mut ev);
        self.pending.extend(ev);
    }

    /// FNV-1a 64 over the serialized state (determinism checks).
    pub fn hash(&self) -> u64 {
        let bytes = postcard::to_allocvec(self).unwrap_or_default();
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    fn advance_phase(&mut self, ev: &mut Vec<Event>) {
        if self.tick == RUNNING_START {
            self.phase = Phase::Running;
            ev.push(Event::PhaseChanged {
                phase: Phase::Running,
            });
        } else if self.tick == OVERTIME_START || self.tick == MATCH_END {
            // BR-SK08: compare remaining HP ratios by integer cross-multiply,
            // so different max HP and a last-tick evolution stay fair.
            let p = &self.players;
            let lhs = i64::from(p[0].stronghold_hp) * i64::from(p[1].stronghold.max_hp);
            let rhs = i64::from(p[1].stronghold_hp) * i64::from(p[0].stronghold.max_hp);
            if lhs != rhs {
                let winner = if lhs > rhs { Seat::A } else { Seat::B };
                self.end(Some(winner), EndReason::TimeUp, ev);
            } else if self.tick == MATCH_END {
                self.end(None, EndReason::TimeUp, ev);
            } else {
                self.phase = Phase::Overtime;
                ev.push(Event::PhaseChanged {
                    phase: Phase::Overtime,
                });
            }
        }
    }

    fn regen_energy(&mut self) {
        let (regen, overtime) = match self.phase {
            Phase::Running => (self.rules.regen_running, false),
            Phase::Overtime => (self.rules.regen_overtime, true),
            _ => return,
        };
        let cap = self.rules.energy_cap;
        for p in &mut self.players {
            let sh = p.stronghold;
            let tithe = self
                .rules
                .stronghold_stats(sh.kind, sh.tier, sh.branch)
                .tithe;
            // BR-SK03: the Tithe doubles in overtime; the cap discards excess.
            let tithe = if overtime { tithe * 2 } else { tithe };
            p.energy = (p.energy + regen + tithe).min(cap);
        }
    }

    fn check_strongholds(&mut self, ev: &mut Vec<Event>) {
        let [a, b] = [0, 1].map(|i| self.players[i].stronghold_hp <= 0);
        let winner = match (a, b) {
            (false, false) => return,
            (true, true) => None,
            (true, false) => Some(Seat::B),
            (false, true) => Some(Seat::A),
        };
        self.end(winner, EndReason::StrongholdDestroyed, ev);
    }

    fn end(&mut self, winner: Option<Seat>, reason: EndReason, ev: &mut Vec<Event>) {
        self.outcome = Some(Outcome { winner, reason });
        self.phase = Phase::Ended;
        ev.push(Event::PhaseChanged {
            phase: Phase::Ended,
        });
    }
}

/// Ticks left in the current phase (0 once ended).
pub fn phase_ticks_left(state: &MatchState) -> u32 {
    match state.phase {
        Phase::Countdown => RUNNING_START - state.tick,
        Phase::Running => OVERTIME_START.saturating_sub(state.tick),
        Phase::Overtime => content::MATCH_END.saturating_sub(state.tick),
        Phase::Ended => 0,
    }
}
