//! Reproducible offline audit probes; reuse the existing lab and simulation.

use std::{env, fs, path::Path, time::Instant};
use tbg_balance::value::{
    estimate,
    measure::{Observer, Snapshot},
};
use tbg_balance::{
    arcanas, duels, gate, meta,
    policy::Policy,
    report,
    runner::{self, Matchup, Setup},
    stats,
};
use tbg_core::{ArcanaPreset, Event, Faction, Ruleset, Seat, Target};

fn leak(r: Ruleset) -> &'static Ruleset {
    Box::leak(Box::new(r))
}

fn suite(
    rules: &'static Ruleset,
    arcana: ArcanaPreset,
    pairs: u64,
    start: u64,
    scope: gate::Scope,
) -> gate::Results {
    let list = gate::matchups(scope);
    let ms: Vec<_> = list
        .iter()
        .map(|&(a, b)| Matchup {
            rules,
            policies: [a, b],
            reaction: [5; 2],
            setup: Setup::None,
            arcanas: [arcana; 2],
        })
        .collect();
    list.into_iter()
        .zip(runner::run_pairs(&ms, start..start + pairs, 16))
        .collect()
}

fn summary(
    results: &gate::Results,
    dir: &Path,
    label: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    // Legacy intervals are printed for reproducibility, not endorsed for pooled rows.
    fs::write(
        dir.join(format!("{label}-gate.txt")),
        report::table(&gate::rows(results, None, 2000)),
    )?;
    let (ps, matrix) = gate::payoff(results);
    let mix = meta::nash(&matrix, gate::NASH_ITERATIONS);
    fs::write(
        dir.join(format!("{label}-payoff.csv")),
        report::payoff_csv(&ps, &matrix, &mix),
    )?;
    let strategic = Policy::strategic();
    let sets: Vec<_> = results
        .iter()
        .filter(|((a, b), _)| strategic.contains(a) && strategic.contains(b))
        .map(|(_, v)| v)
        .collect();
    let pairs = sets.first().map_or(0, |v| v.len());
    let mut clusters = Vec::new();
    let (mut total, mut reached, mut eligible, mut recovered) = (0, 0, 0, 0);
    for i in 0..pairs {
        let (mut n, mut d) = (0., 0.);
        for set in &sets {
            for game in &set[i] {
                total += 1;
                reached += usize::from(game.hp_at_checkpoint.is_some());
                if let Some(c) = game.comeback() {
                    eligible += 1;
                    recovered += usize::from(c);
                    n += f64::from(u8::from(c));
                    d += 1.;
                }
            }
        }
        clusters.push((n, d));
    }
    let e = stats::ratio(&clusters, 2000, 91);
    println!("{label}: games={total}, checkpoint={reached}, eligible={eligible}, recovered={recovered}, comeback={:.4} [{:.4},{:.4}] (cluster=seed across matchups)",e.mean,e.lo,e.hi);
    let values = meta::against(&matrix, &mix);
    println!(
        "{label}: support={}, best_response_score={:.5}",
        meta::support(&mix),
        values.into_iter().fold(0., f64::max)
    );
    for (p, w) in ps.iter().zip(mix) {
        if w >= 0.01 {
            println!("{label}: {} nash={w:.5}", p.name());
            let mut bought = [0u64; 11];
            let mut evolutions = 0u64;
            for (&(a, b), games) in results {
                for (side, policy) in [a, b].iter().enumerate() {
                    if policy != p {
                        continue;
                    }
                    for game in games.iter().flatten() {
                        for (i, n) in game.sides[side].purchases.iter().enumerate() {
                            bought[i] += u64::from(*n);
                        }
                        evolutions += game.sides[side]
                            .evolutions
                            .iter()
                            .flatten()
                            .map(|&n| u64::from(n))
                            .sum::<u64>();
                    }
                }
            }
            println!(
                "{label}: {} purchases_in_ALL_matchups={bought:?} evolutions={evolutions}",
                p.name()
            );
        }
    }
    Ok(())
}

