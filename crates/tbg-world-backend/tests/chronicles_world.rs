//! Chronicles catalog against the world: shipped shape, economy and trust budgets, and the world cross-check's negative cases (`ADR-0067` C-N01, C-R02, C-R03).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use tbg_world_backend::content::{
    Availability, BackendCatalog, QuestCategory, QuestDef, RepeatPolicy, RiskNotice, Waypoint,
    WaypointTarget,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

fn catalog() -> BackendCatalog {
    BackendCatalog::load_from_dir(&root().join("backend")).expect("shipped catalog loads")
}

/// Runs the world cross-check and returns its error text (empty when it passes).
fn cross_check(c: &BackendCatalog) -> String {
    match c.validate_against_world_and_assets(&root(), None) {
        Ok(_) => String::new(),
        Err(e) => e.to_string(),
    }
}

fn expect_problem(c: &BackendCatalog, needle: &str) {
    let err = cross_check(c);
    assert!(err.contains(needle), "expected {needle:?} in: {err}");
}

fn live(c: &BackendCatalog) -> impl Iterator<Item = &QuestDef> {
    c.quests
        .values()
        .filter(|q| q.availability == Availability::Live)
}

fn objective_mut<'a>(
    c: &'a mut BackendCatalog,
    quest: &str,
    objective: &str,
) -> &'a mut tbg_world_backend::content::ObjectiveDef {
    c.quests
        .get_mut(quest)
        .unwrap()
        .steps
        .iter_mut()
        .flat_map(|s| s.objectives.iter_mut())
        .find(|o| o.id == objective)
        .expect("objective exists")
}

#[test]
fn the_shipped_chronicles_match_the_world() {
    let c = catalog();
    assert_eq!(cross_check(&c), "");
    let report = c.validate_against_world_and_assets(&root(), None).unwrap();
    assert_eq!(report.chronicle_quests_verified, c.quests.len());
}

#[test]
fn the_catalog_has_the_planned_shape() {
    let c = catalog();
    let mut mains: BTreeMap<&str, usize> = BTreeMap::new();
    for q in c
        .quests
        .values()
        .filter(|q| q.category == QuestCategory::Main)
    {
        *mains.entry(q.chapter.as_deref().unwrap()).or_default() += 1;
    }
    let expected = [
        ("ch01_first_steps", 10),
        ("ch02_explorer_city", 10),
        ("ch03_outer_forest", 8),
        ("ch04_frontier_economy", 12),
        ("ch05_frontier_atlas", 30),
        ("ch06_lawless_frontier", 15),
        ("ch07_colossi", 10),
    ];
    assert_eq!(mains, expected.into_iter().collect());
    let contracts = live(&c).filter(|q| q.is_contract()).count();
    let side = live(&c)
        .filter(|q| q.category != QuestCategory::Main && !q.is_contract())
        .count();
    // ADR-0069/ADR-0070: the Seamless Frontier adds optional arena and wildlife side chains; up to
    // eight more wildlife quests arrive as held species are released with their models.
    assert!((30..=80).contains(&side), "side quests: {side}");
    assert!((20..=30).contains(&contracts), "contracts: {contracts}");
    assert!(
        (145..=210).contains(&c.quests.len()),
        "total: {}",
        c.quests.len()
    );
    // The shipped first-chapter ids never change (progress is stored under them).
    for id in [
        "ch01_q01_welcome",
        "ch01_q02_gear_and_map",
        "ch01_q03_mount_up",
        "ch01_q04_capybara_pen",
    ] {
        assert!(c.quests.contains_key(id), "{id}");
    }
}

