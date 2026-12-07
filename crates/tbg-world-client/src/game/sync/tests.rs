//! Unit tests for client synchronization, local prediction, and recovery deadlines.

use super::*;
use std::{fs, path::Path};
use tbg_world_core::content::ContentFile;
use tbg_world_protocol::{
    ClientMsg, Intent, IntentKind, IntentResult, RegionBegin, RewardPhase, Snapshot, TransferPhase,
    Welcome,
};

pub(in crate::game) fn fixture_catalog() -> Catalog {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let manifest = fs::read(root.join("catalog.json")).unwrap();
    let paths = Catalog::all_definition_paths(&manifest).unwrap();
    let bytes = paths
        .iter()
        .map(|path| fs::read(root.join(path)).unwrap())
        .collect::<Vec<_>>();
    let files = paths
        .iter()
        .zip(&bytes)
        .map(|(path, bytes)| ContentFile { path, bytes })
        .collect::<Vec<_>>();
    Catalog::load(&manifest, &files).unwrap()
}

pub(in crate::game) fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

fn begin(epoch: u64) -> ServerMsg {
    ServerMsg::RegionBegin(RegionBegin {
        region_epoch: epoch,
        region_id: 1,
        self_entity_id: 1,
        self_entity_generation: 1,
        begin_tick: 0,
    })
}

pub(in crate::game) fn row(id: u64, generation: u64, x_cm: i32) -> EntityRow {
    EntityRow {
        entity_id: id,
        entity_generation: generation,
        content_ref: 2,
        x_cm,
        z_cm: 0,
        facing: 0,
        hp: 100,
        max_hp: 100,
        life: EntityLife::Live,
        action: 0,
        weapon_id: 0,
        action_seq: 0,
        rider: None,
        pvp_flags: 0,
        appearance: 0,
        level: 0,
        standing: 0,
    }
}

pub(in crate::game) fn snapshot(
    epoch: u64,
    view_seq: u64,
    tick: u64,
    rows: &[EntityRow],
) -> Snapshot {
    Snapshot {
        region_epoch: epoch,
        view_seq,
        server_tick: tick,
        last_applied_move_seq: 0,
        last_resolved_client_seq: 0,
        self_attack_ready_tick: 0,
        self_experience: 0,
        self_stamina: 0,
        rows: rows.to_vec(),
    }
}

fn awaiting_baseline(catalog: &Catalog) -> ClientSync {
    let mut sync = ClientSync::new();
    sync.receive(
        catalog,
        ServerMsg::Welcome(Welcome {
            session_generation: 1,
            world_id: 1,
            character_id: 1,
            wallet_balance: 0,
            wallet_revision: 1,
            nameplate_colors: tbg_world_core::Reputation::DEFAULT_NAMEPLATE_RGB,
        }),
        Duration::ZERO,
    )
    .unwrap();
    sync.receive(catalog, begin(1), Duration::ZERO).unwrap();
    sync
}

pub(in crate::game) fn start(catalog: &Catalog, rows: &[EntityRow]) -> ClientSync {
    let mut sync = awaiting_baseline(catalog);
    sync.receive(
        catalog,
        ServerMsg::Snapshot(snapshot(1, 1, 0, rows)),
        Duration::ZERO,
    )
    .unwrap();
    sync
}

/// One local fixed prediction step that samples a steering direction.
fn steer(
    sync: &mut ClientSync,
    catalog: &Catalog,
    direction: (i8, i8),
    now: Duration,
) -> ClientMsg {
    sync.begin_step(catalog);
    let message = sync
        .prepare_movement(direction.0, direction.1, now)
        .unwrap();
    sync.record_sent(catalog, &message, now).unwrap();
    message
}

fn send_movement(sync: &mut ClientSync, catalog: &Catalog, now: Duration) -> ClientMsg {
    steer(sync, catalog, (1, 0), now)
}

fn x(sync: &ClientSync, id: u64, time: Duration) -> f32 {
    let entity = sync
        .frame(time)
        .entities
        .into_iter()
        .find(|entity| entity.id == id)
        .unwrap();
    if entity.local {
        entity.x_cm
    } else {
        entity.draw_x_cm
    }
}