fn ablations(pairs: u64, start: u64) {
    let canon = Ruleset::canon();
    let mut variants = vec![("canon", canon.clone())];
    let mut add = |name, f: fn(&mut Ruleset)| {
        let mut r = canon.clone();
        f(&mut r);
        variants.push((name, r));
    };
    add("machines_synergy_zero", |r| {
        r.synergies[Faction::Machines.index()].1 = [0; 2]
    });
    add("plants_synergy_zero", |r| {
        r.synergies[Faction::Plants.index()].1 = [0; 2]
    });
    add("all_synergy_zero", |r| {
        for (_, bp) in &mut r.synergies {
            *bp = [0; 2];
        }
    });
    add("siege_splash_zero", |r| {
        r.units[tbg_core::UnitKind::SiegeWalker as usize].splash = 0
    });
    add("siege_hp_560", |r| {
        r.units[tbg_core::UnitKind::SiegeWalker as usize].hp = 560
    });
    add("siege_range_5500", |r| {
        r.units[tbg_core::UnitKind::SiegeWalker as usize].range = 5500
    });
    add("bloom_heal_48", |r| {
        r.units[tbg_core::UnitKind::Bloomkeeper as usize].heal = 48
    });
    add("root_damage_24", |r| {
        r.units[tbg_core::UnitKind::Rootcaller as usize].damage = 24
    });
    add("evolve_t2_1800", |r| r.evolve_cost[1] = 1800);
    add("cap_4800", |r| r.energy_cap = 4800);
    add("stronghold_damage_65", |r| r.stronghold_damage = 65);
    let matchups = [
        [Policy::Faction(Faction::Machines), Policy::Bot],
        [
            Policy::Faction(Faction::Machines),
            Policy::Faction(Faction::Plants),
        ],
        [Policy::Saver, Policy::Bot],
        [Policy::Heavy, Policy::Bot],
        [Policy::Favor(tbg_core::UnitKind::Rootcaller), Policy::Bot],
        [Policy::Favor(tbg_core::UnitKind::Bloomkeeper), Policy::Bot],
    ];
    println!("variant,policy_a,policy_b,score,lo,hi,delta,delta_lo,delta_hi");
    let mut baseline: Vec<Vec<[tbg_balance::metrics::MatchResult; 2]>> = Vec::new();
    for (name, r) in variants {
        let rules = leak(r);
        let ms: Vec<_> = matchups
            .iter()
            .map(|&policies| Matchup {
                rules,
                policies,
                reaction: [5; 2],
                setup: Setup::None,
                arcanas: [ArcanaPreset::DEFAULT; 2],
            })
            .collect();
        let results = runner::run_pairs(&ms, start..start + pairs, 16);
        for (i, games) in results.iter().enumerate() {
            let s: Vec<_> = games
                .iter()
                .map(|g| (g[0].score(0) + g[1].score(0)) / 2.)
                .collect();
            let e = stats::mean(&s, 2000, 40 + i as u64);
            let delta = estimate::paired_delta(
                if name == "canon" { games } else { &baseline[i] },
                games,
                0,
            );
            println!(
                "{name},{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6}",
                matchups[i][0].name(),
                matchups[i][1].name(),
                e.mean,
                e.lo,
                e.hi,
                delta.mean,
                delta.lo,
                delta.hi
            );
        }
        if name == "canon" {
            baseline = results;
        }
    }
}

fn presets(pairs: u64, start: u64) {
    let mut fixtures = vec![
        ("neutral", ArcanaPreset::NEUTRAL),
        ("default", ArcanaPreset::DEFAULT),
    ];
    fixtures.extend(
        arcanas::NAMED
            .into_iter()
            .map(|(n, r)| (n, ArcanaPreset::complete(r).expect("valid named fixture"))),
    );
    let policies = [
        Policy::Bot,
        Policy::Saver,
        Policy::Heavy,
        Policy::Faction(Faction::Plants),
        Policy::Favor(tbg_core::UnitKind::SiegeWalker),
        Policy::Favor(tbg_core::UnitKind::BoneBrute),
    ];
    println!("preset,policy_a,policy_b,score,lo,hi");
    for (name, preset) in fixtures {
        let ms: Vec<_> = policies
            .iter()
            .map(|&a| Matchup {
                rules: Ruleset::canon(),
                policies: [a, Policy::Faction(Faction::Machines)],
                reaction: [5; 2],
                setup: Setup::None,
                arcanas: [preset, ArcanaPreset::DEFAULT],
            })
            .collect();
        for (p, g) in policies
            .iter()
            .zip(runner::run_pairs(&ms, start..start + pairs, 16))
        {
            let v: Vec<_> = g
                .iter()
                .map(|p| (p[0].score(0) + p[1].score(0)) / 2.)
                .collect();
            let e = stats::mean(&v, 2000, 71);
            println!(
                "{name},{},faction-machines,{:.6},{:.6},{:.6}",
                p.name(),
                e.mean,
                e.lo,
                e.hi
            );
        }
    }
}

fn observer_canaries() {
    let before = Snapshot {
        tick: 100,
        units: vec![(1, Seat::A, 50, false, false)],
        strongholds: [4500; 2],
    };
    let after = Snapshot {
        tick: 101,
        units: vec![(1, Seat::A, 30, false, false)],
        strongholds: [4500; 2],
    };
    let events = [
        Event::Hit {
            to: Target::Unit(1),
            amount: 40,
        },
        Event::Heal { to: 1, amount: 20 },
    ];
    let mut o = Observer::default();
    o.observe(&before, &after, &events);
    println!("same_tick_hit_heal: physical_damage=40 physical_overkill=0 measured_damage={} measured_overkill={} healing={}",o.metrics[1].unit_damage,o.metrics[1].overkill,o.metrics[0].healing);
    let after = Snapshot {
        tick: 101,
        units: vec![],
        strongholds: [4500; 2],
    };
    let mut o = Observer::default();
    o.observe(&before, &after, &[Event::Death { unit: 1 }]);
    println!(
        "expiry_without_hit: physical_damage=0 measured_damage={}",
        o.metrics[1].unit_damage
    );
    let p = estimate::ShadowPoint {
        tick: 600,
        lambda: 0.001,
        lo: -0.01,
        hi: 0.012,
    };
    println!("uncertain_lambda: {:?}", estimate::reference_lambda(&[p]));
}

