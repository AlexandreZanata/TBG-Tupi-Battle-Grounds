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
