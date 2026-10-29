//! What one lab match produced (P16-C step 7), per participant rather than
//! per seat, so a pair of seat-swapped games compares like with like.

use tbg_core::content::{BP, RUNNING_START, TICK_HZ};
use tbg_core::state::{Event, Target};
use tbg_core::{EndReason, MatchState, Phase, Seat, ALL_KINDS};

pub const KINDS: usize = ALL_KINDS.len();
/// The comeback checkpoint: 2:00 of play (GAME-DESIGN §6).
pub const CHECKPOINT: u32 = RUNNING_START + 120 * TICK_HZ;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Side {
    pub purchases: [u16; KINDS],
    /// Evolutions per kind and branch (both tiers).
    pub evolutions: [[u16; 2]; KINDS],
    pub max_army: u16,
    /// Energy spent on units and on the Stronghold (sub-energy).
    pub unit_energy: u32,
    pub tower_energy: u32,
    /// Tithe actually credited (cap already applied), sub-energy.
    pub tithe: u32,
    /// The part above the kind's base Tithe: what Royal Mint adds, sub-energy.
    pub tithe_extra: u32,
    /// Damage the Stronghold dealt, kills, and the part wasted on overkill.
    pub tower_damage: u64,
    pub tower_kills: u16,
    pub tower_overkill: u64,
    /// Conventional units' damage, and the Command aura's part of it.
    pub unit_damage: u64,
    pub aura_extra: u64,
    /// Tick of the first Stronghold evolution.
    pub first_evo_tick: Option<u32>,
    /// End-of-match Stronghold HP, max HP, and HP preserved by max-HP gains.
    pub end_hp: i32,
    pub end_max_hp: i32,
    pub hp_preserved: i64,
}

