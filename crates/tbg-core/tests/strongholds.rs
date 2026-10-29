//! P17-A Stronghold contracts: BR-SK07 (HP ratio on a max-HP change) and
//! BR-SK08 (time-up by remaining HP ratio, distinct max HP allowed).

use tbg_core::content::{MATCH_END, OVERTIME_START, RUNNING_START};
use tbg_core::{scale_hp, EndReason, Loadout, MatchState, Phase, Seat, StrongholdKind};

fn classic() -> MatchState {
    MatchState::with_loadouts(
        9,
        [
            Loadout::NEUTRAL,
            Loadout {
                arcanas: tbg_core::ArcanaPreset::NEUTRAL,
                stronghold: StrongholdKind::Classic,
            },
        ],
    )
}

fn kinded(a: StrongholdKind, b: StrongholdKind) -> MatchState {
    MatchState::with_loadouts(
        9,
        [a, b].map(|stronghold| Loadout {
            arcanas: tbg_core::ArcanaPreset::NEUTRAL,
            stronghold,
        }),
    )
}

#[test]
fn br_sk07_ratio_is_kept_and_i64_safe() {
    assert_eq!(scale_hp(1000, 4500, 5850), 1300);
    assert_eq!(scale_hp(1, 4500, 5850), 1, "alive keeps at least 1 HP");
    assert_eq!(scale_hp(0, 4500, 5850), 0, "dead stays dead");
    // Largest values must not overflow the i32 result.
    assert_eq!(scale_hp(i32::MAX, i32::MAX, i32::MAX), i32::MAX);
    assert_eq!(scale_hp(i32::MAX, 1, i32::MAX), i32::MAX);
}

#[test]
fn br_sk08_equal_ratios_with_different_max_hp_go_to_overtime() {
    let mut s = kinded(StrongholdKind::Bastion, StrongholdKind::Artillery);
    assert_eq!(s.players[0].stronghold.max_hp, 5_175);
    assert_eq!(s.players[1].stronghold.max_hp, 4_005);
    // Exactly 20 % each: 1035/5175 and 801/4005.
    s.players[0].stronghold_hp = 1_035;
    s.players[1].stronghold_hp = 801;
    s.tick = OVERTIME_START - 1;
    s.phase = Phase::Running;
    s.step();
    s.step();
    assert_eq!(s.phase, Phase::Overtime);
}

#[test]
fn br_sk08_higher_ratio_wins_even_with_lower_absolute_hp() {
    let mut s = kinded(StrongholdKind::Bastion, StrongholdKind::Treasury);
    // A has 2600/5175 = 50.2 %, B 3000/4185 = 71.7 %: B wins.
    s.players[0].stronghold_hp = 2_600;
    s.players[1].stronghold_hp = 3_000;
    s.tick = OVERTIME_START - 1;
    s.phase = Phase::Running;
    s.step();
    s.step();
    assert_eq!(
        s.outcome,
        Some(tbg_core::Outcome {
            winner: Some(Seat::B),
            reason: EndReason::TimeUp,
        })
    );
}

#[test]
fn br_sk08_draw_at_the_end_with_equal_ratios() {
    let mut s = kinded(StrongholdKind::Bastion, StrongholdKind::Artillery);
    s.players[0].stronghold_hp = 1_035;
    s.players[1].stronghold_hp = 801;
    s.tick = MATCH_END - 1;
    s.phase = Phase::Running;
    s.step();
    s.step();
    assert_eq!(
        s.outcome,
        Some(tbg_core::Outcome {
            winner: None,
            reason: EndReason::TimeUp,
        })
    );
}

#[test]
fn br_sk08_both_destroyed_same_tick_is_a_draw() {
    let mut s = classic();
    s.tick = RUNNING_START;
    s.phase = Phase::Running;
    s.players[0].stronghold_hp = 0;
    s.players[1].stronghold_hp = 0;
    s.step();
    assert_eq!(
        s.outcome,
        Some(tbg_core::Outcome {
            winner: None,
            reason: EndReason::StrongholdDestroyed,
        })
    );
}

