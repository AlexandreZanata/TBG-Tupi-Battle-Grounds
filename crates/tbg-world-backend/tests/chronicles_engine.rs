//! Chronicles engine behaviour over the shipped catalog: event-driven progress, step gating,
//! single-use claims, revision-safe reconcile, markers, contracts and validation (`ADR-0067`
//! P-01..P-06, C-V01..C-V20).

use tbg_world_backend::content::{
    BackendCatalog, QuestCategory, QuestObjectiveKind as K, RepeatPolicy,
};
use tbg_world_backend::quests::{
    AcceptError, CampaignState, Change, CharacterQuests, ChronicleEvent, ChronicleIndex, Marker,
    Periods, QuestStatus, draw_contracts, plan_claim,
};

fn catalog() -> BackendCatalog {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
    BackendCatalog::load_from_dir(&root).expect("shipped catalog loads")
}

const NOW: u64 = 1_800_000_000_000;

fn periods() -> Periods {
    Periods::at(NOW / 1_000)
}

fn claim(c: &BackendCatalog, q: &mut CharacterQuests, id: &str) {
    let occurrence = q.claimable(id).expect("ready").occurrence;
    let def = &c.quests[id];
    let plan = plan_claim(
        c,
        def,
        occurrence,
        |n| q.trust_percent(n),
        |t| q.titles.contains(t),
        0,
    );
    q.finish_claim(&plan, NOW);
}

#[test]
fn the_shipped_catalog_has_no_problems() {
    let c = catalog();
    assert_eq!(c.chronicle_problems(), Vec::<String>::new());
    assert!(c.quests.values().filter(|q| q.auto_accept).count() <= 1);
}

#[test]
fn chapter_one_unfolds_from_events_and_claims_once() {
    let c = catalog();
    let index = ChronicleIndex::build(&c);
    let mut q = CharacterQuests::new(CampaignState::Pending);
    q.accept(&c, "ch01_q01_welcome", periods(), &[], NOW)
        .unwrap();

    // Ids are matched case-insensitively and normalised once.
    let talk = ChronicleEvent::new(K::InteractWithNpc, "Resident-Aruan", 1);
    let changes = q.apply(&index, &c, &talk, NOW);
    assert!(matches!(changes.last(), Some(Change::Ready { quest }) if quest == "ch01_q01_welcome"));
    assert_eq!(
        q.markers(&c, &[], &[]).get("resident-aruan"),
        Some(&Marker::ReadyToTurnIn)
    );
    // The same event again changes nothing: the objective is full.
    assert!(q.apply(&index, &c, &talk, NOW).is_empty());

    claim(&c, &mut q, "ch01_q01_welcome");
    assert_eq!(q.campaign, CampaignState::Started);
    assert_eq!(q.trust_percent("resident-aruan"), 5);
    assert!(q.is_claimed("ch01_q01_welcome", 0));
    assert_eq!(
        q.accept(&c, "ch01_q01_welcome", periods(), &[], NOW).err(),
        Some(AcceptError::AlreadyDone)
    );
    // Chapter order: q03 stays locked until q02 is claimed.
    assert_eq!(
        q.accept(&c, "ch01_q03_mount_up", periods(), &[], NOW).err(),
        Some(AcceptError::Locked)
    );
    q.accept(&c, "ch01_q02_gear_and_map", periods(), &[], NOW)
        .unwrap();
}

