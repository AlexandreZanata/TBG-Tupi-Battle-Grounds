// EXPERIMENTAL M-78 (owner trial, 2026-11-05): temporary lane-flow measurement
// harness. Not canon and not committed; delete this file together with
// sim/lane_flow.rs to remove the experiment cleanly.
//! Measures lane advance readability on a six-minute ten-bot match.
use std::collections::HashMap;

use tbg_moba_core::{
    geom::Pos,
    host,
    state::{Activity, Brain, MobaMatch},
    types::{Side, UnitKind},
};

fn lane_marcher(u: &tbg_moba_core::state::Unit) -> bool {
    u.mobile()
        && u.fx.carrier == 0
        && matches!(u.brain, Brain::Lane { .. })
        && u.target == 0
        && matches!(u.activity, Activity::Advance)
}

#[derive(Default, Clone, Copy)]
struct Window {
    ticks: u64,
    queue_ticks: u64,
    waypoints: u64,
    moving: u64,
    aba: u64,
    reversals: u64,
    big_reversals: u64,
    stance_changes: u64,
    lane_ticks: u64,
    attack_motion: u64,
    deep_overlap_ticks: u64,
    overlap_ticks: u64,
}

fn main() {
    let mut game = MobaMatch::new(11);
    let mut windows = vec![Window::default(); 12];
    let mut last: HashMap<u32, (Pos, Option<Pos>, Activity)> = HashMap::new();
    let mut pose: HashMap<u32, Pos> = HashMap::new();
    let mut moving = 0u64;
    let mut tremor = 0u64;
    let mut reversals = 0u64;
    let mut big_reversals = 0u64;
    let mut stance_changes = 0u64;
    let mut lane_ticks = 0u64;
    let mut attack_motion = 0u64;
    let mut deep_overlap_ticks = 0u64;
    let mut overlap_ticks = 0u64;
    let mut max_overlap = 0i64;
    let mut samples: Vec<(u32, u32, i64, i32, i32, i32, i32, String, String)> = Vec::new();
    let mut rev_samples: Vec<String> = Vec::new();
    let mut bridge_crowd_max = 0usize;
    let mut queue_ticks = 0u64;
    let mut waypoints = 0u64;
    let mut last_wp: HashMap<u32, u8> = HashMap::new();
    let mut ids: Vec<u32> = Vec::new();

    while game.tick < 20 * 360 {
        host::tick(&mut game, &mut Vec::new());
        ids.clear();
        ids.extend(game.units.iter().map(|u| u.id));

        let w = (game.tick as usize / 600).min(windows.len() - 1);
        windows[w].ticks += 1;
        let mut lane_units: Vec<(u32, Pos, i32, Side)> = Vec::new();
        for u in &game.units {
            if lane_marcher(u) {
                lane_units.push((u.id, u.pos, u.stats.radius, u.side));
            }
        }
        // Deep allied crowding among lane walkers: gap minus distance.
        for (k, &(id, p, r, side)) in lane_units.iter().enumerate() {
            for &(oid, op, or, oside) in &lane_units[k + 1..] {
                if id == oid || side != oside {
                    continue;
                }
                let gap = r + or + 100;
                let distance = p.dist(op);
                if distance < i64::from(gap) {
                    overlap_ticks += 1;
                    windows[w].overlap_ticks += 1;
                    if i64::from(gap) - distance > 2_000 {
                        deep_overlap_ticks += 1;
                        windows[w].deep_overlap_ticks += 1;
                        let deep = i64::from(gap) - distance;
                        if deep > max_overlap {
                            max_overlap = deep;
                        }
                        if samples.len() < 12 && game.tick > 20 && deep > 3_000 {
                            samples.push((
                                game.tick,
                                id,
                                deep,
                                p.x,
                                p.y,
                                op.x,
                                op.y,
                                format!("{:?}", game.unit(id).map(|u| u.kind)),
                                format!("{:?}", game.unit(oid).map(|u| u.kind)),
                            ));
                        }
                    }
                }
            }
        }
        // A rough bridge/plaza crowd count: units inside the central crossing.
        let bridge = lane_units
            .iter()
            .filter(|(_, p, _, _)| {
                let sum = (p.x + p.y) / 1_000;
                (188..=212).contains(&sum) || p.dist(Pos::units(100, 100)) < 12_000
            })
            .count();
        bridge_crowd_max = bridge_crowd_max.max(bridge);

        for u in &game.units {
            let Some(&(previous, before, old_activity)) = last.get(&u.id) else {
                last.insert(u.id, (u.pos, None, u.activity));
                pose.insert(u.id, u.pos);
                continue;
            };
            if let Brain::Lane { waypoint, .. } = u.brain {
                if last_wp.get(&u.id).is_some_and(|&old| waypoint > old) {
                    waypoints += 1;
                    windows[w].waypoints += 1;
                }
                last_wp.insert(u.id, waypoint);
            }
            if lane_marcher(u) && matches!(u.kind, UnitKind::Troop(_) | UnitKind::Minion(_)) {
                lane_ticks += 1;
                windows[w].lane_ticks += 1;
                if previous.dist(u.pos) <= 1 {
                    queue_ticks += 1;
                    windows[w].queue_ticks += 1;
                }
                if u.activity != old_activity {
                    stance_changes += 1;
                    windows[w].stance_changes += 1;
                }
                if previous.dist(u.pos) > 60 {
                    moving += 1;
                    windows[w].moving += 1;
                    if before.is_some_and(|b| b.dist(u.pos) < 40) {
                        tremor += 1;
                        windows[w].aba += 1;
                    }
                    if let Some(&pp) = pose.get(&u.id) {
                        let (dx, dy) = (u.pos.x - previous.x, u.pos.y - previous.y);
                        let (px, py) = (previous.x - pp.x, previous.y - pp.y);
                        if i64::from(dx) * i64::from(px) + i64::from(dy) * i64::from(py) < 0 {
                            reversals += 1;
                            windows[w].reversals += 1;
                            if game.tick > 6000 && rev_samples.len() < 16 {
                                rev_samples.push(format!(
                                    "t={} id={} {:?} phase={:?} brain={:?} from=({},{}) now=({},{}) prev=({},{})",
                                    game.tick, u.id, u.kind, u.decision.phase, u.brain,
                                    previous.x, previous.y, u.pos.x, u.pos.y, pp.x, pp.y
                                ));
                            }
                            if u.pos.dist(previous) > 80 && pp.dist(previous) > 80 {
                                big_reversals += 1;
                                windows[w].big_reversals += 1;
                            }
                        }
                    }
                }
            }
            if u.activity == Activity::Attack && previous.dist(u.pos) > 30 {
                attack_motion += 1;
                windows[w].attack_motion += 1;
            }
            pose.insert(u.id, previous);
            last.insert(u.id, (u.pos, Some(previous), u.activity));
        }
    }

    let per_100 = |n: u64| n as f64 * 100.0 / moving.max(1) as f64;
    println!("seed=11 ticks={} lane_ticks={lane_ticks}", game.tick);
    println!("moving={moving}");
    println!("aba={tremor} ({:.3}/100 moving)", per_100(tremor));
    println!(
        "reversals={reversals} ({:.3}/100 moving), big={big_reversals} ({:.3}/100)",
        per_100(reversals),
        per_100(big_reversals)
    );
    println!(
        "stance_changes={stance_changes} ({:.2}/unit-minute)",
        stance_changes as f64 * 60.0 * 20.0 / lane_ticks.max(1) as f64
    );
    println!(
        "attack_motion={attack_motion} ({:.3}/100)",
        per_100(attack_motion)
    );
    println!(
        "allied_overlap_ticks={overlap_ticks}, deep={deep_overlap_ticks}, max_deep_mm={max_overlap}"
    );
    println!("bridge_crowd_max={bridge_crowd_max}");
    for s in samples {
        println!("overlap {s:?}");
    }
    for s in rev_samples {
        println!("rev {s}");
    }
    println!("queue_ticks={queue_ticks} waypoints={waypoints}");
    println!("outcome={:?}", game.outcome);
    let mut groups: HashMap<String, (usize, i32, i32, i32, i32)> = HashMap::new();
    for u in game.units.iter().filter(|u| lane_marcher(u)) {
        if let Brain::Lane { lane, waypoint } = u.brain {
            let key = format!("{:?}/{:?}/{}", lane, u.team(), waypoint);
            let e = groups
                .entry(key)
                .or_insert((0, i32::MAX, i32::MAX, i32::MIN, i32::MIN));
            e.0 += 1;
            e.1 = e.1.min(u.pos.x);
            e.2 = e.2.min(u.pos.y);
            e.3 = e.3.max(u.pos.x);
            e.4 = e.4.max(u.pos.y);
        }
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(_, v)| std::cmp::Reverse(v.0));
    for (k, (n, x0, y0, x1, y1)) in groups.into_iter().take(12) {
        println!(
            "group {k} n={n} xy=({},{})-({},{})",
            x0 / 1000,
            y0 / 1000,
            x1 / 1000,
            y1 / 1000
        );
    }
    for (k, w) in windows.iter().enumerate() {
        if w.lane_ticks == 0 {
            continue;
        }
        println!(
            "win{:02} ticks={} units={} lane_ticks={} queue={} wp={} moving={} aba={} rev={} big={} stance={} attack={} overlap={} deep={}",
            k,
            w.ticks,
            game.units.len(),
            w.lane_ticks,
            w.queue_ticks,
            w.waypoints,
            w.moving,
            w.aba,
            w.reversals,
            w.big_reversals,
            w.stance_changes,
            w.attack_motion,
            w.overlap_ticks,
            w.deep_overlap_ticks
        );
    }
}