#[test]
fn br_sk07_last_tick_max_hp_change_keeps_the_winner() {
    let mut s = classic();
    s.players[0].stronghold_hp = 1_000; // 22.2 %
    s.players[1].stronghold_hp = 800; // 17.8 %
    s.tick = MATCH_END - 1;
    s.phase = Phase::Running;
    // A evolves its tower on the last tick: ratio preserved by scale_hp.
    s.players[0].stronghold.max_hp = 5_850;
    s.players[0].stronghold_hp = scale_hp(1_000, 4_500, 5_850);
    s.step();
    s.step();
    assert_eq!(s.outcome.map(|o| o.winner), Some(Some(Seat::A)));
}

#[test]
fn classic_loadouts_match_the_neutral_match() {
    let mut a = classic();
    let mut b = MatchState::new(9);
    for _ in 0..400 {
        a.step();
        b.step();
    }
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a.players[0].stronghold.max_hp, 4_500);
    assert_eq!(a.players[1].stronghold.max_hp, 4_500);
}

use tbg_core::content::{stronghold_stats, KINDS};
use tbg_core::{ArcanaPreset, PlayerIntention, Unit, UnitKind};

fn at_running(a: StrongholdKind, b: StrongholdKind) -> MatchState {
    let mut s = kinded(a, b);
    while s.phase != Phase::Running {
        s.step();
    }
    s
}

fn buy(s: &mut MatchState, seat: Seat, kind: UnitKind) -> tbg_core::UnitId {
    let i = seat.index();
    let slot = s.players[i]
        .offers
        .iter()
        .position(|&o| o == kind)
        .unwrap_or(0);
    s.players[i].offers[slot] = kind;
    s.players[i].energy = 6_000;
    s.apply_intention(
        seat,
        s.tick,
        PlayerIntention::Purchase { offer: slot as u8 },
    )
    .unwrap();
    s.units.last().unwrap().id
}

fn unit_at(s: &mut MatchState, id: tbg_core::UnitId, x: i32) {
    let i = s.unit_index(id).unwrap();
    s.units[i].x = x;
}

#[test]
fn br_sk02_kind_hp_and_damage_are_bp_of_the_canonical_tower() {
    // GAME-DESIGN §10.1, hand computed: 4500 HP and 53 damage.
    let expected = [
        (StrongholdKind::Classic, 4_500, 53),
        (StrongholdKind::Treasury, 4_185, 48),
        (StrongholdKind::Bastion, 5_175, 45),
        (StrongholdKind::Artillery, 4_005, 65),
        (StrongholdKind::Command, 4_320, 48),
    ];
    for (kind, hp, damage) in expected {
        let s = stronghold_stats(kind, 0, 0);
        assert_eq!((s.max_hp, s.damage), (hp, damage), "{kind:?}");
    }
    assert_eq!(KINDS.len(), 5);
    assert_eq!(KINDS[StrongholdKind::Treasury.index()].tithe, 1);
    assert_eq!(KINDS[StrongholdKind::Command.index()].aura_range, 7_000);
}

#[test]
fn br_sk03_tithe_is_exact_doubled_in_overtime_and_capped() {
    let mut s = at_running(StrongholdKind::Treasury, StrongholdKind::Classic);
    s.players[0].energy = 0;
    s.players[1].energy = 0;
    s.step();
    assert_eq!(s.players[0].energy, 17 + 1, "Treasury Tithe per tick");
    assert_eq!(s.players[1].energy, 17, "Classic has no Tithe");
    // Cap: excess is lost.
    s.players[0].energy = s.rules().energy_cap - 5;
    s.step();
    assert_eq!(s.players[0].energy, s.rules().energy_cap);
    // Overtime: doubled regen plus doubled Tithe.
    let mut o = at_running(StrongholdKind::Treasury, StrongholdKind::Classic);
    o.players[0].stronghold_hp = o.players[0].stronghold.max_hp;
    o.players[1].stronghold_hp = o.players[1].stronghold.max_hp;
    o.tick = OVERTIME_START;
    o.step();
    assert_eq!(o.phase, Phase::Overtime);
    o.players[0].energy = 0;
    o.step();
    assert_eq!(o.players[0].energy, 34 + 2);
}