#[test]
fn later_steps_ignore_events_until_their_turn() {
    let c = catalog();
    let index = ChronicleIndex::build(&c);
    let mut q = CharacterQuests::new(CampaignState::Started);
    for id in ["ch01_q01_welcome", "ch01_q02_gear_and_map"] {
        if id == "ch01_q02_gear_and_map" {
            let plan_q1 = q.claimable("ch01_q01_welcome").is_ok();
            assert!(plan_q1);
            claim(&c, &mut q, "ch01_q01_welcome");
        }
        q.accept(&c, id, periods(), &[], NOW).unwrap();
        if id == "ch01_q01_welcome" {
            q.apply(
                &index,
                &c,
                &ChronicleEvent::new(K::InteractWithNpc, "resident-aruan", 1),
                NOW,
            );
        }
    }
    // Equipping first (step 2) counts for nothing while step 1 is open.
    let equip = ChronicleEvent::new(K::EquipItem, "besta_aprendiz", 1);
    assert!(q.apply(&index, &c, &equip, NOW).is_empty());
    q.apply(
        &index,
        &c,
        &ChronicleEvent::new(K::UiAction, "bag_opened", 1),
        NOW,
    );
    q.apply(
        &index,
        &c,
        &ChronicleEvent::new(K::UiAction, "map_opened", 1),
        NOW,
    );
    let progress = &q.active["ch01_q02_gear_and_map"];
    assert_eq!(progress.step(&c.quests["ch01_q02_gear_and_map"]), 1);
    // The wildcard equip objective now takes any item.
    q.apply(&index, &c, &equip, NOW);
    assert_eq!(q.active["ch01_q02_gear_and_map"].status, QuestStatus::Ready);
}

#[test]
fn counters_are_capped_and_a_revision_keeps_progress_by_objective_id() {
    let mut c = catalog();
    let index = ChronicleIndex::build(&c);
    let mut q = CharacterQuests::new(CampaignState::Started);
    q.done.insert(("ch01_q01_welcome".into(), 0));
    q.done.insert(("ch01_q02_gear_and_map".into(), 0));
    q.done.insert(("ch01_q03_mount_up".into(), 0));
    q.accept(&c, "ch01_q04_capybara_pen", periods(), &[], NOW)
        .unwrap();
    let kill =
        ChronicleEvent::new(K::KillCreature, "capybara_juvenile", 1).in_region("beginners-city");
    for _ in 0..5 {
        q.apply(&index, &c, &kill, NOW);
    }
    assert_eq!(
        q.active["ch01_q04_capybara_pen"].count("o_kill"),
        3,
        "capped at the required count"
    );
    // Wrong region does not count for a region-bound objective.
    let other =
        ChronicleEvent::new(K::KillCreature, "capybara_juvenile", 1).in_region("outer-forest");
    assert!(q.apply(&index, &c, &other, NOW).is_empty());

    // Revision 2 drops the pelt objective: the kill count survives, the dropped one is forgotten.
    let def = c.quests.get_mut("ch01_q04_capybara_pen").unwrap();
    def.revision = 2;
    def.steps[0].objectives.retain(|o| o.id == "o_kill");
    q.reconcile(&c, NOW);
    let progress = &q.active["ch01_q04_capybara_pen"];
    assert_eq!(progress.count("o_kill"), 3);
    assert_eq!(progress.revision, 2);
    assert_eq!(
        progress.step(&c.quests["ch01_q04_capybara_pen"]),
        1,
        "step one is complete"
    );
}

#[test]
fn a_claim_pays_titles_once_and_trust_never_exceeds_one_hundred() {
    let c = catalog();
    let def = &c.quests["ch01_q04_capybara_pen"];
    let first = plan_claim(&c, def, 0, |_| 95, |_| false, 0);
    assert_eq!(first.trust, vec![("resident-aruan".to_string(), 5, 100)]);
    assert_eq!(first.titles, vec!["title_apprentice".to_string()]);
    let again = plan_claim(&c, def, 0, |_| 100, |t| t == "title_apprentice", 0);
    assert!(again.titles.is_empty() && again.trust.is_empty());
    assert_eq!(
        again.coins, def.rewards.coins,
        "the coin payout is the quest's, not the engine's"
    );
}