impl Side {
    /// Strict purchase-majority faction index, if any (ties are mixed).
    /// Factions are identity, never tuned, so the canonical table is right.
    pub fn majority(&self) -> Option<usize> {
        let mut counts = [0u32; 4];
        for k in ALL_KINDS {
            counts[tbg_core::content::def(k).faction.index()] +=
                u32::from(self.purchases[k as usize]);
        }
        let top = *counts.iter().max()?;
        (top > 0 && counts.iter().filter(|&&c| c == top).count() == 1)
            .then(|| counts.iter().position(|&c| c == top))
            .flatten()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchResult {
    /// Participant index of the winner; `None` is a draw.
    pub winner: Option<usize>,
    pub reason: EndReason,
    pub ticks: u32,
    /// Stronghold HP per participant at 2:00 (if the match got there).
    pub hp_at_checkpoint: Option<[i32; 2]>,
    pub sides: [Side; 2],
    /// Participant playing seat A.
    pub seat_a: usize,
}

impl MatchResult {
    /// Win 1, draw ½, loss 0 for a participant.
    pub fn score(&self, participant: usize) -> f64 {
        match self.winner {
            Some(w) if w == participant => 1.0,
            Some(_) => 0.0,
            None => 0.5,
        }
    }

    /// The participant behind at 2:00 won.
    pub fn comeback(&self) -> Option<bool> {
        let hp = self.hp_at_checkpoint?;
        let w = self.winner?;
        (hp[0] != hp[1]).then_some(hp[w] < hp[1 - w])
    }
}

/// Participant index of a seat.
pub fn participant(seat: Seat, seat_a: usize) -> usize {
    match seat {
        Seat::A => seat_a,
        Seat::B => 1 - seat_a,
    }
}

/// What the previous tick looked like: positions and windups for attack
/// attribution, energy for Tithe accounting, and HP for overkill.
#[derive(Default)]
pub struct Tracker {
    prev_units: Vec<(u32, Seat, i32, i32, Option<Target>)>,
    prev_energy: [u32; 2],
    /// Costs of intentions applied since the last tick.
    pub spent: [u32; 2],
}

impl Tracker {
    pub fn new(state: &MatchState) -> Tracker {
        let mut t = Tracker::default();
        t.observe_units(state);
        t.prev_energy = [0, 1].map(|i| state.players[i].energy);
        t
    }

    fn observe_units(&mut self, state: &MatchState) {
        self.prev_units = state
            .units
            .iter()
            .filter(|u| u.hp > 0)
            .map(|u| {
                let target = u.windup.and_then(|(t, ticks)| (ticks == 1).then_some(t));
                (u.id, u.seat, u.x, u.hp, target)
            })
            .collect();
    }

    fn hp_of(&self, id: u32) -> Option<i32> {
        self.prev_units
            .iter()
            .find(|u| u.0 == id)
            .map(|u| u.3)
    }
}

/// Track army size, checkpoint, income, and combat attribution after each tick.
pub fn observe_tick(
    state: &MatchState,
    events: &[Event],
    seat_a: usize,
    sides: &mut [Side; 2],
    hp: &mut Option<[i32; 2]>,
    tracker: &mut Tracker,
) {
    for seat in Seat::BOTH {
        let p = participant(seat, seat_a);
        let army = state.army_size(seat).min(usize::from(u16::MAX)) as u16;
        sides[p].max_army = sides[p].max_army.max(army);
        // Income actually credited: delta + spending, minus base regen.
        let energy = state.player(seat).energy;
        let gained = energy
            .saturating_add(tracker.spent[seat.index()])
            .saturating_sub(tracker.prev_energy[seat.index()]);
        let base = match state.phase {
            Phase::Running => state.rules().regen_running,
            Phase::Overtime => state.rules().regen_overtime,
            _ => 0,
        };
        let credited = gained.saturating_sub(base).min(100);
        sides[p].tithe = sides[p].tithe.saturating_add(credited);
        let sh = state.player(seat).stronghold;
        let kind_tithe = state
            .rules()
            .stronghold_stats(sh.kind, 0, 0)
            .tithe;
        let overtime = u32::from(state.phase == Phase::Overtime);
        let base_tithe = kind_tithe * (1 + overtime);
        sides[p].tithe_extra = sides[p]
            .tithe_extra
            .saturating_add(credited.saturating_sub(base_tithe));
        tracker.prev_energy[seat.index()] = energy;
    }
    attribute_hits(state, events, seat_a, sides, tracker);
    tracker.observe_units(state);
    tracker.spent = [0; 2];
    if state.tick == CHECKPOINT {
        let mut v = [0; 2];
        for seat in Seat::BOTH {
            v[participant(seat, seat_a)] = state.player(seat).stronghold_hp;
        }
        *hp = Some(v);
    }
}

/// Pair each hit with the attacker that was winding up on it at the start of
/// the tick; tower hits and their splash come from the tower's `AttackStart`.
fn attribute_hits(
    state: &MatchState,
    events: &[Event],
    seat_a: usize,
    sides: &mut [Side; 2],
    tracker: &Tracker,
) {
    let mut queue: Vec<(Target, Seat, i32)> = tracker
        .prev_units
        .iter()
        .filter_map(|u| u.4.map(|target| (target, u.1, u.2)))
        .collect();
    // Summons take no aura but their damage is simply not our concern here.
    let mut current: Option<(Seat, i32)> = None;
    let mut tower = [false; 2];
    for ev in events {
        match *ev {
            Event::AttackStart {
                from: Target::Stronghold(seat),
                ..
            } => {
                tower = [false; 2];
                tower[seat.index()] = true;
            }
            Event::AttackStart { .. } => {}
            Event::Hit { to, amount } => {
                if tower[0] || tower[1] {
                    let seat = if tower[0] { Seat::A } else { Seat::B };
                    record_tower_hit(seat, to, amount, seat_a, sides, tracker);
                    continue;
                }
                let matched = queue.first().filter(|q| q.0 == to).copied();
                if let Some((_, seat, x)) = matched {
                    queue.remove(0);
                    current = Some((seat, x));
                }
                let Some((seat, x)) = current else { continue };
                let p = participant(seat, seat_a);
                sides[p].unit_damage += amount.max(0) as u64;
                let sh = state.player(seat).stronghold;
                let aura = state
                    .rules()
                    .stronghold_stats(sh.kind, sh.tier, sh.branch);
                if aura.aura_bp > 0
                    && (x - tbg_core::state::stronghold_x(seat)).abs() <= aura.aura_range
                {
                    let full = i64::from(amount.max(0));
                    let extra = full - full * BP / (BP + i64::from(aura.aura_bp));
                    sides[p].aura_extra += extra.max(0) as u64;
                }
            }
            _ => {}
        }
    }
}

fn record_tower_hit(
    seat: Seat,
    to: Target,
    amount: i32,
    seat_a: usize,
    sides: &mut [Side; 2],
    tracker: &Tracker,
) {
    let p = participant(seat, seat_a);
    let Target::Unit(id) = to else { return };
    let before = tracker.hp_of(id).unwrap_or(amount);
    let dealt = i64::from(before.min(amount.max(0)));
    sides[p].tower_damage += dealt as u64;
    if amount >= before {
        sides[p].tower_kills = sides[p].tower_kills.saturating_add(1);
        sides[p].tower_overkill += (amount - before).max(0) as u64;
    }
}