#[test]
fn eco04_arming_a_belt_position_advances_the_sequence() {
    let catalog = fixture_catalog();
    let mut sync = start(&catalog, &[row(1, 1, 0)]);
    let arm = sync.prepare_arm_weapon(1, ms(10)).unwrap();
    assert!(matches!(
        arm,
        ClientMsg::Intent(Intent {
            client_seq: 1,
            kind: IntentKind::ArmWeapon { slot: 1 },
            ..
        })
    ));
    // Recording it must succeed, or the connection drops on the next weapon key.
    sync.record_sent(&catalog, &arm, ms(10)).unwrap();
    let next = sync.prepare_arm_weapon(0, ms(20)).unwrap();
    assert!(matches!(
        next,
        ClientMsg::Intent(Intent { client_seq: 2, .. })
    ));
}

#[test]
fn eco05_a_gear_request_is_recorded_and_advances_the_sequence() {
    let catalog = fixture_catalog();
    let mut sync = start(&catalog, &[row(1, 1, 0)]);
    let action = tbg_world_protocol::GearAction::Unequip { mount: 7, slot: 2 };
    let gear = sync.prepare_mount_gear(3, action, ms(10)).unwrap();
    assert!(matches!(
        gear,
        ClientMsg::Intent(Intent {
            client_seq: 1,
            kind: IntentKind::MountGear { revision: 3, .. },
            ..
        })
    ));
    // Recording it must succeed, or the connection drops on the stable's first click.
    sync.record_sent(&catalog, &gear, ms(10)).unwrap();
    let next = sync
        .prepare_mount_gear(0, tbg_world_protocol::GearAction::Inspect, ms(20))
        .unwrap();
    assert!(matches!(
        next,
        ClientMsg::Intent(Intent { client_seq: 2, .. })
    ));
}

#[test]
fn adr0027_on_foot_predicts_with_the_rider_and_rides_in_sequence() {
    let catalog = fixture_catalog();
    let rider = catalog.mount().rider();
    let mut local = row(1, 1, 0);
    local.content_ref = 9;
    let mut sync = start(&catalog, &[local]);
    let (_, profile) = sync.movement_context(&catalog).unwrap();
    assert_eq!(profile.step_cm(), rider.step_cm());
    assert_eq!(profile.half_extent_cm(), rider.footprint_half_extent_cm());
    let mount = sync.prepare_ride(true, ms(10)).unwrap();
    assert!(matches!(
        mount,
        ClientMsg::Intent(Intent {
            client_seq: 1,
            kind: IntentKind::Mount,
            ..
        })
    ));
    sync.record_sent(&catalog, &mount, ms(10)).unwrap();
    let next = sync.prepare_ride(false, ms(20)).unwrap();
    assert!(matches!(
        next,
        ClientMsg::Intent(Intent {
            client_seq: 2,
            kind: IntentKind::Dismount,
            ..
        })
    ));
}

#[test]
fn c012_i01_attack_has_no_predicted_damage_and_departed_target_is_removed() {
    let catalog = fixture_catalog();
    let local = row(1, 1, 0);
    let creature = EntityRow {
        content_ref: 1,
        hp: 30,
        max_hp: 30,
        ..row(2, 1, 50)
    };
    let mut sync = start(&catalog, &[local, creature]);
    sync.select_target(&catalog, ms(50));
    let attack = sync.prepare_attack(&catalog, ms(50)).unwrap();
    assert!(matches!(
        attack,
        ClientMsg::Intent(Intent {
            kind: IntentKind::AttackTarget {
                entity_id: 2,
                entity_generation: 1
            },
            ..
        })
    ));
    sync.record_sent(&catalog, &attack, ms(50)).unwrap();
    assert_eq!(sync.frame(ms(50)).entities[1].hp, 30);
    let mut hit = snapshot(1, 2, 2, &[local, EntityRow { hp: 20, ..creature }]);
    hit.last_resolved_client_seq = 1;
    hit.self_attack_ready_tick = 22;
    sync.receive(&catalog, ServerMsg::Snapshot(hit), ms(100))
        .unwrap();
    let confirmed = sync.frame(ms(100));
    assert_eq!(confirmed.entities[1].hp, 20);
    assert_eq!(confirmed.attack_ready_tick, 22);
    let mut next = snapshot(1, 3, 4, &[local]);
    next.last_resolved_client_seq = 1;
    sync.receive(&catalog, ServerMsg::Snapshot(next), ms(200))
        .unwrap();
    assert!(sync.frame(ms(200)).target.is_none());
    assert!(sync.prepare_attack(&catalog, ms(200)).is_none());
}

