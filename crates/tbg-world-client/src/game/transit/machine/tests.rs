//! Phase walks of the Ancestral Materialization machine (ADR-0061): crossings, refusals,
//! admissions and reconnects. C022-I03: the machine only follows what the authority already
//! decided; a refused crossing reverses and nothing here commits a region change.

use super::*;
use tbg_world_core::RegionId;

fn region(id: u64) -> RegionId {
    RegionId::new(id).unwrap()
}

fn seen(status: ClientStatus) -> Observed {
    Observed {
        status,
        notice: None,
        arrival: None,
        local_in_scene: true,
        local_ready: false,
    }
}

fn run(machine: &mut Machine, seen: &Observed, seconds: f32) {
    let mut left = seconds;
    while left > 0.0 {
        machine.step(seen, 1.0 / 60.0);
        left -= 1.0 / 60.0;
    }
}

#[test]
fn a_committed_crossing_dissolves_waits_for_the_destination_and_materializes() {
    let mut m = Machine::default();
    let mut o = seen(ClientStatus::Active);
    run(&mut m, &o, 0.2);
    assert_eq!(m.phase(), Phase::Idle);
    o.notice = Some((TransferPhase::Pending, 2, 1));
    m.step(&o, 1.0 / 60.0);
    assert_eq!(m.phase(), Phase::Preparing);
    assert!(m.holds_scene());
    run(&mut m, &o, PREPARE_S + 0.1);
    assert_eq!(m.phase(), Phase::Dissolving);
    assert!(m.amount() > 0.0 && m.amount() < 1.0);
    run(&mut m, &o, DISSOLVE_S);
    assert_eq!(m.phase(), Phase::AwaitingDestination);
    assert_eq!(m.amount(), 1.0);
    assert!(
        !m.holds_scene(),
        "the scene may change once the traveller is gone"
    );
    // The region begins; the avatar is not there yet.
    o.notice = None;
    o.arrival = Some(Arrival {
        seq: 1,
        from: Some(region(1)),
        to: region(2),
        after_pending: true,
    });
    o.local_in_scene = false;
    run(&mut m, &o, 0.5);
    assert_eq!(m.phase(), Phase::AwaitingDestination);
    o.local_ready = true;
    m.step(&o, 1.0 / 60.0);
    assert_eq!(m.phase(), Phase::Materializing);
    run(&mut m, &o, MATERIALIZE_S + 0.05);
    assert!(matches!(m.phase(), Phase::Complete | Phase::Idle));
    run(&mut m, &o, 0.1);
    assert_eq!(m.phase(), Phase::Idle);
    assert_eq!(m.amount(), 0.0);
}

#[test]
fn a_refused_or_aborted_crossing_runs_the_dissolve_backwards() {
    for refusal in [TransferPhase::Rejected, TransferPhase::Aborted] {
        let mut m = Machine::default();
        let mut o = seen(ClientStatus::Active);
        o.notice = Some((TransferPhase::Pending, 2, 1));
        run(&mut m, &o, PREPARE_S + 0.6);
        let before = m.amount();
        assert!(before > 0.0);
        o.notice = Some((refusal, 2, 2));
        m.step(&o, 1.0 / 60.0);
        assert_eq!(m.phase(), Phase::Aborted);
        assert!(!m.holds_scene());
        run(&mut m, &o, ABORT_S / 2.0);
        assert!(m.amount() < before);
        run(&mut m, &o, ABORT_S);
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.amount(), 0.0);
    }
}

#[test]
fn a_destination_that_never_comes_reverses_instead_of_hiding_the_traveller_forever() {
    let mut m = Machine::default();
    let mut o = seen(ClientStatus::Active);
    o.notice = Some((TransferPhase::Pending, 2, 1));
    run(&mut m, &o, PREPARE_S + DISSOLVE_S + 0.1);
    assert_eq!(m.phase(), Phase::AwaitingDestination);
    run(&mut m, &o, AWAIT_MAX_S + 0.1);
    assert_eq!(m.phase(), Phase::Aborted);
    run(&mut m, &o, ABORT_S + 0.1);
    assert_eq!(m.phase(), Phase::Idle);
}

