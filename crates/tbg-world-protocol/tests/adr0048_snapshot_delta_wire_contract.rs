//! ADR-0048 wire 1.21 (carried by 1.22 fixtures): delta snapshots at their exact octets, rebuilt into the full views.

mod fixtures;

use std::sync::Arc;

use tbg_world_protocol::{
    EntityLife, EntityRow, ServerDecoder, ServerMsg, Snapshot, SnapshotEncoder, VERSION_MINOR,
    WireError, decode_server,
};

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_34.hex"), name)
}

fn row(entity_id: u64, x_cm: i32) -> EntityRow {
    EntityRow {
        entity_id,
        entity_generation: 1,
        content_ref: 1,
        x_cm,
        z_cm: 0,
        facing: 0,
        hp: 10,
        max_hp: 10,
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

fn view(view_seq: u64, tick: u64, moves: u64, rows: Vec<EntityRow>) -> Snapshot {
    Snapshot {
        region_epoch: 1,
        view_seq,
        server_tick: tick,
        last_applied_move_seq: moves,
        last_resolved_client_seq: moves + 1,
        self_attack_ready_tick: 0,
        self_experience: 5,
        self_stamina: 0,
        rows,
    }
}

/// Entity 2 walks 40 cm and turns, 5 leaves, 7 enters, 9 stands; then 2 keeps walking.
fn views() -> [Snapshot; 3] {
    let turned = EntityRow {
        facing: 2,
        ..row(2, 140)
    };
    let walked = EntityRow {
        facing: 2,
        ..row(2, 180)
    };
    [
        view(9, 100, 3, vec![row(2, 100), row(5, 0), row(9, 0)]),
        view(10, 102, 4, vec![turned, row(7, 0), row(9, 0)]),
        view(11, 104, 5, vec![walked, row(7, 0), row(9, 0)]),
    ]
}

const FRAMES: [&str; 3] = ["delta_baseline", "delta_moved", "delta_predicted"];

#[test]
fn adr0048_the_encoder_writes_the_canonical_octets() {
    assert!(VERSION_MINOR >= 21, "delta snapshots exist from 1.21 on");
    let mut encoder = SnapshotEncoder::default();
    for (view, name) in views().into_iter().zip(FRAMES) {
        assert_eq!(
            encoder.encode(Arc::new(view)).unwrap(),
            fixture(name),
            "{name}"
        );
    }
}

#[test]
fn adr0048_the_decoder_rebuilds_each_full_view() {
    let mut decoder = ServerDecoder::default();
    for (view, name) in views().into_iter().zip(FRAMES) {
        assert_eq!(
            decoder.decode(&fixture(name)),
            Ok(ServerMsg::Snapshot(view)),
            "{name}"
        );
    }
}

#[test]
fn adr0048_a_delta_without_its_baseline_is_refused() {
    assert_eq!(
        decode_server(&fixture("delta_moved")),
        Err(WireError::UnexpectedMessage)
    );
    let mut decoder = ServerDecoder::default();
    decoder.decode(&fixture("delta_baseline")).unwrap();
    // The predicted frame names baseline view 10, not view 9.
    assert_eq!(
        decoder.decode(&fixture("delta_predicted")),
        Err(WireError::StaleView)
    );
}

#[test]
fn adr0048_a_flagged_field_must_change() {
    let mut moved = fixture("delta_moved");
    // Entity 2's new facing, 0x02 at offset 23 (shifted +1 by self_stamina in 1.30), rewritten as its old facing.
    assert_eq!(moved[23], 0x02);
    moved[23] = 0x00;
    let mut decoder = ServerDecoder::default();
    decoder.decode(&fixture("delta_baseline")).unwrap();
    assert_eq!(decoder.decode(&moved), Err(WireError::NonCanonical));
}
