//! Unit tests for active WebSocket transport pacing, replacement accounting, and heartbeats.

use super::*;
use std::time::Duration;

fn example_view(region_epoch: u64, view_seq: u64) -> Snapshot {
    Snapshot {
        region_epoch,
        view_seq,
        server_tick: 0,
        last_applied_move_seq: 0,
        last_resolved_client_seq: 0,
        self_attack_ready_tick: 0,
        self_experience: 0,
        self_stamina: 0,
        rows: Vec::new(),
    }
}

#[test]
fn views_are_selected_after_the_flushed_epoch_barrier_and_are_paced() {
    let now = Instant::now();
    let mut driver = Driver::new(1, now);
    let metrics = Counters::default();
    let old = example_view(1, 1);
    let latest = example_view(2, 3);
    assert!(driver.snapshot_eligible(Some(&old)));
    assert!(!driver.snapshot_eligible(Some(&latest)));

    let cutover = now + Duration::from_secs(1);
    driver.control_flushed(
        AfterSend::Begin(RegionBegin {
            region_epoch: 2,
            region_id: 2,
            self_entity_id: 1,
            self_entity_generation: 1,
            begin_tick: 20,
        }),
        cutover,
    );
    assert!(!driver.snapshot_eligible(Some(&old)));
    assert!(driver.snapshot_eligible(Some(&latest)));
    assert_eq!(driver.view_deadline, Some(now + WRITE_TIMEOUT));

    driver.snapshot_selected(latest.view_seq, cutover, &metrics);
    driver.snapshot_flushed(60, &metrics);
    assert_eq!(driver.snapshot_at, cutover + SNAPSHOT_INTERVAL);
    assert_eq!(driver.view_deadline, None);
    assert!(!driver.snapshot_eligible(Some(&latest)));
    assert_eq!(metrics.snapshots_sent.load(Relaxed), 1);
    assert_eq!(metrics.snapshots_replaced.load(Relaxed), 2);
}

#[test]
fn socket_flush_latency_does_not_extend_snapshot_pacing() {
    let now = Instant::now();
    let mut driver = Driver::new(1, now);
    let metrics = Counters::default();
    let latest = example_view(1, 2);
    driver.snapshot_selected(1, now, &metrics);
    assert_eq!(metrics.snapshots_sent.load(Relaxed), 0);

    driver.snapshot_flushed(50, &metrics);
    let flushed = now + Duration::from_millis(25);
    let schedule = driver.write_schedule(Some(&latest), flushed);
    assert_eq!(schedule.snapshot, Some(now + SNAPSHOT_INTERVAL));
    assert_eq!(metrics.snapshots_sent.load(Relaxed), 1);

    let next_start = now + SNAPSHOT_INTERVAL;
    driver.snapshot_selected(2, next_start, &metrics);
    driver.snapshot_flushed(70, &metrics);
    let next = example_view(1, 3);
    let delayed_flush = next_start + Duration::from_millis(120);
    assert_eq!(
        driver.write_schedule(Some(&next), delayed_flush).snapshot,
        Some(next_start + SNAPSHOT_INTERVAL)
    );
}

#[test]
fn failing_to_flush_a_selected_view_does_not_count_it_as_replaced() {
    let now = Instant::now();
    let mut driver = Driver::new(1, now);
    let metrics = Counters::default();
    driver.snapshot_selected(5, now, &metrics);
    driver.snapshot_flushed(60, &metrics);
    driver.snapshot_selected(6, now + SNAPSHOT_INTERVAL, &metrics);
    driver.count_pending_replacements(Some(&example_view(2, 40)), &metrics);
    driver.count_pending_replacements(None, &metrics);
    driver.count_pending_replacements(Some(&example_view(1, 6)), &metrics);
    assert_eq!(metrics.snapshots_replaced.load(Relaxed), 4);
    driver.count_pending_replacements(Some(&example_view(1, 26)), &metrics);
    assert_eq!(metrics.snapshots_replaced.load(Relaxed), 4 + 19);
    assert_eq!(metrics.snapshots_sent.load(Relaxed), 1);
}

