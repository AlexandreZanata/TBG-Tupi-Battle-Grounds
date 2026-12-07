//! Dialogue line and action selection (`ADR-0067` §7, C-D01): offer, active, delivery, ready and
//! done states of the first chapter, as Aruan sees them.

use tbg_world_protocol::{
    ChronicleActiveRow, ChronicleCampaign, ChronicleOfferRow, ChroniclePeriods, ChronicleResult,
    ChronicleStatus, ChroniclesView,
};

use super::model::{self, Line, Primary};
use crate::game::chronicles::{catalog::catalog, state::Chronicles};

const ARUAN: &str = "resident-aruan";

fn journal(
    active: &[(&str, ChronicleStatus, &[u16])],
    done: &[&str],
    offers: &[&str],
) -> Chronicles {
    let mut journal = Chronicles::default();
    journal.apply(ChroniclesView {
        revision: 2,
        result: ChronicleResult::Ready,
        full: true,
        campaign: ChronicleCampaign::Started,
        tracked: None,
        active: active
            .iter()
            .map(|(quest, status, counts)| ChronicleActiveRow {
                quest: (*quest).into(),
                occurrence: 0,
                revision: 1,
                status: *status,
                counts: counts.to_vec(),
            })
            .collect(),
        closed: Vec::new(),
        done: done.iter().map(|d| (*d).into()).collect(),
        offers: offers
            .iter()
            .map(|quest| ChronicleOfferRow {
                quest: (*quest).into(),
                expires_unix: 0,
            })
            .collect(),
        trust: Vec::new(),
        titles: Vec::new(),
        markers: Vec::new(),
        notices: Vec::new(),
        periods: ChroniclePeriods::default(),
        wallet_balance: None,
    });
    journal
}

#[test]
fn adr0067_offer_speaks_offer_line_and_accepts() {
    let j = journal(&[], &["ch01_q01_welcome"], &["ch01_q02_gear_and_map"]);
    let list = model::entries(catalog(), &j, ARUAN);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].line, Line::Offer);
    assert_eq!(list[0].actions.primary(), Some(Primary::Accept));
    assert_eq!(list[0].text(), &list[0].quest.dialogue.offer);
}

#[test]
fn adr0067_ready_quest_comes_first_and_claims() {
    let j = journal(
        &[
            ("ch01_q03_mount_up", ChronicleStatus::Ready, &[1, 1]),
            ("ch01_q02_gear_and_map", ChronicleStatus::Active, &[1, 0, 0]),
        ],
        &["ch01_q01_welcome"],
        &[],
    );
    let list = model::entries(catalog(), &j, ARUAN);
    assert_eq!(list[0].quest.id, "ch01_q03_mount_up");
    assert_eq!(list[0].line, Line::Ready);
    assert_eq!(list[0].actions.primary(), Some(Primary::Claim));
    assert_eq!(list[1].line, Line::Active);
    assert_eq!(list[1].actions.primary(), None);
}

#[test]
fn adr0067_open_delivery_offers_deliver_only_on_its_step() {
    // Kills and pelts done, the delivery to Aruan is still open.
    let j = journal(
        &[("ch01_q04_capybara_pen", ChronicleStatus::Active, &[3, 3, 0])],
        &[],
        &[],
    );
    let list = model::entries(catalog(), &j, ARUAN);
    assert_eq!(list[0].actions.primary(), Some(Primary::Deliver));
    // Still hunting: nothing to hand over yet when the delivery waits on a later step.
    let early = journal(
        &[("ch01_q04_capybara_pen", ChronicleStatus::Active, &[1, 0, 0])],
        &[],
        &[],
    );
    let deliver = model::entries(catalog(), &early, ARUAN)[0].actions.deliver;
    let quest = catalog().quest("ch01_q04_capybara_pen").expect("quest");
    let separate_step = quest.steps.len() > 1;
    assert_eq!(deliver, !separate_step);
}

#[test]
fn adr0067_done_lines_only_when_nothing_else() {
    let all = [
        "ch01_q01_welcome",
        "ch01_q02_gear_and_map",
        "ch01_q03_mount_up",
        "ch01_q04_capybara_pen",
    ];
    let j = journal(&[], &all, &[]);
    let list = model::entries(catalog(), &j, ARUAN);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].line, Line::Done);
    assert!(model::talks(catalog(), &j, ARUAN));
    assert!(!model::talks(catalog(), &j, "resident-nobody"));
}
