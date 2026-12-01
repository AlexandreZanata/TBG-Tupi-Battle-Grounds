//! Gateway routing, handoff buffer ordering, per-client caps, and IP window pruning (`BE017`).

use tbg_world_backend::error::BackendError;
use tbg_world_backend::gateway::GatewayRouter;
use tbg_world_backend::protocol::DOMAIN_PROTOCOL_VERSION;
use tbg_world_backend::rolling_deploy::WorkerSlot;

fn route(gw: &mut GatewayRouter, account: u64, payload: u8, now_ms: u64) -> bool {
    gw.route_client_frame(
        "10.0.0.1",
        DOMAIN_PROTOCOL_VERSION,
        "outer_forest",
        account,
        1,
        vec![payload],
        now_ms,
    )
    .expect("frame accepted")
    .is_some()
}

#[test]
fn gateway_handoff_release_keeps_order_and_relabels_to_new_owner() {
    let mut gw = GatewayRouter::new();
    gw.update_route("outer_forest", WorkerSlot::A, 1, false)
        .unwrap();
    gw.update_route("outer_forest", WorkerSlot::A, 1, true)
        .unwrap();
    assert!(!route(&mut gw, 7, 1, 100));
    assert!(!route(&mut gw, 8, 2, 110));

    // Flushing while buffering is on would deliver to the old owner: refused.
    assert!(matches!(
        gw.flush_handoff_buffer("outer_forest"),
        Err(BackendError::InvalidState(_))
    ));

    // Ending buffering hands back the held frames, oldest first, for the new owner (B, gen 2).
    let released = gw
        .update_route("outer_forest", WorkerSlot::B, 2, false)
        .unwrap();
    let order: Vec<_> = released
        .iter()
        .map(|(slot, f)| (*slot, f.owner_generation, f.payload[0]))
        .collect();
    assert_eq!(order, vec![(WorkerSlot::B, 2, 1), (WorkerSlot::B, 2, 2)]);
    assert_eq!(gw.buffered_len("outer_forest"), 0);

    // A newer frame goes straight through and can no longer overtake anything held.
    let (slot, frame) = gw
        .route_client_frame(
            "10.0.0.1",
            DOMAIN_PROTOCOL_VERSION,
            "outer_forest",
            7,
            1,
            vec![3],
            120,
        )
        .unwrap()
        .expect("routed directly");
    assert_eq!((slot, frame.owner_generation), (WorkerSlot::B, 2));
    assert!(gw.flush_handoff_buffer("outer_forest").unwrap().is_empty());
}

#[test]
fn gateway_rejects_same_generation_for_a_different_slot() {
    let mut gw = GatewayRouter::new();
    gw.update_route("capital", WorkerSlot::A, 3, false).unwrap();
    assert!(matches!(
        gw.update_route("capital", WorkerSlot::B, 3, false),
        Err(BackendError::StaleOwnerGeneration {
            expected: 4,
            provided: 3
        })
    ));
    assert!(gw.update_route("capital", WorkerSlot::A, 2, false).is_err());
    // Same slot and generation may toggle buffering; a newer generation may move slots.
    gw.update_route("capital", WorkerSlot::A, 3, true).unwrap();
    gw.update_route("capital", WorkerSlot::B, 4, false).unwrap();
    assert_eq!(gw.route("capital").unwrap().slot, WorkerSlot::B);
}

#[test]
fn gateway_stalled_handoff_drops_frames_and_rejects_until_route_updates() {
    let mut gw = GatewayRouter::new();
    gw.update_route("outer_forest", WorkerSlot::A, 1, true)
        .unwrap();
    assert!(!route(&mut gw, 7, 1, 1_000));
    let budget = gw.max_handoff_buffer_ms;
    let err = gw
        .route_client_frame(
            "10.0.0.1",
            DOMAIN_PROTOCOL_VERSION,
            "outer_forest",
            7,
            1,
            vec![2],
            1_000 + budget,
        )
        .expect_err("stalled handoff rejects new frames");
    assert!(matches!(err, BackendError::RateLimited(_)));
    assert_eq!(gw.buffered_len("outer_forest"), 0);
    // The late controller ends buffering: nothing stale is delivered.
    assert!(
        gw.update_route("outer_forest", WorkerSlot::B, 2, false)
            .unwrap()
            .is_empty()
    );
    assert!(route(&mut gw, 7, 3, 1_000 + budget + 10));
}

#[test]
fn gateway_handoff_buffer_caps_each_client_share() {
    let mut gw = GatewayRouter::new();
    gw.update_route("outer_forest", WorkerSlot::A, 1, true)
        .unwrap();
    let share = gw.max_buffered_per_client;
    for i in 0..share {
        assert!(!route(&mut gw, 7, i as u8, 100));
    }
    let err = gw
        .route_client_frame(
            "10.0.0.1",
            DOMAIN_PROTOCOL_VERSION,
            "outer_forest",
            7,
            1,
            vec![0],
            100,
        )
        .expect_err("client share exhausted");
    assert!(matches!(err, BackendError::RateLimited(_)));
    assert!(!route(&mut gw, 8, 0, 100));
    assert_eq!(gw.buffered_len("outer_forest"), share + 1);
}

#[test]
fn gateway_prunes_expired_ip_windows_and_caps_tracked_addresses() {
    let mut gw = GatewayRouter::new();
    gw.update_route("capital", WorkerSlot::A, 1, false).unwrap();
    let send = |gw: &mut GatewayRouter, ip: &str, now_ms: u64| {
        gw.route_client_frame(ip, DOMAIN_PROTOCOL_VERSION, "capital", 1, 1, vec![], now_ms)
    };
    for i in 0..50 {
        send(&mut gw, &format!("10.0.1.{i}"), 1_000).unwrap();
    }
    assert_eq!(gw.tracked_ip_count(), 50);
    let next_window = 1_000 + gw.ip_window_ms;
    send(&mut gw, "10.0.2.1", next_window).unwrap();
    assert_eq!(gw.tracked_ip_count(), 1);

    gw.max_tracked_ips = 2;
    send(&mut gw, "10.0.2.2", 2_100).unwrap();
    assert!(matches!(
        send(&mut gw, "10.0.2.3", 2_100),
        Err(BackendError::RateLimited(_))
    ));
    // Known addresses keep working while the table is full.
    send(&mut gw, "10.0.2.2", 2_101).unwrap();
}