#[test]
fn c016_i02_pending_notice_keeps_wallet_until_durable_confirmation() {
    use tbg_world_protocol::RewardCommit;

    let catalog = fixture_catalog();
    let mut sync = start(&catalog, &[row(1, 1, 0)]);
    let notice = RewardNotice {
        region_run: [1; 16],
        spawn_ordinal: 1,
        phase: RewardPhase::Pending,
    };
    sync.receive(&catalog, ServerMsg::RewardNotice(notice), ms(20))
        .unwrap();
    assert_eq!(sync.frame(ms(20)).wallet_balance, Some(0));
    sync.receive(
        &catalog,
        ServerMsg::RewardNotice(RewardNotice {
            phase: RewardPhase::Unavailable,
            ..notice
        }),
        ms(30),
    )
    .unwrap();
    assert_eq!(sync.frame(ms(30)).wallet_balance, Some(0));
    let committed = RewardNotice {
        phase: RewardPhase::Committed(RewardCommit {
            delta: 1,
            balance_before: 0,
            balance_after: 1,
            revision_before: 1,
            revision_after: 2,
        }),
        ..notice
    };
    for now in [40, 50] {
        sync.receive(&catalog, ServerMsg::RewardNotice(committed), ms(now))
            .unwrap();
        assert_eq!(sync.frame(ms(now)).wallet_balance, Some(1));
    }
}

#[test]
fn c017_i07_transfer_notice_keeps_authoritative_source_and_fences_local_prediction() {
    let catalog = fixture_catalog();
    let mut sync = start(&catalog, &[row(1, 1, 0), row(2, 1, 50)]);
    let _ = send_movement(&mut sync, &catalog, ms(50));
    assert!(x(&sync, 1, ms(50)) > 0.0);
    let pending = TransferNotice {
        source_epoch: 1,
        destination_region_id: 2,
        phase: TransferPhase::Pending,
    };
    sync.receive(&catalog, ServerMsg::TransferNotice(pending), ms(60))
        .unwrap();
    assert_eq!(sync.frame(ms(60)).entities.len(), 2);
    assert_eq!(x(&sync, 1, ms(60)), 0.0);
    assert!(sync.prepare_movement(1, 0, ms(100)).is_none());
    let aborted = TransferNotice {
        phase: TransferPhase::Aborted,
        ..pending
    };
    sync.receive(&catalog, ServerMsg::TransferNotice(aborted), ms(110))
        .unwrap();
    sync.begin_step(&catalog);
    assert!(sync.prepare_movement(1, 0, ms(120)).is_some());
    sync.receive(&catalog, begin(2), ms(130)).unwrap();
    sync.receive(&catalog, ServerMsg::TransferNotice(pending), ms(140))
        .unwrap();
    assert!(sync.frame(ms(140)).passage.is_none());
    assert!(sync.frame(ms(140)).entities.is_empty());
}

#[test]
fn c009_i01_i02_new_complete_views_remove_departed_generations() {
    let catalog = fixture_catalog();
    let local = row(1, 1, 0);
    let remote = row(2, 1, 50);
    let mut sync = start(&catalog, &[local, remote]);
    let wrongly_established = ServerMsg::Snapshot(snapshot(2, 2, 1, &[local]));
    sync.receive(&catalog, wrongly_established, ms(25)).unwrap();
    assert_eq!(sync.frame(ms(25)).entities.len(), 2);

    sync.receive(
        &catalog,
        ServerMsg::Snapshot(snapshot(1, 4, 2, &[local])),
        ms(100),
    )
    .unwrap();
    assert_eq!(sync.frame(ms(100)).entities.len(), 1);
    let stale = ServerMsg::Snapshot(snapshot(1, 3, 2, &[local, remote]));
    sync.receive(&catalog, stale, ms(110)).unwrap();
    assert_eq!(sync.frame(ms(110)).entities.len(), 1);

    let new_lifetime = row(2, 2, 100);
    sync.receive(
        &catalog,
        ServerMsg::Snapshot(snapshot(1, 5, 4, &[local, new_lifetime])),
        ms(200),
    )
    .unwrap();
    let visible = &sync.frame(ms(200)).entities[1];
    assert_eq!(visible.generation, 2);
    assert_eq!(visible.x_cm, 100.0);

    let incomplete = ServerMsg::Snapshot(snapshot(1, 6, 5, &[new_lifetime]));
    sync.receive(&catalog, incomplete, ms(250)).unwrap();
    assert!(matches!(sync.status(), ClientStatus::ResyncPending));
    assert_eq!(sync.frame(ms(250)).entities.len(), 2);
}