fn with_contracts(c: &mut BackendCatalog) {
    c.chronicles.contracts.daily_slots = 2;
    c.chronicles.contracts.daily_coin_cap = 30;
    for n in 0..4 {
        let mut def = c.quests["ch01_q04_capybara_pen"].clone();
        def.id = format!("contract_hunt_{n}");
        def.category = QuestCategory::Daily;
        def.repeat = RepeatPolicy::Daily;
        def.pool = Some(format!("pool_{}", n % 2));
        def.requires.clear();
        def.chapter = None;
        def.giver = Some("resident-aruan".into());
        def.rewards.coins = 20;
        def.rewards.titles.clear();
        c.quests.insert(def.id.clone(), def);
    }
}

#[test]
fn contracts_are_deterministic_per_period_pool_spread_and_expire() {
    let mut c = catalog();
    with_contracts(&mut c);
    let mut q = CharacterQuests::new(CampaignState::Started);
    let seed = [7u8; 16];
    let today = draw_contracts(&c, &q, &seed, periods(), RepeatPolicy::Daily);
    assert_eq!(today.len(), 2);
    assert_eq!(
        today,
        draw_contracts(&c, &q, &seed, periods(), RepeatPolicy::Daily),
        "stable across reconnects"
    );
    let pools: std::collections::BTreeSet<_> =
        today.iter().map(|id| c.quests[id].pool.clone()).collect();
    assert_eq!(pools.len(), 2, "one contract per pool");

    q.accept(&c, &today[0], periods(), &today, NOW).unwrap();
    assert_eq!(
        q.accept(&c, "contract_hunt_0", periods(), &[], NOW).err(),
        Some(AcceptError::NotOffered),
        "an undrawn contract cannot be accepted"
    );
    // The next server day expires the unfinished occurrence.
    let tomorrow = Periods::at(NOW / 1_000 + 86_400);
    assert_eq!(q.expire(&c, tomorrow), vec![today[0].clone()]);
    assert!(q.active.is_empty());

    // The coin cap clips the payout of the contract that crosses it.
    let def = &c.quests[&today[0]];
    let plan = plan_claim(&c, def, tomorrow.day, |_| 0, |_| false, 20);
    assert_eq!((plan.coins, plan.coins_clipped), (10, true));
}

#[test]
fn the_validator_rejects_broken_content_with_objective_errors() {
    let mut c = catalog();
    let def = c.quests.get_mut("ch01_q04_capybara_pen").unwrap();
    def.requires.push("ghost_quest".into());
    def.rewards.coins = 5_000;
    def.rewards.titles.push("ghost_title".into());
    def.steps[0].objectives[1].guaranteed_drop_from = Some("ghost_beast".into());
    let problems = c.chronicle_problems().join("\n");
    for needle in [
        "unknown quest ghost_quest",
        "ceiling",
        "unknown title",
        "guaranteed_drop_from",
    ] {
        assert!(
            problems.contains(needle),
            "missing {needle:?} in:\n{problems}"
        );
    }
}

#[test]
fn a_catalog_cycle_is_reported() {
    let mut c = catalog();
    c.quests
        .get_mut("ch01_q01_welcome")
        .unwrap()
        .requires
        .push("ch01_q02_gear_and_map".into());
    assert!(
        c.chronicle_problems()
            .iter()
            .any(|p| p.contains("circular"))
    );
}

#[test]
fn rewards_and_deliveries_name_stackable_items_only() {
    // ADR-0067 C-R01: the claim fills bag stacks; instanced weapons never come from a quest,
    // and deliveries take stack units (§4) instead of item instances.
    let mut c = catalog();
    let def = c.quests.get_mut("ch01_q04_capybara_pen").unwrap();
    def.rewards.items.push(tbg_world_backend::content::ItemQty {
        item_id: "besta_tupi".into(),
        qty: 1,
    });
    let deliver = def
        .steps
        .iter_mut()
        .flat_map(|s| s.objectives.iter_mut())
        .find(|o| o.kind == K::DeliverItem)
        .unwrap();
    deliver.target = "*".into();
    let problems = c.chronicle_problems().join("\n");
    assert!(problems.contains("must be stackable"), "{problems}");
    assert!(
        problems.contains("delivery must name a stackable item"),
        "{problems}"
    );
}

