//! Full and patch view application (`ADR-0067` §6, W-02..W-04): replacement rules, ordering,
//! notice de-duplication and the change epochs the views repaint on.

use tbg_world_protocol::{
    ChronicleActiveRow, ChronicleCampaign, ChronicleMarkerRow, ChronicleNotice, ChronicleOfferRow,
    ChroniclePeriods, ChronicleResult, ChronicleStatus, ChronicleTrustRow, ChroniclesView,
};

use super::{Chronicles, QuestState, query};
use crate::game::chronicles::catalog::catalog;

fn view(revision: u64, full: bool) -> ChroniclesView {
    ChroniclesView {
        revision,
        result: ChronicleResult::Ready,
        full,
        campaign: ChronicleCampaign::Started,
        tracked: None,
        active: Vec::new(),
        closed: Vec::new(),
        done: Vec::new(),
        offers: Vec::new(),
        trust: Vec::new(),
        titles: Vec::new(),
        markers: Vec::new(),
        notices: Vec::new(),
        periods: ChroniclePeriods::default(),
        wallet_balance: None,
    }
}

fn row(quest: &str, status: ChronicleStatus, counts: &[u16]) -> ChronicleActiveRow {
    ChronicleActiveRow {
        quest: quest.into(),
        occurrence: 0,
        revision: 1,
        status,
        counts: counts.to_vec(),
    }
}

fn marker(npc: &str, marker: u8) -> ChronicleMarkerRow {
    ChronicleMarkerRow {
        npc: npc.into(),
        marker,
    }
}

fn notice(seq: u32, kind: u8) -> ChronicleNotice {
    ChronicleNotice {
        seq,
        kind,
        quest: "ch01_q01_welcome".into(),
        data: 0,
    }
}

#[test]
fn adr0067_full_view_replaces_and_patch_updates_by_id() {
    let mut journal = Chronicles::default();
    let mut full = view(4, true);
    full.active = vec![
        row("a_one", ChronicleStatus::Active, &[0]),
        row("b_two", ChronicleStatus::Active, &[1]),
    ];
    full.done = vec!["c_old".into()];
    full.trust = vec![ChronicleTrustRow {
        npc: "resident-aruan".into(),
        percent: 5,
    }];
    full.markers = vec![marker("resident-aruan", 4)];
    let applied = journal.apply(full);
    assert!(journal.known && applied.journal && applied.markers);
    assert_eq!(journal.revision, 4);

    let mut patch = view(5, false);
    patch.active = vec![row("a_one", ChronicleStatus::Ready, &[1])];
    patch.closed = vec!["b_two".into()];
    patch.done = vec!["b_two".into()];
    patch.markers = vec![marker("resident-aruan", 0), marker("resident-joana", 2)];
    patch.trust = vec![ChronicleTrustRow {
        npc: "resident-aruan".into(),
        percent: 15,
    }];
    let applied = journal.apply(patch);
    assert!(applied.markers);
    assert_eq!(journal.active.len(), 1);
    assert_eq!(journal.state("a_one"), QuestState::Ready);
    assert_eq!(journal.state("b_two"), QuestState::Done);
    assert_eq!(journal.state("c_old"), QuestState::Done);
    assert_eq!(journal.trust_of("resident-aruan"), 15);
    assert!(!journal.markers.contains_key("resident-aruan"));
    assert_eq!(journal.markers.get("resident-joana"), Some(&2));

    // A new full view forgets what the old one held.
    let applied = journal.apply(view(6, true));
    assert!(journal.active.is_empty() && journal.done.is_empty() && journal.markers.is_empty());
    assert!(applied.markers);
}

#[test]
fn adr0067_stale_patch_and_patch_before_full_are_ignored() {
    let mut journal = Chronicles::default();
    let mut early = view(3, false);
    early.active = vec![row("a_one", ChronicleStatus::Active, &[0])];
    journal.apply(early);
    assert!(!journal.known && journal.active.is_empty());

    journal.apply(view(8, true));
    let mut stale = view(7, false);
    stale.active = vec![row("a_one", ChronicleStatus::Active, &[0])];
    let applied = journal.apply(stale);
    assert!(!applied.journal && journal.active.is_empty());
    assert_eq!(journal.revision, 8);
}

#[test]
fn adr0067_offers_are_always_the_complete_list() {
    let mut journal = Chronicles::default();
    let mut full = view(2, true);
    full.offers = vec![ChronicleOfferRow {
        quest: "d_daily".into(),
        expires_unix: 99,
    }];
    journal.apply(full);
    assert_eq!(
        journal.state("d_daily"),
        QuestState::Offered { expires_unix: 99 }
    );
    journal.apply(view(3, false));
    assert_eq!(journal.state("d_daily"), QuestState::Locked);
}

#[test]
fn adr0067_notices_queue_once_and_ack_the_newest() {
    let mut journal = Chronicles::default();
    let mut full = view(2, true);
    full.notices = vec![notice(1, 1), notice(2, 2)];
    assert_eq!(journal.apply(full).notices, 2);
    assert_eq!(journal.ack_due, Some(2));
    // The server repeats unacknowledged notices: they are not shown twice.
    let mut patch = view(3, false);
    patch.notices = vec![notice(2, 2), notice(3, 4)];
    assert_eq!(journal.apply(patch).notices, 1);
    assert_eq!(journal.pending.len(), 3);
    assert_eq!(journal.ack_due, Some(3));
}

#[test]
fn adr0067_tracked_epoch_moves_only_when_the_tracked_quest_changes() {
    let mut journal = Chronicles::default();
    let mut full = view(2, true);
    full.tracked = Some("a_one".into());
    full.active = vec![row("a_one", ChronicleStatus::Active, &[0, 0])];
    let applied = journal.apply(full);
    assert!(applied.tracked);
    let epoch = journal.tracked_epoch;

    let mut other = view(3, false);
    other.tracked = Some("a_one".into());
    other.active = vec![row("b_two", ChronicleStatus::Active, &[1])];
    assert!(!journal.apply(other).tracked);
    assert_eq!(journal.tracked_epoch, epoch);

    let mut progress = view(4, false);
    progress.tracked = Some("a_one".into());
    progress.active = vec![row("a_one", ChronicleStatus::Active, &[1, 0])];
    assert!(journal.apply(progress).tracked);
}

#[test]
fn adr0067_shown_step_follows_the_authoritative_counts() {
    let quest = catalog()
        .quest("ch01_q02_gear_and_map")
        .expect("sample quest");
    let mut active = super::ActiveQuest {
        quest: quest.id.clone(),
        occurrence: 0,
        status: ChronicleStatus::Active,
        counts: vec![1, 0, 0],
    };
    assert_eq!(query::shown_step(quest, Some(&active)), 0);
    active.counts = vec![1, 1, 0];
    assert_eq!(query::shown_step(quest, Some(&active)), 1);
    let shown: Vec<u32> = query::counts(quest, Some(&active))
        .map(|(_, _, c)| c)
        .collect();
    assert_eq!(shown, vec![1, 1, 0]);
    assert_eq!(query::shown_step(quest, None), 0);
}