#[test]
fn unmatched_pong_cannot_move_the_flushed_heartbeat_deadline() {
    let now = Instant::now();
    let mut driver = Driver::new(1, now);
    let metrics = Counters::default();
    driver.snapshot_selected(1, now, &metrics);
    driver.snapshot_flushed(60, &metrics);
    let lease_expires = now + Duration::from_secs(60);
    assert_eq!(
        driver.deadline(lease_expires),
        (now + IDLE_TIMEOUT, End::IdleTimeout)
    );

    let flushed = now + HEARTBEAT_INTERVAL + Duration::from_millis(250);
    driver.control_flushed(AfterSend::Ping(42), flushed);
    let expect_deadline = (flushed + HEARTBEAT_TIMEOUT, End::HeartbeatTimeout);
    assert_eq!(driver.deadline(lease_expires), expect_deadline);
    assert!(driver.pong(43, flushed, &metrics).is_err());
    assert_eq!(driver.deadline(lease_expires), expect_deadline);
    assert_eq!(
        driver.pong(42, expect_deadline.0, &metrics),
        Err(End::HeartbeatTimeout)
    );

    driver
        .pong(42, flushed + Duration::from_millis(2), &metrics)
        .unwrap();
    assert_eq!(metrics.rtt_samples.load(Relaxed), 1);
    assert_eq!(metrics.rtt_total_micros.load(Relaxed), 2_000);
    assert!(
        driver
            .pong(42, flushed + Duration::from_millis(3), &metrics)
            .is_err()
    );
}

#[test]
fn rate_limited_fifo_head_blocks_views_and_retains_its_original_deadline() {
    let now = Instant::now();
    let mut driver = Driver::new(1, now);
    let metrics = Counters::default();
    driver.snapshot_selected(1, now, &metrics);
    driver.snapshot_flushed(60, &metrics);
    let queued_at = now + SNAPSHOT_INTERVAL;
    assert!(driver.outbound.spend(16 * 1024, queued_at));
    let control_deadline = queued_at + WRITE_TIMEOUT;
    driver.control = Some(PendingControl {
        bytes: vec![0; 1024],
        deadline: control_deadline,
        effect: AfterSend::None,
        _reservation: None,
    });
    let first = example_view(1, 2);
    let first_attempt = queued_at + Duration::from_millis(1);
    let schedule = driver.write_schedule(Some(&first), first_attempt);
    assert_eq!(
        schedule.control,
        Some(queued_at + Duration::from_micros(31_250))
    );
    assert_eq!(schedule.snapshot, None);
    let view_deadline = first_attempt + WRITE_TIMEOUT;
    assert_eq!(driver.view_deadline, Some(view_deadline));

    let later = example_view(1, 6);
    let stalled = control_deadline - Duration::from_millis(1);
    let schedule = driver.write_schedule(Some(&later), stalled);
    assert_eq!(schedule.snapshot, None);
    assert_eq!(driver.view_deadline, Some(view_deadline));
    assert_eq!(
        driver.deadline(now + Duration::from_secs(60)),
        (control_deadline, End::ControlTimeout)
    );
}

#[test]
fn overwriting_unsent_watch_value_does_not_replace_writer_held_view() {
    let now = Instant::now();
    let mut driver = Driver::new(1, now);
    let metrics = Counters::default();
    let (publisher, mut snapshots) = watch::channel(None);
    publisher.send_replace(Some(Arc::new(example_view(1, 1))));
    let held = driver.take_latest_snapshot(&mut snapshots).unwrap();
    publisher.send_replace(Some(Arc::new(example_view(1, 2))));
    publisher.send_replace(Some(Arc::new(example_view(1, 3))));
    assert_eq!(held.view_seq, 1);
    assert_eq!(snapshots.borrow().as_ref().unwrap().view_seq, 3);

    driver.snapshot_selected(held.view_seq, now, &metrics);
    driver.snapshot_flushed(60, &metrics);
    let pace = now + SNAPSHOT_INTERVAL;
    assert_eq!(
        driver
            .write_schedule(snapshots.borrow().as_deref(), now)
            .snapshot,
        Some(pace)
    );
    let latest = driver.take_latest_snapshot(&mut snapshots).unwrap();
    assert_eq!(latest.view_seq, 3);
    driver.snapshot_selected(latest.view_seq, pace, &metrics);
    driver.snapshot_flushed(65, &metrics);
    assert_eq!(metrics.snapshots_sent.load(Relaxed), 2);
    assert_eq!(metrics.snapshots_replaced.load(Relaxed), 1);
}

#[test]
fn c029_climate_requires_a_flushed_epoch_and_a_newer_revision() {
    let now = Instant::now();
    let mut driver = Driver::new(1, now);
    assert!(driver.climate_eligible(1, 1));
    assert!(!driver.climate_eligible(2, 1));
    driver.selected_climate = 7;
    assert!(!driver.climate_eligible(1, 7));

    driver.control_flushed(
        AfterSend::Begin(RegionBegin {
            region_epoch: 2,
            region_id: 2,
            self_entity_id: 1,
            self_entity_generation: 1,
            begin_tick: 20,
        }),
        now,
    );
    assert!(!driver.climate_eligible(1, 8));
    assert!(driver.climate_eligible(2, 8));
}