#[test]
fn c009_i04_i05_receipts_and_snapshot_watermarks_cover_different_work() {
    let catalog = fixture_catalog();
    let stride = catalog.mount().step_cm() as f32;
    let mut sync = start(&catalog, &[row(1, 1, 0)]);
    send_movement(&mut sync, &catalog, ms(50));
    assert!(sync.prepare_movement(0, 1, ms(59)).is_none());
    let accepted = ServerMsg::IntentResult(IntentResult {
        client_seq: 1,
        result_code: ResultCode::Accepted,
    });
    sync.receive(&catalog, accepted, ms(70)).unwrap();
    assert_eq!(x(&sync, 1, ms(70)), stride);
    assert_eq!(sync.pending_moves.len(), 1);

    send_movement(&mut sync, &catalog, ms(100));
    let rejected = ServerMsg::IntentResult(IntentResult {
        client_seq: 2,
        result_code: ResultCode::Busy,
    });
    sync.receive(&catalog, rejected, ms(125)).unwrap();
    assert_eq!(x(&sync, 1, ms(125)), stride);
    send_movement(&mut sync, &catalog, ms(150));

    let mut new = snapshot(1, 2, 3, &[row(1, 1, 120)]);
    new.last_applied_move_seq = 1;
    new.last_resolved_client_seq = 2;
    sync.receive(&catalog, ServerMsg::Snapshot(new), ms(175))
        .unwrap();
    // The view retired the first sample two ticks after its step, so the third is due at
    // tick 5: the authority holds east through tick 4 and applies it on tick 5 (C011-I02).
    assert_eq!(x(&sync, 1, ms(175)), 120.0 + 2.0 * stride);
    assert_eq!(sync.pending_moves.len(), 1);

    sync.receive(&catalog, begin(2), ms(210)).unwrap();
    assert!(sync.frame(ms(210)).entities.is_empty());
    let mut new = snapshot(2, 1, 4, &[row(1, 1, 300)]);
    new.last_resolved_client_seq = 3;
    sync.receive(&catalog, ServerMsg::Snapshot(new), ms(230))
        .unwrap();
    assert_eq!(x(&sync, 1, ms(230)), 300.0);
    let Some(ClientMsg::Intent(continued)) = sync.prepare_movement(1, 0, ms(235)) else {
        panic!("newly established view should admit input");
    };
    assert_eq!(continued.client_seq, 4);
    assert_eq!(continued.region_epoch, 2);
}

#[test]
fn c009_i03_i07_delayed_remote_view_holds_and_heartbeat_cannot_extend_recovery() {
    let catalog = fixture_catalog();
    let local = row(1, 1, 0);
    let mut sync = start(&catalog, &[local, row(2, 1, 0)]);
    sync.receive(
        &catalog,
        ServerMsg::Snapshot(snapshot(1, 2, 2, &[local, row(2, 1, 100)])),
        ms(100),
    )
    .unwrap();
    sync.receive(
        &catalog,
        ServerMsg::Snapshot(snapshot(1, 3, 4, &[local, row(2, 1, 200)])),
        ms(200),
    )
    .unwrap();
    assert_eq!(x(&sync, 2, ms(225)), 25.0);
    assert_eq!(x(&sync, 2, ms(250)), 50.0);
    assert_eq!(x(&sync, 2, ms(499)), 200.0);

    sync.advance(ms(700));
    assert!(sync.prepare_movement(1, 0, ms(700)).is_none());
    let resync = sync.prepare_resync(ms(700)).unwrap();
    sync.record_sent(&catalog, &resync, ms(700)).unwrap();
    assert!(sync.prepare_resync(ms(2_000)).is_none());
    sync.receive(&catalog, begin(2), ms(2_100)).unwrap();
    sync.receive(&catalog, ServerMsg::Ping { nonce: 99 }, ms(2_600))
        .unwrap();
    assert!(matches!(sync.status(), ClientStatus::AwaitingBaseline));
    sync.advance(ms(2_700));
    assert!(matches!(sync.status(), ClientStatus::Closed(_)));
}