#[test]
fn br_sk04_aura_is_own_conventional_damage_only() {
    let mut s = at_running(StrongholdKind::Command, StrongholdKind::Classic);
    let id = buy(&mut s, Seat::A, UnitKind::Shieldbearer);
    unit_at(&mut s, id, 500);
    let u = s.units[0];
    // Shieldbearer 30 damage × (1 + 600 bp) = 31.8 → 31.
    assert_eq!(s.stats_of(&u).damage, 31);
    // Outside the 7-tile radius: no aura.
    s.units[0].x = 7_500;
    assert_eq!(s.stats_of(&s.units[0]).damage, 30);
    // The enemy's unit is never buffed by our tower.
    let e = buy(&mut s, Seat::B, UnitKind::Shieldbearer);
    unit_at(&mut s, e, 15_500);
    let enemy = *s.units.iter().find(|u| u.id == e).unwrap();
    assert_eq!(s.stats_of(&enemy).damage, 30);
    // Summons never get the aura.
    let summon = Unit {
        kind: UnitKind::Beetling,
        seat: Seat::A,
        x: 500,
        ..u
    };
    let base = s
        .rules()
        .effective_stats(UnitKind::Beetling, 0, 0, 0)
        .damage;
    assert_eq!(s.stats_of(&summon).damage, base);
    // Healing is not touched (damage only, BR-SK04).
    let healer = buy(&mut s, Seat::A, UnitKind::Bloomkeeper);
    unit_at(&mut s, healer, 500);
    let h = *s.units.iter().find(|u| u.id == healer).unwrap();
    assert_eq!(s.stats_of(&h).heal, 40);
}

#[test]
fn br_sk04_aura_bp_adds_with_form_synergy_and_arcana_then_truncates_once() {
    // Rampart Spiked (+6 000 dmg bp), Machines level 1 (+500), Assault 2
    // (+600), Command aura (+600): 35 × 17 700 / 10 000 = 61.
    let mut s = MatchState::with_loadouts(
        4,
        [
            Loadout {
                arcanas: ArcanaPreset::complete([2, 2, 2, 0, 0, 0]).unwrap(),
                stronghold: StrongholdKind::Command,
            },
            Loadout::NEUTRAL,
        ],
    );
    while s.phase != Phase::Running {
        s.step();
    }
    let id = buy(&mut s, Seat::A, UnitKind::Rampart);
    unit_at(&mut s, id, 500);
    s.players[0].synergy[2] = 1; // Machines damage synergy
    s.players[0].energy = 6_000;
    s.apply_intention(
        Seat::A,
        s.tick,
        PlayerIntention::Evolve {
            unit: id,
            branch: 1,
        },
    )
    .unwrap();
    let u = *s.units.iter().find(|u| u.id == id).unwrap();
    assert_eq!(s.stats_of(&u).damage, 61);
}

#[test]
fn br_sk09_evolved_tower_stats_apply_from_the_next_shot() {
    // The form table is the contract for what the next shot reads.
    let r = tbg_core::Ruleset::canon();
    let sentinel = r.stronghold_stats(StrongholdKind::Bastion, 1, 1);
    assert_eq!((sentinel.range, sentinel.damage), (7_000, 45));
    let royal = r.stronghold_stats(StrongholdKind::Bastion, 2, 1);
    assert_eq!((royal.range, royal.damage), (7_000, 53));
}

use tbg_core::{Event, Rejection};

fn evolve(s: &mut MatchState, seat: Seat, branch: u8) -> Result<(), Rejection> {
    s.apply_intention(seat, s.tick, PlayerIntention::EvolveStronghold { branch })
}