fn open_capybara_pen(c: &BackendCatalog) -> CharacterQuests {
    let mut q = CharacterQuests::new(CampaignState::Started);
    for id in [
        "ch01_q01_welcome",
        "ch01_q02_gear_and_map",
        "ch01_q03_mount_up",
    ] {
        q.done.insert((id.to_string(), 0));
    }
    q.accept(c, "ch01_q04_capybara_pen", periods(), &[], NOW)
        .unwrap();
    q
}

#[test]
fn c_o05_guaranteed_drops_follow_the_remaining_count_of_the_current_step() {
    let c = catalog();
    let index = ChronicleIndex::build(&c);
    let mut q = open_capybara_pen(&c);
    // Ids from both namespaces name the same creature.
    assert_eq!(
        q.guaranteed_drops(&c, "capybara-juvenile"),
        vec![("capybara_pelt".to_string(), 3)]
    );
    assert!(q.guaranteed_drops(&c, "terror_bird_alpha").is_empty());
    q.apply(
        &index,
        &c,
        &ChronicleEvent::new(K::CollectItem, "capybara_pelt", 2),
        NOW,
    );
    assert_eq!(
        q.guaranteed_drops(&c, "capybara_juvenile"),
        vec![("capybara_pelt".to_string(), 1)]
    );
    q.apply(
        &index,
        &c,
        &ChronicleEvent::new(K::CollectItem, "capybara_pelt", 1),
        NOW,
    );
    assert!(q.guaranteed_drops(&c, "capybara_juvenile").is_empty());
}

#[test]
fn deliveries_open_with_their_step_and_count_only_for_the_receiving_quest() {
    let c = catalog();
    let index = ChronicleIndex::build(&c);
    let mut q = open_capybara_pen(&c);
    assert!(
        q.deliveries(&c, "resident-aruan").is_empty(),
        "C-O02: step two waits"
    );
    for (kind, target) in [
        (K::KillCreature, "capybara_juvenile"),
        (K::CollectItem, "capybara_pelt"),
    ] {
        let event = ChronicleEvent::new(kind, target, 3).in_region("beginners-city");
        q.apply(&index, &c, &event, NOW);
    }
    let open = q.deliveries(&c, "resident-aruan");
    assert_eq!(open.len(), 1);
    assert_eq!(
        (open[0].item.as_str(), open[0].remaining),
        ("capybara_pelt", 3)
    );
    assert!(q.deliveries(&c, "resident-explorer-bank").is_empty());
    let deliver = ChronicleEvent::new(K::DeliverItem, "capybara_pelt", 3);
    assert!(
        q.apply_where(&index, &c, &deliver, NOW, |quest| quest == "other")
            .is_empty()
    );
    q.apply_where(&index, &c, &deliver, NOW, |quest| {
        quest == "ch01_q04_capybara_pen"
    });
    assert_eq!(q.active["ch01_q04_capybara_pen"].status, QuestStatus::Ready);
}

#[test]
fn retroactive_objectives_and_notice_acks() {
    let c = catalog();
    let mut q = CharacterQuests::new(CampaignState::Started);
    q.done.insert(("ch01_q01_welcome".into(), 0));
    q.done.insert(("ch01_q02_gear_and_map".into(), 0));
    q.accept(&c, "ch01_q03_mount_up", periods(), &[], NOW)
        .unwrap();
    assert_eq!(
        q.retroactive(&c, "ch01_q03_mount_up"),
        vec![(K::Mount, "*".to_string())]
    );
    let seq = q.notices.back().unwrap().seq;
    assert!(q.ack(seq));
    assert!(q.notices.is_empty());
    assert!(!q.ack(seq));
}