#[test]
fn c009_i07_queued_fresh_view_is_applied_after_a_delayed_render_pump() {
    let catalog = fixture_catalog();
    let local = row(1, 1, 0);
    let mut sync = start(&catalog, &[local]);
    sync.receive(
        &catalog,
        ServerMsg::Snapshot(snapshot(1, 5, 14, &[local])),
        ms(750),
    )
    .unwrap();
    sync.advance(ms(750));
    assert!(matches!(sync.status(), ClientStatus::Active));
    assert_eq!(sync.frame(ms(750)).server_tick, Some(14));
    assert!(sync.prepare_resync(ms(750)).is_none());

    sync.advance(ms(1_250));
    assert!(matches!(sync.status(), ClientStatus::ResyncPending));
}

#[test]
fn c009_i07_initial_and_resync_baselines_obey_the_same_readiness_deadline() {
    let catalog = fixture_catalog();
    let local = row(1, 1, 0);
    let mut sync = awaiting_baseline(&catalog);
    sync.advance(ms(750));
    assert!(matches!(sync.status(), ClientStatus::AwaitingBaseline));
    sync.receive(
        &catalog,
        ServerMsg::Snapshot(snapshot(1, 1, 10, &[local])),
        ms(750),
    )
    .unwrap();
    assert!(matches!(sync.status(), ClientStatus::Active));

    sync.advance(ms(1_250));
    let resync = sync.prepare_resync(ms(1_250)).unwrap();
    sync.record_sent(&catalog, &resync, ms(1_250)).unwrap();
    sync.receive(&catalog, begin(2), ms(2_000)).unwrap();
    let mut baseline = snapshot(2, 1, 40, &[local]);
    baseline.last_resolved_client_seq = 1;
    sync.receive(&catalog, ServerMsg::Snapshot(baseline), ms(2_000))
        .unwrap();
    sync.advance(ms(2_000));
    assert!(matches!(sync.status(), ClientStatus::Active));
    assert_eq!(sync.frame(ms(2_000)).epoch, 2);
}

#[test]
fn c008_i05_client_does_not_send_a_ninth_unresolved_message() {
    let catalog = fixture_catalog();
    let mut sync = start(&catalog, &[row(1, 1, 0)]);
    for step in 1..=8 {
        send_movement(&mut sync, &catalog, ms(step * 50));
    }
    assert_eq!(sync.outstanding.len(), 8);
    assert!(sync.prepare_movement(1, 0, ms(450)).is_none());
}

#[test]
fn c009_i03_capped_jitter_clock_resumes_at_the_held_position_without_rewinding() {
    let catalog = fixture_catalog();
    let local = row(1, 1, 0);
    let mut sync = start(&catalog, &[local, row(2, 1, 0)]);
    let arrivals = [
        (2, 100, 100),
        (4, 245, 200),
        (6, 265, 300),
        (8, 515, 400),
        (10, 735, 500),
    ];
    let mut previous = (0.0, 0.0);
    let mut underrun = false;
    for ms_now in 1..=930_u64 {
        let before = sync.frame(ms(ms_now));
        if let Some(&(tick, _, x_cm)) = arrivals.iter().find(|(_, at, _)| *at == ms_now) {
            sync.receive(
                &catalog,
                ServerMsg::Snapshot(snapshot(1, tick, tick, &[local, row(2, 1, x_cm)])),
                ms(ms_now),
            )
            .unwrap();
        }
        let frame = sync.frame(ms(ms_now));
        let e = frame.entities[1];
        assert!((e.draw_x_cm - before.entities[1].draw_x_cm).abs() < 0.001);
        assert!(e.draw_x_cm + 0.001 >= previous.0 && e.draw_x_cm <= e.x_cm + 0.001);
        assert!(e.travel.distance_m + 0.000001 >= previous.1);
        if frame.interpolation_underrun {
            underrun = true;
            assert_eq!(e.draw_x_cm, e.x_cm);
            assert_eq!(e.travel.velocity_mps, bevy::prelude::Vec2::ZERO);
        }
        previous = (e.draw_x_cm, e.travel.distance_m);
    }
    assert!(underrun);
}

#[test]
fn c009_i06_a_remote_discontinuity_does_not_interpolate_or_add_stride_distance() {
    let catalog = fixture_catalog();
    let local = row(1, 1, 0);
    let mut sync = start(&catalog, &[local, row(2, 1, 0)]);
    for (i, x_cm) in [30, 60, 560, 560].into_iter().enumerate() {
        let tick = (i as u64 + 1) * 2;
        sync.receive(
            &catalog,
            ServerMsg::Snapshot(snapshot(1, tick, tick, &[local, row(2, 1, x_cm)])),
            ms(tick * 50),
        )
        .unwrap();
    }
    let before = sync.frame(ms(499)).entities[1];
    let after = sync.frame(ms(500)).entities[1];
    assert_eq!((before.draw_x_cm, after.draw_x_cm), (60.0, 560.0));
    assert!(after.travel.cut > before.travel.cut);
    assert_eq!(before.travel.distance_m, after.travel.distance_m);
    assert_eq!(after.travel.velocity_mps, bevy::prelude::Vec2::ZERO);
}

