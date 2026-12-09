//! Content upgrade/quest target validation and live session/handoff/fencing/tx-latency metrics (`BE001`, `BE025`).

use std::collections::BTreeSet;

use tbg_world_backend::content::{Localized, ObjectiveDef, QuestObjectiveKind, StepDef, StepMode};
use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::live_content::LiveContentManager;
use tbg_world_backend::rolling_deploy::{ReleaseCompatibility, WorkerSlot};

use crate::support::{headroom, load_catalog, revision, snapshot};

/// ADR-0069 Frontier Fauna backend rows; each is held until its species' models are published.
const FRONTIER_FAUNA: [&str; 7] = [
    "protoceratops",
    "oviraptor",
    "woolly_mammoth",
    "woolly_mammoth_alpha",
    "woolly_rhino",
    "dire_wolf",
    "megalania",
];

fn text(pt: &str, en: &str) -> Localized {
    Localized {
        pt_br: pt.into(),
        en_us: en.into(),
    }
}

#[test]
fn content_validation_rejects_unknown_upgrade_targets_and_quest_objective_targets() {
    let base = load_catalog();
    base.validate_internal().unwrap();
    let candidate = base.revision + 1;

    // Unknown recipe upgrade_target_item_id -> rejected (BE001-I03).
    let mut bad_upgrade = revision(&base, candidate);
    bad_upgrade
        .recipes
        .get_mut("upgrade_frontier_weapon")
        .unwrap()
        .upgrade_target_item_id = Some("nonexistent_weapon".into());
    assert!(matches!(
        bad_upgrade.validate_internal(),
        Err(BackendError::ContentValidation(m)) if m.contains("upgrade_target_item_id")
    ));

    // Stackable upgrade_target_item_id -> rejected.
    let mut stack_upgrade = revision(&base, candidate);
    stack_upgrade
        .recipes
        .get_mut("upgrade_frontier_weapon")
        .unwrap()
        .upgrade_target_item_id = Some("wood".into());
    assert!(matches!(
        stack_upgrade.validate_internal(),
        Err(BackendError::ContentValidation(m)) if m.contains("non-stackable")
    ));

    // Unknown recipe station_id -> rejected.
    let mut bad_station = revision(&base, candidate);
    bad_station
        .recipes
        .get_mut("frontier_weapon_recipe")
        .unwrap()
        .station_id = Some("missing_anvil".into());
    assert!(matches!(
        bad_station.validate_internal(),
        Err(BackendError::ContentValidation(m)) if m.contains("unknown station")
    ));

    // Unknown targets are rejected for every kind the backend catalog can resolve (BE001-I03).
    // Regions, NPCs, buildings and places are resolved against the world catalog instead.
    let bad_objectives = [
        (QuestObjectiveKind::KillCreature, "ghost_dragon"),
        (QuestObjectiveKind::KillBandit, "ghost_gang"),
        (QuestObjectiveKind::CollectItem, "ghost_item"),
        (QuestObjectiveKind::DeliverItem, "ghost_item"),
        (QuestObjectiveKind::BuyItem, "ghost_item"),
        (QuestObjectiveKind::UiAction, "ghost_action"),
        (QuestObjectiveKind::CraftItem, "wood"), // exists as item, but no recipe crafts wood
        (QuestObjectiveKind::CraftItem, "ghost_craft"),
    ];
    for (kind, target) in bad_objectives {
        let mut bad_quest = revision(&base, candidate);
        bad_quest
            .quests
            .get_mut("ch01_q04_capybara_pen")
            .unwrap()
            .steps = vec![StepDef {
            id: "s1".into(),
            mode: StepMode::All,
            title: text("Etapa", "Step"),
            objectives: vec![ObjectiveDef {
                id: "o_bad".into(),
                kind,
                target: target.into(),
                count: 1,
                text: text("Objetivo", "Objective"),
                region: None,
                retroactive: false,
                waypoint: None,
                guaranteed_drop_from: None,
                group: None,
            }],
        }];
        assert!(
            matches!(
                bad_quest.validate_internal(),
                Err(BackendError::ContentValidation(m)) if m.contains("does not exist")
            ),
            "expected ContentValidation for {kind:?} -> {target}"
        );
    }

    // Zero count on a quest objective -> rejected.
    let mut zero_count = revision(&base, candidate);
    zero_count
        .quests
        .get_mut("ch01_q04_capybara_pen")
        .unwrap()
        .steps[0]
        .objectives[0]
        .count = 0;
    assert!(matches!(
        zero_count.validate_internal(),
        Err(BackendError::ContentValidation(_))
    ));

    // LiveContentManager also refuses staging a candidate with an invalid upgrade target.
    let mut live = LiveContentManager::new(base, 0);
    assert!(matches!(
        live.stage_candidate(bad_upgrade, &BTreeSet::new(), "ops"),
        Err(BackendError::ContentValidation(_))
    ));
}

// ---------------------------------------------------------------- metrics (BE025)