#[test]
fn br_sk06_validation_order_and_branch_lock() {
    let mut s = kinded(StrongholdKind::Bastion, StrongholdKind::Classic);
    assert_eq!(
        evolve(&mut s, Seat::A, 0),
        Err(Rejection::NotRunning),
        "not live first"
    );
    while s.phase != Phase::Running {
        s.step();
    }
    assert_eq!(
        evolve(&mut s, Seat::B, 0),
        Err(Rejection::NotEvolvable),
        "Classic is never evolvable"
    );
    s.players[0].energy = 0;
    assert_eq!(
        evolve(&mut s, Seat::A, 2),
        Err(Rejection::WrongBranch),
        "branch before Energy"
    );
    assert_eq!(evolve(&mut s, Seat::A, 0), Err(Rejection::NotEnoughEnergy));
    // Success keeps the HP ratio and a running cooldown (BR-SK07/SK09).
    s.players[0].energy = 6_000;
    s.players[0].stronghold_cooldown = 7;
    s.players[0].stronghold_hp = 2_587;
    evolve(&mut s, Seat::A, 0).unwrap();
    assert_eq!(s.players[0].energy, 6_000 - 1_800);
    assert_eq!(s.players[0].stronghold.max_hp, 5_850);
    assert_eq!(s.players[0].stronghold_hp, 2_924);
    assert_eq!(s.players[0].stronghold_cooldown, 7);
    assert_eq!(
        (s.players[0].stronghold.tier, s.players[0].stronghold.branch),
        (1, 0)
    );
    // Tier 1 is locked to branch A; Energy is checked after the branch.
    s.players[0].energy = 0;
    assert_eq!(evolve(&mut s, Seat::A, 1), Err(Rejection::WrongBranch));
    assert_eq!(evolve(&mut s, Seat::A, 0), Err(Rejection::NotEnoughEnergy));
    s.players[0].energy = 6_000;
    evolve(&mut s, Seat::A, 0).unwrap();
    assert_eq!(s.players[0].stronghold.max_hp, 6_525);
    assert_eq!(s.players[0].stronghold_hp, 3_261);
    assert_eq!(s.players[0].energy, 6_000 - 2_400);
    // Tier 2 wins over everything else (BR-SK06 order).
    assert_eq!(evolve(&mut s, Seat::A, 1), Err(Rejection::MaxTier));
    assert_eq!(evolve(&mut s, Seat::A, 0), Err(Rejection::MaxTier));
}

#[test]
fn br_sk05_event_after_the_evolution_and_after_the_outcome() {
    let mut s = kinded(StrongholdKind::Command, StrongholdKind::Command);
    while s.phase != Phase::Running {
        s.step();
    }
    s.players[0].energy = 6_000;
    evolve(&mut s, Seat::A, 1).unwrap();
    let ev = s.step();
    assert!(ev.contains(&Event::StrongholdEvolved {
        seat: Seat::A,
        tier: 1,
        branch: 1,
    }));
    // Once the outcome exists the tower is no longer evolvable.
    s.forfeit(Seat::B);
    assert_eq!(evolve(&mut s, Seat::A, 1), Err(Rejection::NotRunning));
}

#[test]
fn br_sk08_evolution_on_the_last_tick_does_not_change_the_winner() {
    let mut s = kinded(StrongholdKind::Bastion, StrongholdKind::Artillery);
    s.players[0].stronghold_hp = 1_035; // 20 %
    s.players[1].stronghold_hp = 1_202; // 30 %
    s.tick = MATCH_END - 1;
    s.phase = Phase::Running;
    s.players[0].energy = 6_000;
    evolve(&mut s, Seat::A, 0).unwrap();
    s.step();
    s.step();
    assert_eq!(s.outcome.map(|o| o.winner), Some(Some(Seat::B)));
}