#[test]
fn contract_pools_are_varied_and_a_full_draw_stays_under_the_caps() {
    let c = catalog();
    let limits = c.chronicles.contracts;
    for (repeat, slots, cap) in [
        (
            RepeatPolicy::Daily,
            limits.daily_slots,
            limits.daily_coin_cap,
        ),
        (
            RepeatPolicy::Weekly,
            limits.weekly_slots,
            limits.weekly_coin_cap,
        ),
    ] {
        let mut pools: BTreeMap<&str, usize> = BTreeMap::new();
        let mut coins = Vec::new();
        for q in live(&c).filter(|q| q.repeat == repeat) {
            *pools.entry(q.pool.as_deref().unwrap()).or_default() += 1;
            coins.push(q.rewards.coins);
            assert!(!q.abandonable && q.giver.is_some(), "{}", q.id);
        }
        assert!(
            pools.len() >= usize::from(slots),
            "{repeat:?} pools {pools:?}"
        );
        assert!(
            pools.values().all(|n| *n >= 3),
            "{repeat:?} pools {pools:?}"
        );
        coins.sort_unstable_by(|a, b| b.cmp(a));
        let best: u32 = coins.iter().take(usize::from(slots)).sum();
        assert!(best <= cap, "{repeat:?} best draw {best} > cap {cap}");
    }
}

/// Trust earned from one-time live quests, per resident.
fn one_time_trust(c: &BackendCatalog, skip: Option<&str>) -> BTreeMap<String, u32> {
    let mut out: BTreeMap<String, u32> = BTreeMap::new();
    for q in live(c).filter(|q| !q.is_contract() && Some(q.id.as_str()) != skip) {
        for t in &q.rewards.trust {
            *out.entry(t.npc.clone()).or_default() += u32::from(t.points);
        }
    }
    out
}

#[test]
fn trust_milestones_and_trust_gates_are_reachable_without_contracts() {
    let c = catalog();
    let earned = one_time_trust(&c, None);
    for m in &c.chronicles.trust_milestones {
        let have = earned.get(&m.npc).copied().unwrap_or(0);
        assert!(
            have >= u32::from(m.at),
            "{} milestone {} but only {have}",
            m.npc,
            m.at
        );
        assert!(m.reward.coins <= 200);
    }
    for q in live(&c).filter(|q| q.requires_trust > 0) {
        let giver = q.giver.as_deref().unwrap();
        let have = one_time_trust(&c, Some(&q.id))
            .get(giver)
            .copied()
            .unwrap_or(0);
        assert!(
            have >= u32::from(q.requires_trust),
            "{} needs {}",
            q.id,
            q.requires_trust
        );
    }
}

#[test]
fn a_giver_must_be_a_resident_that_hosts_quests() {
    let mut c = catalog();
    c.quests.get_mut("ch02_q01_explorer_bank").unwrap().giver = Some("resident-nobody".into());
    expect_problem(&c, "giver resident-nobody is not a world resident");
    let mut c = catalog();
    c.quests.get_mut("ch02_q01_explorer_bank").unwrap().turn_in =
        Some("resident-player-market".into());
    expect_problem(
        &c,
        "turn_in resident-player-market does not offer the quests capability",
    );
}

#[test]
fn every_quest_host_offers_a_live_quest() {
    let mut c = catalog();
    for q in c.quests.values_mut() {
        if q.giver.as_deref() == Some("resident-basalt-quarry") {
            q.availability = Availability::Prepared;
            q.requires.clear();
        }
    }
    // Quests that required the now-prepared ones are irrelevant to this check.
    expect_problem(&c, "quest host resident-basalt-quarry offers no live quest");
}

#[test]
fn a_waypoint_must_resolve_inside_its_region() {
    let mut c = catalog();
    objective_mut(&mut c, "ch01_q05_training_yard", "o_yard").waypoint = Some(Waypoint {
        region: "capital".into(),
        at: WaypointTarget::Place("beginners-training".into()),
    });
    expect_problem(&c, "does not resolve in capital");
    let mut c = catalog();
    let o = objective_mut(&mut c, "ch01_q05_training_yard", "o_yard");
    o.waypoint = Some(Waypoint {
        region: "beginners-city".into(),
        at: WaypointTarget::Point {
            x_cm: 999_999,
            z_cm: 0,
        },
    });
    expect_problem(&c, "outside bounds or not walkable");
}

#[test]
fn a_literal_point_waypoint_cannot_sit_inside_an_obstacle() {
    let mut c = catalog();
    let o = objective_mut(&mut c, "ch07_q05_ancestral_toxodon", "o_relic");
    o.waypoint = Some(Waypoint {
        region: "frozen-desert".into(),
        at: WaypointTarget::Point {
            x_cm: -3_650,
            z_cm: 3_750,
        },
    });
    expect_problem(&c, "outside bounds or not walkable");
}