#[test]
fn c009_i05_reconciliation_can_move_the_visual_root_without_inventing_a_step() {
    let catalog = fixture_catalog();
    let mut sync = start(&catalog, &[row(1, 1, 0)]);
    send_movement(&mut sync, &catalog, ms(50));
    let before = sync.frame(ms(100)).entities[0];
    let mut correction = snapshot(1, 2, 2, &[row(1, 1, 85)]);
    correction.last_resolved_client_seq = 1;
    sync.receive(&catalog, ServerMsg::Snapshot(correction), ms(100))
        .unwrap();
    let first = sync.frame(ms(100)).entities[0];
    assert_eq!(before.draw_x_cm, first.draw_x_cm);
    assert_eq!(first.x_cm, 85.0);
    // The picture closes the difference without a jump and without overshooting.
    let mut previous = first.draw_x_cm;
    for now in (110..=340).step_by(10) {
        let drawn = sync.frame(ms(now)).entities[0].draw_x_cm;
        assert!(drawn >= previous && drawn <= 85.0, "{drawn} at {now} ms");
        assert!(
            drawn - previous < 12.0,
            "{drawn} after {previous} at {now} ms"
        );
        previous = drawn;
    }
    // A step that samples nothing adds no stride.
    sync.begin_step(&catalog);
    let last = sync.frame(ms(350)).entities[0];
    assert_eq!(last.draw_x_cm, 85.0);
    assert_eq!(last.travel.distance_m, before.travel.distance_m);
    assert_eq!(last.travel.velocity_mps, bevy::prelude::Vec2::ZERO);
}

/// The authority's rule (C011-I02): hold the newest applied direction, one step per tick.
/// `applied` is the last sample each two-tick view reports, bunched or late at will.
fn walk_east(sync: &mut ClientSync, catalog: &Catalog, applied: &[u64]) -> f32 {
    let stride = catalog.mount().step_cm() as f32;
    for (view, &last_applied) in applied.iter().enumerate() {
        let tick = (view as u64 + 1) * 2;
        for step in tick - 1..=tick {
            send_movement(sync, catalog, ms(step * 50));
            assert_eq!(
                x(sync, 1, ms(step * 50)),
                stride * step as f32,
                "step {step}"
            );
        }
        // The first sample applies on tick 3: the authority has walked `tick - 2` strides.
        let walked = stride as i32 * (tick as i32 - 2).max(0);
        let mut view = snapshot(1, tick, tick, &[row(1, 1, walked)]);
        view.last_applied_move_seq = last_applied;
        view.last_resolved_client_seq = last_applied;
        sync.receive(catalog, ServerMsg::Snapshot(view), ms(tick * 50 + 5))
            .unwrap();
        assert_eq!(
            x(sync, 1, ms(tick * 50 + 5)),
            stride * tick as f32,
            "view of tick {tick}"
        );
    }
    stride
}

#[test]
fn c009_i04_c011_i02_bunched_and_late_intents_never_move_the_prediction() {
    let catalog = fixture_catalog();
    let mut sync = start(&catalog, &[row(1, 1, 0)]);
    // On time, one late, three bunched, on time, two late, caught up.
    walk_east(&mut sync, &catalog, &[0, 2, 3, 7, 8, 9, 12, 14]);
    assert_eq!(sync.stats().corrections, 0);
}

#[test]
fn c009_i04_a_stop_shows_at_once_and_holds_while_the_authority_catches_up() {
    let catalog = fixture_catalog();
    let mut sync = start(&catalog, &[row(1, 1, 0)]);
    let stride = walk_east(&mut sync, &catalog, &[0, 2, 4, 6]);
    let stopped = stride * 8.0;
    // Steps 9 and 10 sample neutral; the authority still walks ticks 9 and 10.
    for step in 9..=10 {
        steer(&mut sync, &catalog, (0, 0), ms(step * 50));
        assert_eq!(x(&sync, 1, ms(step * 50)), stopped);
    }
    let mut view = snapshot(1, 10, 10, &[row(1, 1, stopped as i32)]);
    view.last_applied_move_seq = 8;
    view.last_resolved_client_seq = 8;
    sync.receive(&catalog, ServerMsg::Snapshot(view), ms(505))
        .unwrap();
    assert_eq!(x(&sync, 1, ms(505)), stopped);
    assert_eq!(sync.stats().corrections, 0);
}

