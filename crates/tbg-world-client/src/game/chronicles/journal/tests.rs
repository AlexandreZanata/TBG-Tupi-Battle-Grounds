//! Journal grouping and action rules (`ADR-0067` §7, C-J01).

use tbg_world_protocol::{
    ChronicleActiveRow, ChronicleCampaign, ChroniclePeriods, ChronicleResult, ChronicleStatus,
    ChroniclesView,
};

use super::model::{self, Heading, Row, Tab};
use crate::game::chronicles::{
    catalog::catalog,
    state::{Chronicles, QuestState},
};

fn journal() -> Chronicles {
    let mut journal = Chronicles::default();
    let row = |quest: &str, status, counts: &[u16]| ChronicleActiveRow {
        quest: quest.into(),
        occurrence: 0,
        revision: 1,
        status,
        counts: counts.to_vec(),
    };
    journal.apply(ChroniclesView {
        revision: 3,
        result: ChronicleResult::Ready,
        full: true,
        campaign: ChronicleCampaign::Started,
        tracked: Some("ch01_q02_gear_and_map".into()),
        active: vec![
            row("ch01_q02_gear_and_map", ChronicleStatus::Active, &[1, 0, 0]),
            row("ch01_q03_mount_up", ChronicleStatus::Ready, &[1, 1]),
        ],
        closed: Vec::new(),
        done: vec!["ch01_q01_welcome".into()],
        offers: Vec::new(),
        trust: Vec::new(),
        titles: Vec::new(),
        markers: Vec::new(),
        notices: Vec::new(),
        periods: ChroniclePeriods::default(),
        wallet_balance: None,
    });
    journal
}

fn index(id: &str) -> usize {
    catalog()
        .quests
        .iter()
        .position(|q| q.id == id)
        .expect("catalog quest")
}

#[test]
fn adr0067_quests_tab_groups_by_state_in_priority_order() {
    let rows = model::rows(catalog(), &journal(), Tab::Quests);
    assert_eq!(
        rows,
        vec![
            Row::Heading(Heading::Ready),
            Row::Quest(index("ch01_q03_mount_up")),
            Row::Heading(Heading::Active),
            Row::Quest(index("ch01_q02_gear_and_map")),
            Row::Heading(Heading::Done),
            Row::Quest(index("ch01_q01_welcome")),
        ]
    );
}

#[test]
fn adr0067_campaign_tab_lists_revealed_quests_and_folds_locked_ones() {
    let rows = model::rows(catalog(), &journal(), Tab::Campaign);
    assert_eq!(rows.first(), Some(&Row::Heading(Heading::Chapter(0))));
    // Done, active and ready quests of the first chapter are listed; locked ones fold.
    let listed = model::quests(&rows).count();
    let hidden: usize = rows
        .iter()
        .map(|r| if let Row::Hidden(n) = r { *n } else { 0 })
        .sum();
    assert_eq!(listed, 3);
    assert_eq!(
        listed + hidden,
        catalog()
            .quests
            .iter()
            .filter(|q| q.chapter.is_some())
            .count()
    );
    assert!(model::rows(catalog(), &journal(), Tab::Trust).is_empty());
}

#[test]
fn adr0067_detail_actions_follow_in_person_rules() {
    let j = journal();
    let q02 = catalog().quest("ch01_q02_gear_and_map").expect("q02");
    let acts = model::actions(q02, j.state(&q02.id), j.tracked.as_deref());
    assert_eq!(acts.track, Some(true));
    assert!(!acts.claim && !acts.accept);
    // Ready with Aruan as the recipient: claimed in person, not from the journal.
    let q03 = catalog().quest("ch01_q03_mount_up").expect("q03");
    let acts = model::actions(q03, QuestState::Ready, None);
    assert!(!acts.claim && acts.in_person);
    assert_eq!(
        model::contact(q03, QuestState::Ready),
        Some("resident-aruan")
    );
    // Offered by a giver: accepted in conversation.
    let acts = model::actions(q03, QuestState::Offered { expires_unix: 0 }, None);
    assert!(!acts.accept && acts.in_person);
}

#[test]
fn adr0067_tabs_cycle_both_ways() {
    assert_eq!(Tab::Campaign.next(false), Tab::Quests);
    assert_eq!(Tab::Campaign.next(true), Tab::Trust);
    assert!(!Tab::Trust.lists());
}
