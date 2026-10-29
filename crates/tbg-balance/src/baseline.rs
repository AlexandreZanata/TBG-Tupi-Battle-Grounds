//! P17-A step 2: the probe behind GAME-DESIGN §10 (kills, aura coverage,
//! tower shots/kills, time-up share) on the current rules. Hit attribution
//! pairs each `Hit` with the attacker that was winding up on that target at
//! the start of the tick; splash hits inherit the last attacker. Tower
//! kills are deaths inside the firing tower's range on the tick it fired
//! (an approximation once a tower has splash).

use tbg_core::bot::Bot;
use tbg_core::content::TICK_HZ;
use tbg_core::state::{Event, MatchState, Target, Unit};
use tbg_core::{EndReason, MatchState as State, Phase, Seat, UnitKind};

use crate::report::Out;

pub const BANDS: [i32; 5] = [4_000, 6_000, 7_000, 9_000, 11_000];

#[derive(Clone, Debug, Default)]
pub struct Probe {
    pub kills: [u32; 2],
    pub shots: [u32; 2],
    pub tower_kills: [u32; 2],
    pub cap_ticks: [u32; 2],
    pub running_ticks: u32,
    /// Hits of conventional units within each band of their own Stronghold.
    pub band_hits: [[u64; 5]; 2],
    /// The same bands measured to the enemy Stronghold (probe diagnosis).
    pub enemy_band_hits: [[u64; 5]; 2],
    pub unit_hits: [u64; 2],
    pub time_up: u32,
    pub close_time_up: u32,
    pub matches: u32,
    pub ticks: u64,
}

struct Snapshot {
    units: Vec<(
        u32,
        Seat,
        UnitKind,
        i32,
        Option<(Target, u16)>,
        i32,
        i32,
        bool,
    )>,
}

fn snapshot(state: &MatchState) -> Snapshot {
    let units = state
        .units
        .iter()
        .filter(|u| u.hp > 0)
        .map(|u: &Unit| {
            let st = state.stats_of(u);
            (
                u.id,
                u.seat,
                u.kind,
                u.x,
                u.windup,
                st.damage,
                st.splash,
                u.kind.is_summon(),
            )
        })
        .collect();
    Snapshot { units }
}

/// One bot-vs-bot game on `state`'s rules, observed tick by tick.
fn play(state: &mut State, seed: u64, probe: &mut Probe) {
    let mut bots = [Bot::new(seed * 2 + 1), Bot::new(seed * 2 + 2)];
    let mut events = Vec::new();
    while state.phase != Phase::Ended {
        if state.tick > tbg_core::content::MATCH_END + 5 {
            return;
        }
        if state.tick.is_multiple_of(2) {
            for seat in Seat::BOTH {
                let view = state.view_for(seat, &events);
                if let Some(intent) = bots[seat.index()].decide(&view) {
                    let _ = state.apply_intention(seat, state.tick, intent);
                }
            }
            events.clear();
        }
        let pre = snapshot(state);
        let out = state.step();
        events.extend(out.iter().copied());
        observe(&pre, &out, state, probe);
    }
}