#[test]
fn c009_i04_the_picture_crosses_one_stride_evenly_within_a_fixed_step() {
    let catalog = fixture_catalog();
    let mut sync = start(&catalog, &[row(1, 1, 0)]);
    let stride = walk_east(&mut sync, &catalog, &[0, 2]);
    let drawn = |alpha: f32| sync.present(ms(210), alpha).entities[0];
    assert_eq!(drawn(0.0).draw_x_cm, stride * 3.0);
    assert_eq!(drawn(0.5).draw_x_cm, stride * 3.5);
    assert_eq!(drawn(1.0).draw_x_cm, stride * 4.0);
    // Stride distance follows the same fraction, at a constant speed.
    let (half, whole) = (drawn(0.5).travel, drawn(1.0).travel);
    assert!((whole.distance_m - half.distance_m - f64::from(stride) * 0.005).abs() < 1e-6);
    assert_eq!(half.velocity_mps, whole.velocity_mps);
    assert!(half.velocity_mps.x > 0.0);
}

#[test]
fn adr0027_c009_i04_a_climbing_character_is_not_predicted_forward() {
    let catalog = fixture_catalog();
    let mut sync = start(&catalog, &[row(1, 1, 0)]);
    let stride = walk_east(&mut sync, &catalog, &[0, 2]);
    // The authority does not integrate a body that is climbing down, whatever it holds.
    let climbing = EntityRow {
        action: ACTION_DISMOUNTING,
        ..row(1, 1, (stride * 2.0) as i32)
    };
    let mut view = snapshot(1, 6, 6, &[climbing]);
    view.last_applied_move_seq = 4;
    view.last_resolved_client_seq = 4;
    sync.receive(&catalog, ServerMsg::Snapshot(view), ms(305))
        .unwrap();
    assert_eq!(x(&sync, 1, ms(305)), stride * 2.0);
    sync.begin_step(&catalog);
    assert_eq!(x(&sync, 1, ms(350)), stride * 2.0);
}

