//! Unit tests of the resident Chronicles runtime (`ADR-0067`): views pushed only on change,
//! the interface rate limit, deterministic contracts and the per-tick cost with 200 explorers.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use tbg_world_backend::content::QuestObjectiveKind as K;
use tbg_world_backend::quests::{CampaignState, ChronicleEvent, Periods};
use tbg_world_core::content::Catalog;
use tokio::time::Instant;

use super::catalog::ChroniclesRuntime;
use super::resident::ResidentChronicles;
use super::{events, view};
use crate::persistence::chronicles::StoredChronicles;
use crate::persistence::ground::rules::Hunting;

const NOW_MS: u64 = 1_800_000_000_000;

fn runtime() -> ChroniclesRuntime {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let hunting = Arc::new(Hunting::load(&root).expect("shipped hunting content"));
    ChroniclesRuntime::new(hunting, &Catalog::shipped().expect("shipped catalog"))
}

fn stored(campaign: CampaignState, seed: u8, claimed: &[&str]) -> StoredChronicles {
    StoredChronicles {
        campaign,
        tracked: None,
        trust: BTreeMap::new(),
        titles: BTreeSet::new(),
        charts: BTreeSet::new(),
        seed: [seed; 16],
        daily: (0, 0),
        weekly: (0, 0),
        revision: 0,
        open: Vec::new(),
        claimed: claimed.iter().map(|q| (q.to_string(), 0)).collect(),
    }
}

fn periods() -> Periods {
    Periods::at(NOW_MS / 1_000)
}

/// A hydrated resident; `open` quests are accepted (prerequisites claimed first).
fn resident(
    rt: &ChroniclesRuntime,
    seed: u8,
    claimed: &[&str],
    open: &[&str],
) -> ResidentChronicles {
    let mut r = ResidentChronicles::default();
    r.hydrate(
        rt.catalog(),
        stored(CampaignState::Started, seed, claimed),
        NOW_MS,
    );
    r.redraw(rt.catalog(), periods());
    for quest in open {
        r.quests
            .accept(rt.catalog(), quest, periods(), &r.contracts, NOW_MS)
            .expect("quest accepted");
    }
    r
}

#[test]
fn w_01_first_view_is_full_then_patches_only_follow_changes() {
    let rt = runtime();
    let mut r = ResidentChronicles::default();
    r.hydrate(rt.catalog(), stored(CampaignState::Pending, 7, &[]), NOW_MS);
    r.redraw(rt.catalog(), periods());
    let now = Instant::now();
    assert!(view::due(&r, now), "a hydrated journal owes its first view");
    let first = view::build(rt.catalog(), &mut r, periods(), true, now);
    assert!(first.full);
    assert_eq!(
        first.revision, 1,
        "the next mutating intent names revision 1"
    );
    assert!(!view::due(&r, now), "nothing changed since the full view");

    r.quests
        .accept(
            rt.catalog(),
            "ch01_q01_welcome",
            periods(),
            &r.contracts,
            NOW_MS,
        )
        .expect("first quest accepted");
    r.changed.insert("ch01_q01_welcome".into());
    assert!(view::due(&r, now));
    let patch = view::build(rt.catalog(), &mut r, periods(), false, now);
    assert!(!patch.full);
    assert_eq!(
        patch.active.len(),
        1,
        "a patch carries only the changed quest"
    );
    assert_eq!(patch.active[0].quest, "ch01_q01_welcome");
    assert!(patch.revision > first.revision);
    assert!(!view::due(&r, now));
}

#[test]
fn w_02_interface_acknowledgements_are_rate_limited_per_second() {
    let mut r = ResidentChronicles::default();
    let start = Instant::now();
    let granted = (0..10).filter(|_| r.take_ui_budget(start)).count();
    assert_eq!(granted, usize::from(super::resident::UI_PER_SECOND));
    assert!(r.take_ui_budget(start + Duration::from_secs(1)));
}

#[test]
fn p_04_contract_draws_are_deterministic_in_the_persisted_seed() {
    let rt = runtime();
    let a = resident(&rt, 3, &[], &[]);
    let b = resident(&rt, 3, &[], &[]);
    assert_eq!(a.contracts, b.contracts);
    for id in &a.contracts {
        assert!(rt.catalog().quests.get(id).is_some_and(|d| d.is_contract()));
    }
}

#[test]
fn hooks_skip_kinds_no_objective_reacts_to() {
    let mut rt = runtime();
    let character = tbg_world_core::CharacterId::new(1).unwrap();
    let before = rt.inbox.len();
    // `ui_action` is used by the first chapter; the hook enqueues it.
    rt.emit_kind(character, K::UiAction, "bag_opened", 1, None);
    assert_eq!(rt.inbox.len(), before + 1);
    let kinds = [K::KillCreature, K::UiAction, K::Mount, K::EquipItem];
    assert!(kinds.iter().all(|k| rt.reacts_to(*k)));
}

/// Measures one Chronicles pass over 200 explorers that each receive a reacting kill event and
/// owe a patch: the engine apply plus the bounded view build. Run with `--ignored --nocapture`.
#[test]
#[ignore = "cost measurement; run explicitly"]
fn chronicles_tick_cost_with_200_explorers() {
    let mut rt = runtime();
    let prereq = [
        "ch01_q01_welcome",
        "ch01_q02_gear_and_map",
        "ch01_q03_mount_up",
    ];
    let mut residents: Vec<ResidentChronicles> = (0..200u8)
        .map(|i| resident(&rt, i, &prereq, &["ch01_q04_capybara_pen"]))
        .collect();
    let mut event = ChronicleEvent::new(K::KillCreature, "capybara_juvenile", 1);
    event.region = Some("beginners_city".into());
    let idle = ChronicleEvent::new(K::SellItem, "nothing_reacts", 1);
    let rounds = 20u32;
    let mut apply_total = Duration::ZERO;
    let mut build_total = Duration::ZERO;
    let mut idle_total = Duration::ZERO;
    let mut bytes_max = 0usize;
    for round in 0..rounds {
        let now = Instant::now();
        let started = std::time::Instant::now();
        for r in &mut residents {
            let _ = events::apply(&mut rt, r, &event, NOW_MS + u64::from(round));
        }
        apply_total += started.elapsed();
        let started = std::time::Instant::now();
        for r in &mut residents {
            if view::due(r, now) {
                let built = view::build(rt.catalog(), r, periods(), false, now);
                bytes_max = bytes_max.max(postcard_len(&built));
            }
        }
        build_total += started.elapsed();
        let started = std::time::Instant::now();
        for r in &mut residents {
            let _ = events::apply(&mut rt, r, &idle, NOW_MS);
        }
        idle_total += started.elapsed();
    }
    let per = |d: Duration| d.as_secs_f64() * 1_000.0 / f64::from(rounds);
    println!(
        "chronicles 200 explorers: apply {:.3} ms/tick, views {:.3} ms/tick, \
         non-reacting {:.3} ms/tick, largest patch {} bytes",
        per(apply_total),
        per(build_total),
        per(idle_total),
        bytes_max
    );
}

fn postcard_len(view: &tbg_world_protocol::ChroniclesView) -> usize {
    tbg_world_protocol::encode_server(&tbg_world_protocol::ServerMsg::Chronicles(view.clone()))
        .map_or(0, |b| b.len())
}
