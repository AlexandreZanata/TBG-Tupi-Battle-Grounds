//! Parallel, order-stable match runner (P16-C step 4). Workers take the next
//! job index from an atomic counter; results are re-ordered by index, so the
//! output is byte-identical for any thread count (contract C3).

use std::sync::atomic::{AtomicUsize, Ordering};

use tbg_core::headless::{self, Moment};
use tbg_core::{
    ArcanaPreset, Loadout, MatchState, PlayerIntention, Ruleset, Seat, StrongholdKind,
};

use crate::metrics::{observe_tick, participant, MatchResult, Side, Tracker};
use crate::policy::{Controller, Policy};

/// Two participants on one ruleset. Participant 0 is "the row" in reports.
#[derive(Clone, Copy, Debug)]
pub struct Matchup {
    pub rules: &'static Ruleset,
    pub policies: [Policy; 2],
    /// Views between decisions per participant.
    pub reaction: [u32; 2],
    /// Arcana preset per participant (it follows the participant on a swap).
    pub arcanas: [ArcanaPreset; 2],
    /// Stronghold kind per participant (it follows the participant on a swap).
    pub strongholds: [StrongholdKind; 2],
}

/// Map `f` over `items` on `threads` workers; results in item order.
pub fn parallel_map<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    f: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let mut out: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.max(1))
            .map(|_| {
                scope.spawn(|| {
                    let mut local = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else { break };
                        local.push((i, f(item)));
                    }
                    local
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| {
                // A panicking job must fail the run, never shift results.
                w.join().unwrap_or_else(|e| std::panic::resume_unwind(e))
            })
            .collect()
    });
    out.sort_unstable_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, r)| r).collect()
}

/// One game. `swapped` puts participant 1 on seat A; each participant keeps
/// its own Shop stream and policy seed in both games of a pair.
pub fn play(m: &Matchup, seed: u64, swapped: bool) -> MatchResult {
    let loadouts = [0, 1].map(|i| Loadout {
        arcanas: m.arcanas[i],
        stronghold: m.strongholds[i],
    });
    let mut state = MatchState::lab(seed, m.rules, loadouts);
    let seat_a = usize::from(swapped);
    if swapped {
        state.players.swap(0, 1);
    }
    let mut ctl: [Controller; 2] = std::array::from_fn(|p| {
        Controller::new(
            m.policies[p],
            m.rules,
            seed.wrapping_mul(4) + p as u64 + 1,
            m.reaction[p],
        )
    });
    let mut sides: [Side; 2] = Default::default();
    let mut hp = None;
    let mut tracker = Tracker::new(&state);
    let ended = headless::play(
        &mut state,
        |seat, view| ctl[participant(seat, seat_a)].decide(view),
        |moment| match moment {
            Moment::Intention {
                seat,
                view,
                intent,
                result: Ok(()),
            } => {
                let side = &mut sides[participant(seat, seat_a)];
                match intent {
                    PlayerIntention::Purchase { offer } => {
                        let kind = view.offers[usize::from(offer)];
                        side.purchases[kind as usize] += 1;
                        let cost = m.rules.def(kind).cost;
                        side.unit_energy += cost;
                        tracker.spent[seat.index()] += cost;
                    }
                    PlayerIntention::Evolve { unit, branch } => {
                        if let Some(u) = view.units.iter().find(|u| u.id == unit) {
                            side.evolutions[u.kind as usize][usize::from(branch.min(1))] += 1;
                            let cost = m.rules.evolve_cost[usize::from(u.tier)];
                            side.unit_energy += cost;
                            tracker.spent[seat.index()] += cost;
                        }
                    }
                    PlayerIntention::EvolveStronghold { .. } => {
                        let sh = view.strongholds[seat.index()];
                        let cost = m.rules.stronghold_evolve_cost[usize::from(sh.tier)];
                        side.tower_energy += cost;
                        side.first_evo_tick.get_or_insert(view.tick);
                        tracker.spent[seat.index()] += cost;
                    }
                }
            }
            Moment::Intention { .. } => {}
            Moment::Stepped { state, events } => {
                observe_tick(state, events, seat_a, &mut sides, &mut hp, &mut tracker)
            }
        },
    );
    assert!(ended, "match {seed} did not end: simulation bug");
    let outcome = state.outcome.expect("an ended match has an outcome");
    for seat in Seat::BOTH {
        let p = participant(seat, seat_a);
        let sh = state.player(seat).stronghold;
        sides[p].end_hp = state.player(seat).stronghold_hp;
        sides[p].end_max_hp = sh.max_hp;
        let gain = i64::from(sh.max_hp) - i64::from(state.rules().stronghold_hp);
        sides[p].hp_preserved = gain * i64::from(sides[p].end_hp.max(0)) / i64::from(sh.max_hp.max(1));
    }
    MatchResult {
        winner: outcome.winner.map(|w: Seat| participant(w, seat_a)),
        reason: outcome.reason,
        ticks: state.tick,
        hp_at_checkpoint: hp,
        sides,
        seat_a,
    }
}

/// Both games of every seed for every matchup: `[matchup][seed] -> pair`.
pub fn run_pairs(
    matchups: &[Matchup],
    seeds: std::ops::Range<u64>,
    threads: usize,
) -> Vec<Vec<[MatchResult; 2]>> {
    let jobs: Vec<(usize, u64)> = (0..matchups.len())
        .flat_map(|m| seeds.clone().map(move |s| (m, s)))
        .collect();
    let pairs = parallel_map(&jobs, threads, |&(m, s)| {
        [play(&matchups[m], s, false), play(&matchups[m], s, true)]
    });
    let per = (seeds.end - seeds.start) as usize;
    let mut it = pairs.into_iter();
    (0..matchups.len())
        .map(|_| it.by_ref().take(per).collect())
        .collect()
}