fn root_canary() {
    use tbg_core::{content::RUNNING_START, MatchState, Phase, Status, UnitKind};
    for (tier, branch) in [(0, 0), (1, 0), (2, 1)] {
        for reverse in [false, true] {
            let mut s = MatchState::new(0);
            s.tick = RUNNING_START;
            s.phase = Phase::Running;
            let order = if reverse {
                [UnitKind::Archer, UnitKind::Rootcaller]
            } else {
                [UnitKind::Rootcaller, UnitKind::Archer]
            };
            for kind in order {
                let root = kind == UnitKind::Rootcaller;
                s.lab_spawn_at(
                    if root { Seat::A } else { Seat::B },
                    kind,
                    if root { tier } else { 0 },
                    if root { branch } else { 0 },
                    if root { 6000 } else { 9000 },
                );
            }
            // Artificial endurance isolates action denial, not match winning power.
            for u in &mut s.units {
                u.hp = 1_000_000;
                u.max_hp = 1_000_000;
            }
            let (mut hits, mut starts, mut rooted, mut longest, mut episode) = (0, 0, 0, 0, 0);
            let root_id = s
                .units
                .iter()
                .find(|u| u.kind == UnitKind::Rootcaller)
                .unwrap()
                .id;
            let archer_id = s
                .units
                .iter()
                .find(|u| u.kind == UnitKind::Archer)
                .unwrap()
                .id;
            for t in 0..1000 {
                let events = s.step();
                if t < 200 {
                    continue;
                }
                for e in events {
                    match e {
                        Event::AttackStart {
                            from: Target::Unit(id),
                            ..
                        } if id == archer_id => starts += 1,
                        Event::Hit {
                            to: Target::Unit(id),
                            ..
                        } if id == root_id => hits += 1,
                        _ => {}
                    }
                }
                let r = s
                    .units
                    .iter()
                    .find(|u| u.id == archer_id)
                    .is_some_and(|u| matches!(u.status, Status::Rooted { .. }));
                if r {
                    rooted += 1;
                    episode += 1;
                    longest = longest.max(episode);
                } else {
                    episode = 0;
                }
            }
            println!("root_canary tier={tier} branch={branch} reversed_ids={reverse}: archer_starts={starts} completed_hits={hits} rooted_ticks={rooted}/800 longest_root={longest}");
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("default");
    let pairs = args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(512);
    let start = args
        .get(3)
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(2_000_000);
    let dir = Path::new(
        args.get(4)
            .map(String::as_str)
            .unwrap_or("target/balance/p16d-audit/probe"),
    );
    fs::create_dir_all(dir)?;
    let now = Instant::now();
    eprintln!(
        "mode={mode} pairs={pairs} seeds={start}..{} threads=16 head={} fingerprint={:016x}",
        start + pairs,
        report::git_head(),
        report::fingerprint(Ruleset::canon())
    );
    match mode {
        "default" => summary(
            &suite(
                Ruleset::canon(),
                ArcanaPreset::DEFAULT,
                pairs,
                start,
                gate::Scope::Full,
            ),
            dir,
            "default",
        )?,
        "neutral" => summary(
            &suite(
                Ruleset::canon(),
                ArcanaPreset::NEUTRAL,
                pairs,
                start,
                gate::Scope::Full,
            ),
            dir,
            "neutral",
        )?,
        "ablations" => ablations(pairs, start),
        "presets" => presets(pairs, start),
        "duels" => {
            let mut r = Ruleset::canon().clone();
            for (_, bp) in &mut r.synergies {
                *bp = [0; 2];
            }
            let m = duels::matrix(&r, 16);
            print!("{}", report::duel_summary(&m, &r));
            fs::write(dir.join("duels-no-synergy.csv"), report::duels_csv(&m, &r))?;
        }
        "canaries" => observer_canaries(),
        "root" => root_canary(),
        "packages" => {
            for name in ["control", "conservative", "no_splash"] {
                let mut r = Ruleset::canon().clone();
                if name == "conservative" {
                    r.units[tbg_core::UnitKind::SiegeWalker as usize].hp = 560;
                    r.units[tbg_core::UnitKind::Bloomkeeper as usize].heal = 48;
                }
                if name == "no_splash" {
                    r.units[tbg_core::UnitKind::SiegeWalker as usize].splash = 0;
                }
                summary(
                    &suite(
                        leak(r),
                        ArcanaPreset::DEFAULT,
                        pairs,
                        start,
                        gate::Scope::Full,
                    ),
                    dir,
                    name,
                )?;
            }
        }
        _ => return Err(format!("unknown probe mode {mode}").into()),
    }
    eprintln!("wall_s={:.3}", now.elapsed().as_secs_f64());
    Ok(())
}