#[test]
fn spatial_targets_resolve_in_the_declared_region() {
    let mut c = catalog();
    objective_mut(&mut c, "ch01_q05_training_yard", "o_yard").target = "forest-gate".into();
    expect_problem(&c, "place forest-gate is not on the beginners-city map");
    let mut c = catalog();
    let o = objective_mut(&mut c, "ch01_q10_road_to_explorer_city", "o_road");
    o.region = Some("atlantis".into());
    expect_problem(&c, "region filter atlantis is not a world region");
}

#[test]
fn a_kill_target_must_spawn_in_its_region() {
    let mut c = catalog();
    let o = objective_mut(&mut c, "ch01_q04_capybara_pen", "o_kill");
    o.target = "tyrannosaurus_rex".into();
    expect_problem(
        &c,
        "KillCreature target tyrannosaurus_rex does not live in beginners-city",
    );
    let mut c = catalog();
    let o = objective_mut(&mut c, "contract_weekly_ironfang_bounty", "o_kill");
    o.target = "frost_crown".into();
    expect_problem(
        &c,
        "KillBandit target frost_crown does not live in sand-desert",
    );
}

#[test]
fn lawless_spawns_demand_a_lawless_notice_and_competitive_is_not_enough() {
    let mut c = catalog();
    let q = c.quests.get_mut("contract_weekly_frost_bounty").unwrap();
    assert_eq!(q.risk, RiskNotice::Lawless);
    q.risk = RiskNotice::Wild;
    expect_problem(
        &c,
        "contract_weekly_frost_bounty: declares Wild risk but its objectives demand Lawless",
    );
    c.quests
        .get_mut("contract_weekly_frost_bounty")
        .unwrap()
        .risk = RiskNotice::Competitive;
    expect_problem(
        &c,
        "declares Competitive risk but its objectives demand Lawless",
    );
}

#[test]
fn wild_objectives_cannot_be_sold_as_safe() {
    let mut c = catalog();
    c.quests
        .get_mut("contract_daily_capybara_cull")
        .unwrap()
        .risk = RiskNotice::Safe;
    expect_problem(
        &c,
        "contract_daily_capybara_cull: declares Safe risk but its objectives demand Wild",
    );
}

#[test]
fn a_guaranteed_drop_needs_the_item_in_the_creature_loot() {
    let mut c = catalog();
    let drop = objective_mut(&mut c, "ch07_q05_ancestral_toxodon", "o_relic");
    assert!(drop.guaranteed_drop_from.is_some());
    drop.guaranteed_drop_from = Some("capybara".into());
    expect_problem(&c, "capybara's loot never holds ancestral_relic");
}

#[test]
fn each_chapter_opens_after_the_previous_one_closes() {
    let mut c = catalog();
    c.quests
        .get_mut("ch03_q01_capybara_meadow")
        .unwrap()
        .requires
        .clear();
    expect_problem(
        &c,
        "ch03_q01_capybara_meadow: opens ch03_outer_forest but does not require ch02_q10_forest_gate",
    );
}

#[test]
fn prepared_quests_are_never_drawn_and_contract_caps_hold() {
    let mut c = catalog();
    let q = c.quests.get_mut("contract_daily_tonic").unwrap();
    q.availability = Availability::Prepared;
    expect_problem(
        &c,
        "contract_daily_tonic: a prepared quest cannot be a contract",
    );
    let mut c = catalog();
    c.quests
        .get_mut("contract_daily_tonic")
        .unwrap()
        .rewards
        .coins = 100;
    expect_problem(&c, "Daily contracts can pay");
}

#[test]
fn prepared_quests_are_named_and_honest() {
    let c = catalog();
    let prepared: BTreeSet<&str> = c
        .quests
        .values()
        .filter(|q| q.availability == Availability::Prepared)
        .map(|q| q.id.as_str())
        .collect();
    assert_eq!(prepared, BTreeSet::from(["side_nilo_ancestral_bond"]));
}