#[test]
fn adr0062_c011_i09_c009_i04_sprint_prediction_matches_authority_across_exhaustion_and_recovery() {
    let catalog = fixture_catalog();
    let rules = *catalog
        .mount()
        .running()
        .expect("shipped catalog defines running rules");
    let walk_step = catalog.mount().step_cm();
    let run_step = rules.run_step_cm(tbg_world_core::Runner::Mount, walk_step);
    assert!(run_step > walk_step);

    // Start far west on an open eastbound line in Explorer City, or simply test near zero
    // where walking east 100+ ticks stays clear — let's use the exact authority movement math!
    let mut auth_stamina = tbg_world_core::Stamina::default();
    let mut auth_x: i32 = -2000;
    let mut sync = awaiting_baseline(&catalog);
    let mut first = snapshot(1, 1, 0, &[row(1, 1, auth_x)]);
    first.self_stamina = auth_stamina.to_wire(rules.stamina_max);
    sync.receive(&catalog, ServerMsg::Snapshot(first), Duration::ZERO)
        .unwrap();

    // Establish 0-tick lead by stepping and applying a 1-tick walk east.
    sync.begin_step(&catalog);
    let m1 = sync
        .prepare_paced_movement(1, 0, tbg_world_core::Pace::Run, ms(50))
        .unwrap();
    assert!(matches!(
        m1,
        ClientMsg::Intent(Intent {
            kind: IntentKind::Sprint { dir_x: 1, dir_z: 0 },
            ..
        })
    ));
    sync.record_sent(&catalog, &m1, ms(50)).unwrap();

    // Advance authority and client together for 400 ticks while holding Run, alternating
    // east/west every 40 ticks so the mount stays in open walkable space while crossing
    // exhaustion (tick 250) and winded recovery (tick 375).
    let mut dir_x: i8 = 1;
    let mut held_dir = tbg_world_core::Direction::steer(1, 0).unwrap();
    let mut seq = 1u64;
    let mut saw_winded = false;
    let mut saw_recovered = false;
    for tick in 1..=400u64 {
        if tick > 1 {
            if tick % 40 == 1 {
                dir_x = -dir_x;
            }
            held_dir = tbg_world_core::Direction::steer(dir_x, 0).unwrap();
            sync.begin_step(&catalog);
            let msg = sync
                .prepare_paced_movement(dir_x, 0, tbg_world_core::Pace::Run, ms(tick * 50))
                .unwrap();
            sync.record_sent(&catalog, &msg, ms(tick * 50)).unwrap();
            seq += 1;
        }
        // Authority step for this tick using the exact same shared RunRules.
        let ran = rules.carry(
            tbg_world_core::Runner::Mount,
            &mut auth_stamina,
            true,
            tbg_world_core::Pace::Run,
        );
        let step_cm = if ran { run_step } else { walk_step };
        auth_x += i32::from(held_dir.components().0.signum()) * step_cm;
        if auth_stamina.winded() {
            saw_winded = true;
        } else if saw_winded {
            saw_recovered = true;
        }

        // Verify predicted position and predicted stamina gauge BEFORE snapshot arrives!
        let frame = sync.frame(ms(tick * 50));
        let local = frame.entities.iter().find(|e| e.local).unwrap();
        assert_eq!(
            local.x_cm, auth_x as f32,
            "predicted x mismatch at tick {tick}"
        );
        let gauge = frame.stamina.expect("stamina gauge present");
        assert_eq!(
            (gauge.left, gauge.max, gauge.winded),
            (
                auth_stamina.left(rules.stamina_max),
                rules.stamina_max,
                auth_stamina.winded()
            ),
            "predicted stamina mismatch at tick {tick}"
        );

        // Deliver server snapshot every 2 ticks.
        if tick % 2 == 0 {
            let mut view = snapshot(1, tick + 1, tick, &[row(1, 1, auth_x)]);
            view.last_applied_move_seq = seq;
            view.last_resolved_client_seq = seq;
            view.self_stamina = auth_stamina.to_wire(rules.stamina_max);
            sync.receive(&catalog, ServerMsg::Snapshot(view), ms(tick * 50 + 5))
                .unwrap();
        }
    }
    assert!(saw_winded, "mount must exhaust stamina during 400-tick run");
    assert!(saw_recovered, "mount must recover from winded state");
    assert_eq!(
        sync.stats().corrections,
        0,
        "client prediction must match authority across run, exhaustion, and recovery with zero corrections"
    );
}

#[test]
fn adr0062_c011_i09_dismount_snapshot_switches_runner_prediction_immediately() {
    let catalog = fixture_catalog();
    let rules = *catalog.mount().running().unwrap();
    let rider_ref = catalog
        .content_ref(tbg_world_core::content::ContentId {
            kind: DefinitionKind::Rider,
            key: catalog.mount().rider().key(),
        })
        .unwrap();
    let mut sync = awaiting_baseline(&catalog);
    let mut mounted = snapshot(1, 1, 0, &[row(1, 1, 0)]);
    mounted.self_stamina = 600; // Mount partially drained.
    sync.receive(&catalog, ServerMsg::Snapshot(mounted), Duration::ZERO)
        .unwrap();
    assert_eq!(sync.frame(Duration::ZERO).stamina.unwrap().left, 600);

    // Dismount completes: snapshot carries rider content_ref and rested explorer stamina (1000).
    let mut on_foot_row = row(1, 1, 0);
    on_foot_row.content_ref = rider_ref;
    let mut dismounted = snapshot(1, 2, 1, &[on_foot_row]);
    dismounted.self_stamina = rules.stamina_max;
    sync.receive(&catalog, ServerMsg::Snapshot(dismounted), ms(50))
        .unwrap();
    assert_eq!(sync.frame(ms(50)).stamina.unwrap().left, rules.stamina_max);

    // Immediately sprinting on foot must use the Explorer step (18 cm) and drain (5/tick),
    // not the Mount step (21 cm) or mount drain (4/tick).
    sync.begin_step(&catalog);
    let sprint = sync
        .prepare_paced_movement(1, 0, tbg_world_core::Pace::Run, ms(100))
        .unwrap();
    sync.record_sent(&catalog, &sprint, ms(100)).unwrap();
    let frame = sync.frame(ms(100));
    let expected_step = rules.run_step_cm(
        tbg_world_core::Runner::Explorer,
        catalog.mount().rider().step_cm(),
    );
    assert_eq!(frame.entities[0].x_cm, expected_step as f32);
    assert_eq!(
        frame.stamina.unwrap().left,
        rules.stamina_max - rules.explorer.drain_per_tick
    );
}