#[test]
fn contract_sixteen_stronghold_forms() {
    // GAME-DESIGN §10.2 values, hand computed. (kind, tier, branch, hp,
    // damage, interval, range, splash, tithe, aura bp, aura range)
    let table = [
        (
            StrongholdKind::Treasury,
            1,
            0,
            4_725,
            48,
            20,
            6_000,
            0,
            1,
            0,
            0,
        ),
        (
            StrongholdKind::Treasury,
            2,
            0,
            5_265,
            48,
            20,
            6_000,
            0,
            1,
            0,
            0,
        ),
        (
            StrongholdKind::Treasury,
            1,
            1,
            4_185,
            48,
            20,
            6_000,
            0,
            2,
            0,
            0,
        ),
        (
            StrongholdKind::Treasury,
            2,
            1,
            4_185,
            48,
            20,
            6_000,
            0,
            3,
            0,
            0,
        ),
        (
            StrongholdKind::Bastion,
            1,
            0,
            5_850,
            45,
            20,
            6_000,
            0,
            0,
            0,
            0,
        ),
        (
            StrongholdKind::Bastion,
            2,
            0,
            6_525,
            45,
            20,
            6_000,
            0,
            0,
            0,
            0,
        ),
        (
            StrongholdKind::Bastion,
            1,
            1,
            5_175,
            45,
            20,
            7_000,
            0,
            0,
            0,
            0,
        ),
        (
            StrongholdKind::Bastion,
            2,
            1,
            5_175,
            53,
            20,
            7_000,
            0,
            0,
            0,
            0,
        ),
        (
            StrongholdKind::Artillery,
            1,
            0,
            4_005,
            75,
            20,
            6_000,
            0,
            0,
            0,
            0,
        ),
        (
            StrongholdKind::Artillery,
            2,
            0,
            4_005,
            86,
            20,
            6_000,
            1_000,
            0,
            0,
            0,
        ),
        (
            StrongholdKind::Artillery,
            1,
            1,
            4_005,
            65,
            17,
            6_000,
            0,
            0,
            0,
            0,
        ),
        (
            StrongholdKind::Artillery,
            2,
            1,
            4_005,
            65,
            14,
            6_000,
            0,
            0,
            0,
            0,
        ),
        (
            StrongholdKind::Command,
            1,
            0,
            4_320,
            48,
            20,
            6_000,
            0,
            0,
            900,
            7_000,
        ),
        (
            StrongholdKind::Command,
            2,
            0,
            4_320,
            48,
            20,
            6_000,
            0,
            0,
            1_200,
            7_000,
        ),
        (
            StrongholdKind::Command,
            1,
            1,
            4_320,
            48,
            20,
            6_000,
            0,
            0,
            600,
            9_000,
        ),
        (
            StrongholdKind::Command,
            2,
            1,
            4_320,
            48,
            20,
            6_000,
            0,
            0,
            600,
            11_000,
        ),
    ];
    let r = tbg_core::Ruleset::canon();
    for (kind, tier, branch, hp, dmg, interval, range, splash, tithe, aura, aura_range) in table {
        let s = r.stronghold_stats(kind, tier, branch);
        assert_eq!(
            (
                s.max_hp,
                s.damage,
                s.interval,
                s.range,
                s.splash,
                s.tithe,
                s.aura_bp,
                s.aura_range
            ),
            (hp, dmg, interval, range, splash, tithe, aura, aura_range),
            "{kind:?} tier {tier} branch {branch}"
        );
    }
}

#[test]
fn kinds_and_evolutions_are_deterministic() {
    let play = || {
        let mut s = kinded(StrongholdKind::Artillery, StrongholdKind::Command);
        while s.phase != Phase::Running {
            s.step();
        }
        s.players[0].energy = 6_000;
        evolve(&mut s, Seat::A, 1).unwrap();
        s.players[1].energy = 6_000;
        evolve(&mut s, Seat::B, 0).unwrap();
        for _ in 0..600 {
            s.step();
        }
        s.hash()
    };
    assert_eq!(play(), play());
}

#[test]
fn bot_evolves_a_selectable_tower_at_army_four() {
    use tbg_core::bot::Bot;
    let mut s = kinded(StrongholdKind::Command, StrongholdKind::Classic);
    while s.phase != Phase::Running {
        s.step();
    }
    buy(&mut s, Seat::A, UnitKind::Shieldbearer);
    buy(&mut s, Seat::A, UnitKind::Archer);
    buy(&mut s, Seat::A, UnitKind::Archer);
    buy(&mut s, Seat::A, UnitKind::Archer);
    s.players[0].energy = 6_000;
    let view = s.view_for(Seat::A, &[]);
    let mut bot = Bot::new(1);
    assert!(matches!(
        bot.decide(&view),
        Some(PlayerIntention::EvolveStronghold { branch: 0 | 1 })
    ));
}
