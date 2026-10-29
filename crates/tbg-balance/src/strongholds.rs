//! P17-A step 6: E1–E8 experiments and the G1–G9 gate over Stronghold
//! kinds, branches, and timings (GAME-DESIGN §10.4). Every cell is a paired
//! seat-swapped block; intervals are bootstrap clusters over seed pairs.

use std::fmt::Write as _;
use std::ops::Range;

use tbg_core::content::TICK_HZ;
use tbg_core::{ArcanaPreset, EndReason, Ruleset, StrongholdKind, SELECTABLE_KINDS};

use crate::gate::REACTION;
use crate::meta;
use crate::metrics::MatchResult;
use crate::policy::Policy;
use crate::report::Out;
use crate::runner::{run_pairs, Matchup};
use crate::stats::{self, Estimate, RESAMPLES};

struct Cell {
    kind: [StrongholdKind; 2],
    policies: [Policy; 2],
}

fn cell(kind: [StrongholdKind; 2], policies: [Policy; 2]) -> Cell {
    Cell { kind, policies }
}

fn run(
    rules: &'static Ruleset,
    cells: &[Cell],
    seeds: Range<u64>,
    reaction: u32,
    threads: usize,
) -> Vec<Vec<[MatchResult; 2]>> {
    let ms: Vec<Matchup> = cells
        .iter()
        .map(|c| Matchup {
            rules,
            policies: c.policies,
            reaction: [reaction; 2],
            arcanas: [ArcanaPreset::NEUTRAL; 2],
            strongholds: c.kind,
        })
        .collect();
    run_pairs(&ms, seeds, threads)
}

/// Participant 0's per-pair score and its interval.
fn score(pairs: &[[MatchResult; 2]], stream: u64) -> Estimate {
    let s: Vec<f64> = pairs
        .iter()
        .map(|g| (g[0].score(0) + g[1].score(0)) / 2.0)
        .collect();
    stats::mean(&s, RESAMPLES, stream)
}

fn line(label: &str, e: Estimate) -> String {
    format!(
        "{label:<46} {:>5.1}% [{:.1} – {:.1}]",
        e.mean * 100.0,
        e.lo * 100.0,
        e.hi * 100.0
    )
}

struct GateRow {
    id: &'static str,
    label: String,
    value: f64,
    interval: Option<(f64, f64)>,
    target: String,
    pass: bool,
    required: bool,
}

impl GateRow {
    fn text(&self) -> String {
        let v = if self.target.contains("pp") || self.target.ends_with('%') {
            format!("{:.1}%", self.value * 100.0)
        } else if self.target.contains("s") {
            format!("{:.0} s", self.value)
        } else {
            format!("{:.0}", self.value)
        };
        let iv = self
            .interval
            .map(|(lo, hi)| format!(" [{:.1} – {:.1}]", lo * 100.0, hi * 100.0))
            .unwrap_or_default();
        format!(
            "{:<4} {:<44} {:>8}{}  target {:<18} {}",
            self.id,
            self.label,
            v,
            iv,
            self.target,
            if self.pass { "PASS" } else { "FAIL" }
        )
    }
}

fn pct(id: &'static str, label: String, e: Estimate, lo: f64, hi: f64, required: bool) -> GateRow {
    GateRow {
        id,
        label,
        value: e.mean,
        interval: Some((e.lo, e.hi)),
        target: format!("{:.0}–{:.0}%", lo * 100.0, hi * 100.0),
        pass: e.mean >= lo && e.mean <= hi,
        required,
    }
}

fn mean_of(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len().max(1) as f64
}

fn median_ticks(games: &[&[MatchResult; 2]]) -> f64 {
    let mut v: Vec<u32> = games
        .iter()
        .flat_map(|p| p.iter().map(|r| r.ticks))
        .collect();
    v.sort_unstable();
    f64::from(v[v.len() / 2]) / f64::from(TICK_HZ)
}

pub struct Report {
    pub gate: String,
    pub files: Vec<(String, String)>,
}