fn observe(pre: &Snapshot, events: &[Event], state: &MatchState, probe: &mut Probe) {
    probe.ticks += 1;
    if state.phase != Phase::Ended {
        probe.running_ticks += 1;
    }
    for seat in Seat::BOTH {
        if state.player(seat).energy >= state.rules().energy_cap {
            probe.cap_ticks[seat.index()] += 1;
        }
    }
    // Attacks that resolve this tick, in simulation order (ascending id).
    let mut queue: Vec<(Target, Seat, i32, bool)> = pre
        .units
        .iter()
        .filter(|u| matches!(u.4, Some((_, 1))))
        .map(|u| {
            let target = match u.4 {
                Some((t, _)) => t,
                None => Target::Stronghold(Seat::A),
            };
            (target, u.1, u.3, u.7)
        })
        .collect();
    queue.sort_by_key(|q| match q.0 {
        Target::Unit(id) => (0, id),
        Target::Stronghold(seat) => (1, seat.index() as u32),
    });
    let mut current: Option<(Seat, i32, bool)> = None;
    let mut tower_shot = [false; 2];
    for ev in events {
        match *ev {
            Event::AttackStart {
                from: Target::Stronghold(seat),
                ..
            } => {
                tower_shot[seat.index()] = true;
                probe.shots[seat.index()] += 1;
                current = None;
            }
            Event::AttackStart { .. } => {}
            Event::Death { unit } => {
                let Some(u) = pre.units.iter().find(|u| u.0 == unit) else {
                    continue;
                };
                if u.7 {
                    continue;
                }
                let killer = u.1.other();
                probe.kills[killer.index()] += 1;
                if tower_shot[killer.index()]
                    && (u.3 - tbg_core::state::stronghold_x(killer)).abs()
                        <= state.rules().stronghold_range
                {
                    probe.tower_kills[killer.index()] += 1;
                    tower_shot[killer.index()] = false;
                }
            }
            Event::Hit { to, amount } => {
                let matched = queue.first().filter(|q| q.0 == to).copied();
                if let Some((_, seat, x, conv)) = matched {
                    queue.remove(0);
                    current = Some((seat, x, conv));
                }
                if let Some((seat, x, conv)) = current {
                    if conv && amount > 0 {
                        let d = (x - tbg_core::state::stronghold_x(seat)).abs();
                        let weight = u64::from(amount.unsigned_abs());
                        probe.unit_hits[seat.index()] += weight;
                        let e = (x - tbg_core::state::stronghold_x(seat.other())).abs();
                        for (i, band) in BANDS.iter().enumerate() {
                            if d <= *band {
                                probe.band_hits[seat.index()][i] += weight;
                            }
                            if e <= *band {
                                probe.enemy_band_hits[seat.index()][i] += weight;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// Play `pairs` bot-vs-bot seed pairs (two games each) and aggregate.
pub fn run(rules: &'static tbg_core::Ruleset, pairs: u64, threads: usize) -> Probe {
    let jobs: Vec<(u64, bool)> = (0..pairs)
        .flat_map(|seed| [(seed, false), (seed, true)])
        .collect();
    let games = crate::runner::parallel_map(&jobs, threads, |&(seed, swapped)| {
        let mut state = MatchState::lab(seed, rules, [tbg_core::ArcanaPreset::NEUTRAL; 2]);
        if swapped {
            state.players.swap(0, 1);
        }
        let mut probe = Probe::default();
        play(&mut state, seed, &mut probe);
        probe.matches = 1;
        if let Some(o) = state.outcome {
            if o.reason == EndReason::TimeUp {
                probe.time_up = 1;
                let [a, b] = [0, 1].map(|i| state.players[i].stronghold_hp);
                if (a - b).abs() * 10 <= state.rules().stronghold_hp {
                    probe.close_time_up = 1;
                }
            }
        }
        probe
    });
    let mut probe = Probe::default();
    for g in games {
        probe.matches += g.matches;
        probe.ticks += g.ticks;
        probe.time_up += g.time_up;
        probe.close_time_up += g.close_time_up;
        probe.running_ticks += g.running_ticks;
        for i in 0..2 {
            probe.kills[i] += g.kills[i];
            probe.shots[i] += g.shots[i];
            probe.tower_kills[i] += g.tower_kills[i];
            probe.cap_ticks[i] += g.cap_ticks[i];
            probe.unit_hits[i] += g.unit_hits[i];
            for b in 0..5 {
                probe.band_hits[i][b] += g.band_hits[i][b];
                probe.enemy_band_hits[i][b] += g.enemy_band_hits[i][b];
            }
        }
    }
    probe
}

fn mean(total: u32, matches: u32) -> f64 {
    f64::from(total) / f64::from(matches.max(1))
}

pub fn text(probe: &Probe) -> String {
    let mut s = String::new();
    let games = probe.matches.max(1);
    let seconds = probe.ticks as f64 / f64::from(TICK_HZ) / f64::from(games);
    s.push_str(&format!(
        "matches: {}  mean duration: {:.1} s\n",
        probe.matches, seconds
    ));
    s.push_str(&format!(
        "time-up share: {:.1} %  ({} time-ups, {} within 10 % HP)\n",
        100.0 * f64::from(probe.time_up) / f64::from(games),
        probe.time_up,
        probe.close_time_up
    ));
    for seat in Seat::BOTH {
        let i = seat.index();
        s.push_str(&format!(
            "seat {:?}: conventional kills {:.1}  tower shots {:.1}  tower kills {:.1}\n",
            seat,
            mean(probe.kills[i], games),
            mean(probe.shots[i], games),
            mean(probe.tower_kills[i], games)
        ));
    }
    let cap: f64 = probe.cap_ticks.iter().map(|&n| f64::from(n)).sum::<f64>()
        / (2.0 * f64::from(probe.running_ticks.max(1)));
    s.push_str(&format!(
        "seat-ticks at the Energy cap: {:.1} %\n",
        cap * 100.0
    ));
    let total: u64 = probe.unit_hits.iter().sum();
    s.push_str("own conventional attack output within distance of own Stronghold:\n");
    for (i, band) in BANDS.iter().enumerate() {
        let hits: u64 = probe.band_hits.iter().map(|b| b[i]).sum();
        s.push_str(&format!(
            "  ≤ {:.0} tiles: {:.0} %\n",
            f64::from(*band) / 1_000.0,
            100.0 * hits as f64 / total.max(1) as f64
        ));
    }
    s.push_str("(same output measured to the enemy Stronghold:\n");
    for (i, band) in BANDS.iter().enumerate() {
        let hits: u64 = probe.enemy_band_hits.iter().map(|b| b[i]).sum();
        s.push_str(&format!(
            "  ≤ {:.0} tiles: {:.0} %\n",
            f64::from(*band) / 1_000.0,
            100.0 * hits as f64 / total.max(1) as f64
        ));
    }
    s.push(')');
    s
}

pub fn write(a: &crate::cli::Args, out: &Out, probe: &Probe) -> Result<(), String> {
    let text = text(probe);
    print!("{text}");
    if let Some(dir) = a.str("media") {
        std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
        std::fs::write(format!("{dir}/baseline.txt"), &text).map_err(|e| e.to_string())?;
    }
    out.write("baseline.txt", &text).map_err(|e| e.to_string())
}