#[test]
fn metrics_track_sessions_handoffs_fencing_regions_and_tx_latency_without_dead_tick_fields() {
    use tbg_world_backend::accounts::{AccountRole, AuthConfig};
    use tbg_world_backend::engine::BackendEngine;

    let mut engine = BackendEngine::new(1, load_catalog(), AuthConfig::fast_test(), 1_000);
    let acc = engine
        .accounts
        .register(
            "metrics_u",
            None,
            "StrongPass!2026",
            AccountRole::Player,
            "ip1",
            1_000,
        )
        .unwrap();
    let c1 = engine.create_character(acc, "CapChar", "capital").unwrap();
    let _c2 = engine
        .create_character(acc, "ForChar", "outer-forest")
        .unwrap();
    engine.characters.get_mut(&c1).unwrap().x_cm = 1_200;
    engine.characters.get_mut(&c1).unwrap().z_cm = 800;

    // 1. Sessions and region player counts are fed live.
    assert_eq!(engine.metrics_snapshot_at(1_500).active_sessions, 0);
    let sess = engine
        .login("metrics_u", "StrongPass!2026", "ip1", 2_000)
        .unwrap();
    let snap = engine.metrics_snapshot_at(2_001);
    assert_eq!(snap.active_sessions, 1);
    // Capital plus every region with backend creatures. ADR-0069 hunting grounds (Sand Desert,
    // Frozen Desert, Scorched Lands) join only as their held species ship with their models.
    let catalog = load_catalog();
    let frontier: BTreeSet<&str> = catalog
        .creatures
        .values()
        .filter(|c| FRONTIER_FAUNA.contains(&c.id.as_str()))
        .map(|c| c.region_id.as_str())
        .collect();
    assert_eq!(
        snap.active_regions,
        6 + u64::try_from(frontier.len()).unwrap()
    );
    assert_eq!(snap.region_players.get("river-basin"), Some(&0));
    assert_eq!(snap.region_players.get("ancient-highlands"), Some(&0));
    assert_eq!(snap.region_players.get("capital"), Some(&1));
    assert_eq!(snap.region_players.get("outer-forest"), Some(&1));
    // Past session TTL -> active_sessions drops to 0.
    assert_eq!(
        engine
            .metrics_snapshot_at(sess.expires_at_ms + 1)
            .active_sessions,
        0
    );
    engine.accounts.logout(&sess.access_token, 2_010).unwrap();
    assert_eq!(engine.metrics_snapshot_at(2_011).active_sessions, 0);

    // 2. Rolling deploy handoff count, max pause ms, and fencing rejections are fed live.
    let dep = engine
        .deploy
        .begin_rolling_deploy(
            WorkerSlot::A,
            ReleaseCompatibility::CompatibleRolling,
            headroom(),
            3_000,
        )
        .unwrap();
    let g = engine
        .deploy
        .start_region_drain(dep, "outer-forest", 3_010)
        .unwrap();
    // Stale write while draining -> fencing rejection #1.
    assert!(
        engine
            .deploy
            .verify_owner_generation("outer-forest", WorkerSlot::A, g)
            .is_err()
    );
    let (_, next_g, _) = engine
        .deploy
        .commit_region_handoff(dep, snapshot("outer-forest", g), 3_055)
        .unwrap();
    engine
        .gateway
        .update_route("outer-forest", WorkerSlot::B, next_g, false)
        .unwrap();
    // Stale gateway reply from Worker A (gen 1) -> fencing rejection #2.
    assert!(
        engine
            .gateway
            .accept_worker_reply("outer-forest", WorkerSlot::A, g)
            .is_err()
    );
    // Stale route regression -> fencing rejection #3.
    assert!(
        engine
            .gateway
            .update_route("outer-forest", WorkerSlot::A, g, false)
            .is_err()
    );

    // 3. Economic transaction duration samples are recorded on real commits.
    engine
        .ledger
        .credit_from_mint(c1, 100, Uuid128::from_u128(1), "seed", 3_100)
        .unwrap();
    engine
        .npc_buy(
            c1,
            "frontier_trader",
            "healing_herb",
            1,
            engine.catalog().shops["frontier_trader"].price_revision,
            Uuid128::from_u128(2),
            3_101,
        )
        .unwrap();
    assert_eq!(engine.economic_tx_sample_count(), 1);

    let after = engine.metrics_snapshot_at(3_102);
    assert_eq!(after.rolling_handoffs_total, 1);
    assert_eq!(after.rolling_handoff_pause_ms_max, 45);
    assert_eq!(after.fencing_rejections_total, 3);
    assert_eq!(after.economic_tx_total, 1);

    // 4. Prometheus output includes real metrics and omits removed dead tick metrics.
    let prom = after.render_prometheus();
    assert!(prom.contains("tbg_backend_active_sessions 0"));
    assert!(prom.contains("tbg_backend_rolling_handoffs_total 1"));
    assert!(prom.contains("tbg_backend_rolling_handoff_pause_ms_max 45"));
    assert!(prom.contains("tbg_backend_fencing_rejections_total 3"));
    assert!(prom.contains("tbg_backend_region_players{region=\"capital\"} 1"));
    assert!(prom.contains("tbg_backend_economic_tx_micros_p95 "));
    assert!(!prom.contains("tbg_backend_delayed_ticks_total"));
    assert!(!prom.contains("tbg_backend_tick_duration_micros_p95"));
    assert!(!prom.contains("tbg_backend_tick_duration_micros_p99"));
}

// ---------------------------------------------------------------- ADR-0028 & asset pack