/// Run E1–E8 on `seeds` and build the gate and the per-experiment texts.
#[allow(clippy::too_many_lines)] // one readable block per experiment
pub fn experiments(
    rules: &'static Ruleset,
    seeds: Range<u64>,
    threads: usize,
) -> Report {
    let reaction = REACTION;
    let pairs = (seeds.end - seeds.start) as u64;
    let mut files = Vec::new();
    let mut rows = Vec::new();

    // E1: 4×4 kind matrix + Classic control, bot policy.
    let kinds = SELECTABLE_KINDS;
    let mut e1_cells = Vec::new();
    for (i, &a) in kinds.iter().enumerate() {
        for &b in &kinds[i..] {
            e1_cells.push(cell([a, b], [Policy::Bot; 2]));
        }
        e1_cells.push(cell([a, StrongholdKind::Classic], [Policy::Bot; 2]));
    }
    let e1 = run(rules, &e1_cells, seeds.clone(), reaction, threads);
    let mut e1_text = String::from("E1 kind matrix, bot policy, participant 0\n");
    let mut cell_score: Vec<(usize, f64)> = Vec::new();
    for (i, c) in e1_cells.iter().enumerate() {
        let e = score(&e1[i], 10 + i as u64);
        if c.kind[0] != c.kind[1] {
            cell_score.push((c.kind[0].index() * 5 + c.kind[1].index(), e.mean));
        }
        let _ = writeln!(
            e1_text,
            "{}",
            line(
                &format!("{:?} vs {:?}", c.kind[0], c.kind[1]),
                e
            )
        );
    }
    let mut field = Vec::new();
    for &a in &kinds {
        // Opponent kinds equally weighted: pool every pair against them and
        // bootstrap over the seed-pair clusters.
        let mut scores = Vec::new();
        for &b in &kinds {
            let idx = e1_cells
                .iter()
                .position(|c| c.kind == [a, b] || c.kind == [b, a])
                .unwrap();
            let forward = e1_cells[idx].kind == [a, b];
            for got in &e1[idx] {
                let s = (got[0].score(0) + got[1].score(0)) / 2.0;
                scores.push(if forward { s } else { 1.0 - s });
            }
        }
        let e = stats::mean(&scores, RESAMPLES, 50 + a.index() as u64);
        field.push((a, e));
        let _ = writeln!(e1_text, "{}", line(&format!("{a:?} vs the field"), e));
    }
    files.push(("e1.txt".into(), e1_text));

    // E2: each kind against the strategic pool, both seats on the same kind.
    let mut e2_cells = Vec::new();
    for &k in &kinds {
        for p in Policy::strategic() {
            e2_cells.push(cell([k, k], [Policy::Bot, p]));
        }
    }
    let e2 = run(rules, &e2_cells, seeds.clone(), reaction, threads);
    let mut e2_text = String::from("E2 kind × strategic opponent, same kind both seats\n");
    for (i, c) in e2_cells.iter().enumerate() {
        let e = score(&e2[i], 200 + i as u64);
        let _ = writeln!(
            e2_text,
            "{}",
            line(
                &format!("{:?} vs {}", c.kind[0], c.policies[1].name()),
                e
            )
        );
    }
    files.push(("e2.txt".into(), e2_text));

    // E3: branch vs branch, and each T2 branch against every opponent kind's
    // never-evolving side at the same timing (the niche evidence for G3).
    let mut e3_cells = Vec::new();
    let mut cross = Vec::new();
    let fortify = |b: u8, t1: u16, t2: u16| Policy::Fortify {
        branch: b,
        t1_at_s: t1,
        t2_at_s: t2,
    };
    for &k in &kinds {
        e3_cells.push(cell([k, k], [fortify(0, 45, 105), fortify(1, 45, 105)]));
        e3_cells.push(cell([k, k], [fortify(0, 45, 10_000), fortify(1, 45, 10_000)]));
        for &o in &kinds {
            for b in [0u8, 1] {
                cross.push((k, b, o, e3_cells.len()));
                e3_cells.push(cell([k, o], [fortify(b, 45, 105), Policy::BotNoTower]));
            }
        }
    }
    let e3 = run(rules, &e3_cells, seeds.clone(), reaction, threads);
    let mut e3_text = String::from("E3 branches, same timing (45 s T1, 105 s T2)\n");
    let mut branch_rows = Vec::new();
    for (i, c) in e3_cells.iter().enumerate() {
        let e = score(&e3[i], 300 + i as u64);
        let label = format!(
            "{:?}: {} vs {}",
            c.kind[0],
            c.policies[0].name(),
            c.policies[1].name()
        );
        let _ = writeln!(e3_text, "{}", line(&label, e));
        branch_rows.push((c.kind[0], i, e));
    }
    files.push(("e3.txt".into(), e3_text));

    // E4: T1 timings and T2 offsets, each kind on both seats.
    let timings = [15u16, 45, 75, 105, 10_000];
    let offsets = [30u16, 60];
    let mut e4_cells = Vec::new();
    for &k in &kinds {
        for t in timings {
            for d in offsets {
                e4_cells.push(cell(
                    [k, k],
                    [fortify(0, t, t.saturating_add(d)), Policy::BotNoTower],
                ));
            }
        }
    }
    let e4 = run(rules, &e4_cells, seeds.clone(), reaction, threads);
    let mut e4_text = String::from("E4 T1 timing × T2 offset (+30 / +60 s), vs never-evolving bot\n");
    let mut best_t1 = Vec::new();
    for (i, c) in e4_cells.iter().enumerate() {
        let e = score(&e4[i], 400 + i as u64);
        let label = format!(
            "{:?}: T1 {} s, T2 +{} s",
            c.kind[0],
            if c.policies[0].name().contains("-10000-") {
                "never".into()
            } else {
                c.policies[0]
                    .name()
                    .split('-')
                    .nth(2)
                    .unwrap_or("?")
                    .to_string()
            },
            // offset encoded in the name tail
            c.policies[0].name().rsplit('-').next().unwrap_or("?")
        );
        let _ = writeln!(e4_text, "{}", line(&label, e));
        best_t1.push((c.kind[0], i, e));
    }
    files.push(("e4.txt".into(), e4_text));

    // E5: tower spending vs the same Energy spent on units, same kind.
    let mut e5_cells = Vec::new();
    for &k in &kinds {
        for b in [0u8, 1] {
            e5_cells.push(cell([k, k], [fortify(b, 45, 105), Policy::BotNoTower]));
        }
    }
    let e5 = run(rules, &e5_cells, seeds.clone(), reaction, threads);
    let mut e5_text = String::from("E5 Fortify vs bot spending on units\n");
    for (i, c) in e5_cells.iter().enumerate() {
        let e = score(&e5[i], 500 + i as u64);
        let _ = writeln!(
            e5_text,
            "{}",
            line(&format!("{:?} {}", c.kind[0], c.policies[0].name()), e)
        );
    }
    files.push(("e5.txt".into(), e5_text));

    // E6: ROI rows, aggregated per participant-0 side.
    let e6_cells = vec![
        cell([StrongholdKind::Treasury; 2], [fortify(1, 45, 105), Policy::BotNoTower]),
        cell([StrongholdKind::Bastion; 2], [fortify(0, 45, 105), Policy::BotNoTower]),
        cell([StrongholdKind::Artillery; 2], [fortify(0, 45, 105), Policy::BotNoTower]),
        cell([StrongholdKind::Artillery; 2], [fortify(1, 45, 105), Policy::BotNoTower]),
        cell([StrongholdKind::Command; 2], [fortify(0, 45, 105), Policy::BotNoTower]),
        cell([StrongholdKind::Command; 2], [fortify(1, 45, 105), Policy::BotNoTower]),
        cell([StrongholdKind::Command, StrongholdKind::Bastion], [Policy::Bot; 2]),
    ];
    let e6 = run(rules, &e6_cells, seeds.clone(), reaction, threads);
    let mut e6_text = String::from("E6 return on investment (participant 0 side)\n");
    let mut mint_net = Vec::new();
    let mut mint_positive = 0usize;
    let mut mint_total = 0usize;
    for g in &e6[0] {
        for r in g {
            let s = &r.sides[0];
            if s.first_evo_tick.is_none() {
                continue;
            }
            let net = i64::from(s.tithe_extra) - i64::from(s.tower_energy);
            mint_net.push((r.ticks, net));
            mint_positive += usize::from(net > 0);
            mint_total += 1;
        }
    }
    let short: Vec<f64> = mint_net
        .iter()
        .filter(|(t, _)| *t <= 120 * TICK_HZ)
        .map(|(_, n)| *n as f64)
        .collect();
    let long: Vec<f64> = mint_net
        .iter()
        .filter(|(t, _)| *t > 120 * TICK_HZ)
        .map(|(_, n)| *n as f64)
        .collect();
    let _ = writeln!(
        e6_text,
        "Royal Mint net Energy: short ({} games) {:.1}, long ({} games) {:.1} sub-energy; positive in {:.1}% of {} matches",
        short.len(),
        mean_of(&short),
        long.len(),
        mean_of(&long),
        100.0 * mint_positive as f64 / mint_total.max(1) as f64,
        mint_total
    );
    let fortress: Vec<f64> = e6[1]
        .iter()
        .flat_map(|g| g.iter().map(|r| r.sides[0].hp_preserved as f64))
        .collect();
    let _ = writeln!(e6_text, "Fortress HP preserved: {:.0}", mean_of(&fortress));
    for (label, idx) in [("Heavy Cannon T2", 2usize), ("Rapid Fire T2", 3)] {
        let dmg = mean_of(
            &e6[idx]
                .iter()
                .flat_map(|g| g.iter().map(|r| r.sides[0].tower_damage as f64))
                .collect::<Vec<_>>(),
        );
        let kills = mean_of(
            &e6[idx]
                .iter()
                .flat_map(|g| g.iter().map(|r| f64::from(r.sides[0].tower_kills)))
                .collect::<Vec<_>>(),
        );
        let over = mean_of(
            &e6[idx]
                .iter()
                .flat_map(|g| g.iter().map(|r| r.sides[0].tower_overkill as f64))
                .collect::<Vec<_>>(),
        );
        let _ = writeln!(
            e6_text,
            "Artillery {label}: damage {dmg:.0}, kills {kills:.1}, overkill {over:.0}"
        );
    }
    for (label, idx) in [("War Banner", 4usize), ("Forward Banner", 5)] {
        let extra: u64 = e6[idx]
            .iter()
            .flat_map(|g| g.iter().map(|r| r.sides[0].aura_extra))
            .sum();
        let total: u64 = e6[idx]
            .iter()
            .flat_map(|g| g.iter().map(|r| r.sides[0].unit_damage))
            .sum();
        let _ = writeln!(
            e6_text,
            "Command {label}: aura extra damage {:.1}% of own unit damage",
            100.0 * extra as f64 / total.max(1) as f64
        );
    }
    let tier0_extra: u64 = e6[6]
        .iter()
        .flat_map(|g| g.iter().map(|r| r.sides[0].aura_extra))
        .sum();
    let tier0_total: u64 = e6[6]
        .iter()
        .flat_map(|g| g.iter().map(|r| r.sides[0].unit_damage))
        .sum();
    let tier0_share = tier0_extra as f64 / tier0_total.max(1) as f64;
    let _ = writeln!(
        e6_text,
        "Command tier 0 aura: {:.1}% of own unit damage (G9 ≥ 2%)",
        tier0_share * 100.0
    );
    files.push(("e6.txt".into(), e6_text));

    // E7: the adversarial list.
    let e7_cells = vec![
        cell([StrongholdKind::Bastion; 2], [Policy::Turtle, Policy::Bot]),
        cell([StrongholdKind::Treasury; 2], [fortify(1, 45, 105), Policy::Saver]),
        cell([StrongholdKind::Artillery; 2], [Policy::Bot, Policy::Heavy]),
        cell(
            [StrongholdKind::Command; 2],
            [fortify(0, 45, 105), Policy::Faction(tbg_core::Faction::Machines)],
        ),
        cell(
            [StrongholdKind::Bastion; 2],
            [
                fortify(1, 45, 105),
                Policy::Favor(tbg_core::UnitKind::SiegeWalker),
            ],
        ),
        cell(
            [StrongholdKind::Artillery; 2],
            [fortify(0, 45, 105), Policy::Favor(tbg_core::UnitKind::Nester)],
        ),
    ];
    let e7 = run(rules, &e7_cells, seeds.clone(), reaction, threads);
    let mut e7_text = String::from("E7 adversarial matchups\n");
    for (i, c) in e7_cells.iter().enumerate() {
        let e = score(&e7[i], 700 + i as u64);
        let _ = writeln!(
            e7_text,
            "{}",
            line(
                &format!(
                    "{:?}: {} vs {}",
                    c.kind[0],
                    c.policies[0].name(),
                    c.policies[1].name()
                ),
                e
            )
        );
    }
    files.push(("e7.txt".into(), e7_text));

    // E8: Nash over kind × six policies.
    let meta_policies = [
        Policy::Bot,
        Policy::Saver,
        Policy::Heavy,
        Policy::Evolver,
        fortify(0, 45, 105),
        fortify(1, 45, 105),
    ];
    let strategies: Vec<(StrongholdKind, Policy)> = kinds
        .iter()
        .flat_map(|&k| meta_policies.iter().map(move |&p| (k, p)))
        .collect();
    let mut e8_cells = Vec::new();
    for i in 0..strategies.len() {
        for j in i + 1..strategies.len() {
            e8_cells.push(cell(
                [strategies[i].0, strategies[j].0],
                [strategies[i].1, strategies[j].1],
            ));
        }
    }
    let e8 = run(rules, &e8_cells, seeds.clone(), reaction, threads);
    let n = strategies.len();
    let mut payoff = vec![vec![0.5; n]; n];
    let mut cursor = 0;
    for i in 0..n {
        for j in i + 1..n {
            let e = e8[cursor].iter().map(|g| {
                // Side 0 is strategies[i]; a pair averages both seats.
                (g[0].score(0) + g[1].score(0)) / 2.0
            });
            let mean = e.sum::<f64>() / pairs.max(1) as f64;
            payoff[i][j] = mean;
            payoff[j][i] = 1.0 - mean;
            cursor += 1;
        }
    }
    let mix = meta::nash(&payoff, 200_000);
    let mut e8_text = String::from("E8 Nash over kind × policy\n");
    let mut kind_mix = [0.0f64; 5];
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| mix[b].total_cmp(&mix[a]));
    for i in order.iter().copied() {
        let (k, p) = strategies[i];
        kind_mix[k.index()] += mix[i];
        let _ = writeln!(
            e8_text,
            "{:<20} {:<22} {:>5.1}%",
            format!("{k:?}"),
            p.name(),
            mix[i] * 100.0
        );
    }
    // Evidence for the review: the top strategy's payoff against each kind.
    if let Some(&top) = order.first() {
        let _ = writeln!(e8_text, "top strategy payoffs:");
        for (j, (k, p)) in strategies.iter().enumerate() {
            let _ = writeln!(
                e8_text,
                "  vs {k:?} {:<22} {:>5.1}%",
                p.name(),
                payoff[top][j] * 100.0
            );
        }
    }
    let support = meta::support(&mix);
    let largest_kind = kind_mix.iter().copied().fold(0.0, f64::max);
    let kinds_in_support = SELECTABLE_KINDS
        .iter()
        .filter(|&&k| kind_mix[k.index()] >= 0.01)
        .count();
    let _ = writeln!(
        e8_text,
        "support {support}, kinds in support {kinds_in_support}, largest kind {:.1}%",
        largest_kind * 100.0
    );
    files.push(("e8.txt".into(), e8_text));

    // Gate G1–G9.
    for (k, e) in &field {
        rows.push(pct(
            "G1",
            format!("{k:?} vs the field"),
            *e,
            0.45,
            0.55,
            true,
        ));
    }
    // Cells only exist in glossary order; both directions count for G2.
    let mut worst_cell = 0.0f64;
    for &(_, v) in &cell_score {
        worst_cell = worst_cell.max(v).max(1.0 - v);
    }
    rows.push(GateRow {
        id: "G2",
        label: "worst kind-vs-kind cell".into(),
        value: worst_cell,
        interval: None,
        target: "≤ 60%".into(),
        pass: worst_cell <= 0.60,
        required: true,
    });
    // G3: the sibling pair within 40–60, and each T2 branch better than a
    // never-evolving side in at least one of the four opponent kinds.
    let mut g3_pass = true;
    let mut g3_values = Vec::new();
    for (i, &k) in kinds.iter().enumerate() {
        // Per kind: the A/B pair at T2, the A/B pair at T1, then 8 cross cells.
        let base = i * 10;
        let pair = score(&e3[base], 900 + i as u64);
        g3_pass &= (0.40..=0.60).contains(&pair.mean);
        let mut best = [f64::MIN; 2];
        for &(kind, branch, _, pos) in &cross {
            if kind == k {
                best[usize::from(branch)] =
                    best[usize::from(branch)].max(score(&e3[pos], 930 + pos as u64).mean);
            }
        }
        g3_pass &= best[0] > 0.50 && best[1] > 0.50;
        g3_values.push(format!(
            "{k:?} A/B {:.1}%, best A {:.1}%, best B {:.1}%",
            pair.mean * 100.0,
            best[0] * 100.0,
            best[1] * 100.0
        ));
    }
    rows.push(GateRow {
        id: "G3",
        label: g3_values.join("; "),
        value: 1.0,
        interval: None,
        target: "pair 40–60%, each branch >50%".into(),
        pass: g3_pass,
        required: true,
    });
    // G4: never-evolving (bot) vs the best Fortify timing, same kind.
    let mut g4_pass = true;
    let mut g4_best = Vec::new();
    for (i, &k) in kinds.iter().enumerate() {
        let base = i * (timings.len() * offsets.len());
        let best = (0..timings.len() * offsets.len())
            .map(|c| score(&e4[base + c], 1_000 + (i * 20 + c) as u64).mean)
            .fold(0.0, f64::max);
        g4_best.push(format!(
            "{k:?} never {:.1}%",
            (1.0 - best) * 100.0
        ));
        g4_pass &= 1.0 - best >= 0.40;
    }
    rows.push(GateRow {
        id: "G4",
        label: g4_best.join("; "),
        value: 1.0,
        interval: None,
        target: "never ≥ 40%".into(),
        pass: g4_pass,
        required: true,
    });
    // G5: the best T1 timing is not the earliest everywhere (tracked).
    let mut best_t1_labels = Vec::new();
    let mut any_late = false;
    for (i, &k) in kinds.iter().enumerate() {
        let base = i * (timings.len() * offsets.len());
        let mut top = (0usize, f64::MIN);
        for c in 0..timings.len() * offsets.len() {
            let m = score(&e4[base + c], 2_000 + (i * 20 + c) as u64).mean;
            if m > top.1 {
                top = (c, m);
            }
        }
        let timing = top.0 / offsets.len();
        any_late |= timing != 0;
        best_t1_labels.push(format!(
            "{k:?} {} s",
            if timings[timing] == 10_000 {
                "never".to_string()
            } else {
                timings[timing].to_string()
            }
        ));
    }
    rows.push(GateRow {
        id: "G5",
        label: best_t1_labels.join("; "),
        value: 1.0,
        interval: None,
        target: "not always 15 s".into(),
        pass: any_late,
        required: false,
    });
    // G6: Royal Mint pays back in 30–70 % of matches.
    rows.push(GateRow {
        id: "G6",
        label: "Royal Mint net Energy > 0".into(),
        value: mint_positive as f64 / mint_total.max(1) as f64,
        interval: None,
        target: "30–70%".into(),
        pass: mint_total > 0
            && (0.30..=0.70).contains(&(mint_positive as f64 / mint_total.max(1) as f64)),
        required: true,
    });
    // G7 over the E1 games: duration, time-up share, draws.
    let games: Vec<&[MatchResult; 2]> = e1.iter().flatten().collect();
    let median = median_ticks(&games);
    let time_ups = games
        .iter()
        .flat_map(|p| p.iter())
        .filter(|r| r.reason == EndReason::TimeUp)
        .count();
    let total_games = games.len() * 2;
    let draws = games
        .iter()
        .flat_map(|p| p.iter())
        .filter(|r| r.winner.is_none())
        .count();
    rows.push(GateRow {
        id: "G7",
        label: "median duration".into(),
        value: median,
        interval: None,
        target: "101–131 s".into(),
        pass: (101.0..=131.0).contains(&median),
        required: true,
    });
    rows.push(pct(
        "G7",
        "ended by time".into(),
        Estimate {
            mean: time_ups as f64 / total_games.max(1) as f64,
            lo: 0.0,
            hi: 1.0,
            n: total_games,
        },
        0.0,
        0.15,
        true,
    ));
    rows.push(pct(
        "G7",
        "draws".into(),
        Estimate {
            mean: draws as f64 / total_games.max(1) as f64,
            lo: 0.0,
            hi: 1.0,
            n: total_games,
        },
        0.0,
        0.02,
        true,
    ));
    // G8: Nash support of kinds.
    rows.push(GateRow {
        id: "G8",
        label: format!("{kinds_in_support} kinds in support"),
        value: kinds_in_support as f64,
        interval: None,
        target: "≥ 3 kinds".into(),
        pass: kinds_in_support >= 3 && largest_kind <= 0.50,
        required: true,
    });
    rows.push(GateRow {
        id: "G8",
        label: "largest kind weight".into(),
        value: largest_kind,
        interval: None,
        target: "≤ 50%".into(),
        pass: largest_kind <= 0.50,
        required: true,
    });
    // G9: Command aura extra damage at tier 0 (tracked).
    rows.push(GateRow {
        id: "G9",
        label: "Command tier-0 aura share".into(),
        value: tier0_share,
        interval: None,
        target: "≥ 2%".into(),
        pass: tier0_share >= 0.02,
        required: false,
    });

    let mut gate = String::from("P17-A Stronghold gate (GAME-DESIGN §10.4)\n");
    for r in &rows {
        let _ = writeln!(gate, "{}", r.text());
    }
    let failing = rows.iter().filter(|r| r.required && !r.pass).count();
    let _ = writeln!(
        gate,
        "{} rows, {failing} required failing",
        rows.len()
    );
    Report { gate, files }
}

/// Write every experiment and the gate under `out`; also to `media` if set.
pub fn write(report: &Report, out: &Out, media: Option<&str>) -> Result<(), String> {
    print!("{}", report.gate);
    out.write("gate.txt", &report.gate)
        .map_err(|e| e.to_string())?;
    if let Some(dir) = media {
        std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
        std::fs::write(format!("{dir}/gate.txt"), &report.gate).map_err(|e| e.to_string())?;
    }
    for (name, text) in &report.files {
        out.write(name, text).map_err(|e| e.to_string())?;
        if let Some(dir) = media {
            std::fs::write(format!("{dir}/{name}"), text).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// A small helper for the report: the longest and shortest game in a block.
pub fn duration_range(games: &[&[MatchResult; 2]]) -> (f64, f64) {
    let mut ticks: Vec<u32> = games
        .iter()
        .flat_map(|p| p.iter().map(|r| r.ticks))
        .collect();
    ticks.sort_unstable();
    let at = |q: f64| f64::from(ticks[((ticks.len() - 1) as f64 * q).round() as usize]);
    (at(0.05) / f64::from(TICK_HZ), at(0.95) / f64::from(TICK_HZ))
}