#[test]
fn a_pending_notice_and_a_new_region_in_one_frame_still_leave_through_the_veil() {
    let mut m = Machine::default();
    let mut o = seen(ClientStatus::Active);
    // The notice was already cleared by the region's begin, only the arrival remains.
    o.arrival = Some(Arrival {
        seq: 3,
        from: Some(region(1)),
        to: region(2),
        after_pending: true,
    });
    m.step(&o, 1.0 / 60.0);
    assert_eq!(m.phase(), Phase::Preparing);
    assert!(m.holds_scene() && m.committed());
}

#[test]
fn an_admission_materializes_once_and_a_respawn_or_resync_never_does() {
    let mut m = Machine::default();
    let mut o = seen(ClientStatus::AwaitingBaseline);
    o.local_in_scene = false;
    o.arrival = Some(Arrival {
        seq: 1,
        from: None,
        to: region(1),
        after_pending: false,
    });
    m.step(&o, 1.0 / 60.0);
    assert_eq!(
        (m.phase(), m.kind(), m.amount()),
        (Phase::AwaitingDestination, Kind::Admission, 1.0)
    );
    o.status = ClientStatus::Active;
    o.local_ready = true;
    m.step(&o, 1.0 / 60.0);
    assert_eq!(m.phase(), Phase::Materializing);
    run(&mut m, &o, MATERIALIZE_S + 0.2);
    assert_eq!(m.phase(), Phase::Idle);
    // The same arrival record never replays; a resync keeps the same region and no pending.
    run(&mut m, &o, 0.5);
    assert_eq!(m.phase(), Phase::Idle);
    assert_eq!(m.runs(), 1);
}

#[test]
fn a_new_connection_counts_arrivals_from_the_start_again() {
    let mut m = Machine::default();
    let mut o = seen(ClientStatus::Active);
    o.arrival = Some(Arrival {
        seq: 1,
        from: None,
        to: region(1),
        after_pending: false,
    });
    m.step(&o, 1.0 / 60.0);
    assert_eq!(m.kind(), Kind::Admission);
    m.step(&seen(ClientStatus::Connecting), 1.0 / 60.0);
    assert_eq!(m.phase(), Phase::Idle);
    let runs = m.runs();
    o.arrival = Some(Arrival {
        seq: 1,
        from: None,
        to: region(1),
        after_pending: false,
    });
    m.step(&o, 1.0 / 60.0);
    assert_eq!(m.phase(), Phase::AwaitingDestination);
    assert!(m.runs() > runs);
}

#[test]
fn an_idle_machine_rests_until_a_notice_an_arrival_or_a_reconnect_reaches_it() {
    let mut m = Machine::default();
    assert!(m.rests(ClientStatus::Connecting, None, None));
    assert!(m.rests(ClientStatus::Active, None, None));
    assert!(!m.rests(ClientStatus::Active, Some(1), None));
    assert!(!m.rests(ClientStatus::Active, None, Some(1)));
    let mut o = seen(ClientStatus::Active);
    o.notice = Some((TransferPhase::Rejected, 2, 1));
    m.step(&o, 1.0 / 60.0);
    assert_eq!(m.phase(), Phase::Idle);
    assert!(
        m.rests(ClientStatus::Active, Some(1), None),
        "the same notice stays on the wire without waking the machine"
    );
    assert!(
        !m.rests(ClientStatus::Connecting, None, None),
        "a reconnect still owes the machine its reset"
    );
    m.step(&seen(ClientStatus::Connecting), 1.0 / 60.0);
    assert!(m.rests(ClientStatus::Connecting, None, None));
    o.notice = Some((TransferPhase::Pending, 2, 2));
    m.step(&o, 1.0 / 60.0);
    assert!(
        !m.rests(ClientStatus::Active, Some(2), None),
        "a playing effect never rests"
    );
}
