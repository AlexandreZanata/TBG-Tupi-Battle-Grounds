//! Wire 1.30 contract tests for ADR-0062 running pace (`0x1c Sprint`) and `self_stamina`
//! in `Snapshot` (`0x83`) and `SnapshotDelta` (`0x94`) (`C007-I01`, `C007-I02`, `C011-I09`).

mod fixtures;

use std::sync::Arc;

use tbg_world_protocol::{
    ClientMsg, EntityLife, EntityRow, HEADER_LEN, Intent, IntentKind, ServerDecoder, ServerMsg,
    Snapshot, SnapshotEncoder, VERSION_MINOR, WireError, decode_client, decode_server,
    encode_client, encode_server,
};

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_32.hex"), name)
}

fn sample_row(x_cm: i32) -> EntityRow {
    EntityRow {
        entity_id: 1,
        entity_generation: 1,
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

fn snap(view_seq: u64, tick: u64, self_stamina: u16, x_cm: i32) -> Snapshot {
    Snapshot {
        region_epoch: 1,
        view_seq,
        server_tick: tick,
        last_applied_move_seq: view_seq,
        last_resolved_client_seq: view_seq,
        self_attack_ready_tick: 0,
        self_experience: 10,
        self_stamina,
        rows: vec![sample_row(x_cm)],
    }
}

#[test]
fn adr0062_c007_sprint_intent_matches_canonical_fixtures_and_rejects_out_of_range() {
    assert!(
        VERSION_MINOR >= 30,
        "Sprint and self_stamina exist from 1.30 on"
    );
    let min = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::Sprint { dir_x: 1, dir_z: 0 },
    });
    let max = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::Sprint {
            dir_x: 127,
            dir_z: -127,
        },
    });
    for (name, msg) in [("sprint_min", min), ("sprint_max", max)] {
        let bytes = fixture(name);
        assert_eq!(
            &bytes[..HEADER_LEN],
            &[b'T', b'B', b'G', b'O', 1, VERSION_MINOR, 0x02, 0]
        );
        assert_eq!(encode_client(&msg), Ok(bytes.clone()), "{name}");
        assert_eq!(decode_client(&bytes), Ok(msg), "{name}");
    }
    assert_eq!(
        decode_client(&fixture("sprint_out_of_range")),
        Err(WireError::InvalidDirection)
    );
    assert_eq!(
        encode_client(&ClientMsg::Intent(Intent {
            client_seq: 1,
            region_epoch: 1,
            kind: IntentKind::Sprint {
                dir_x: -128,
                dir_z: 0
            },
        })),
        Err(WireError::InvalidDirection)
    );
}

#[test]
fn adr0062_c007_c011_i09_snapshot_and_delta_preserve_stamina_and_winded_bit() {
    let winded = snap(1, 10, 0x8000 | 120, 0);
    let drained = snap(2, 12, 0x8000 | 112, 42);
    let recovered = snap(3, 80, 252, 42);

    let full_bytes = fixture("snapshot_stamina_winded");
    assert_eq!(
        encode_server(&ServerMsg::Snapshot(winded.clone())),
        Ok(full_bytes.clone())
    );
    assert_eq!(
        decode_server(&full_bytes),
        Ok(ServerMsg::Snapshot(winded.clone()))
    );

    let mut encoder = SnapshotEncoder::default();
    let mut decoder = ServerDecoder::default();
    let frames = [
        ("snapshot_stamina_winded", winded),
        ("delta_stamina_drain", drained),
        ("delta_stamina_recover", recovered),
    ];
    for (name, view) in frames {
        let expected = fixture(name);
        assert_eq!(
            encoder.encode(Arc::new(view.clone())).unwrap(),
            expected,
            "{name}"
        );
        assert_eq!(
            decoder.decode(&expected),
            Ok(ServerMsg::Snapshot(view)),
            "{name}"
        );
    }
}

/// Print the ADR-0062 fixture sections (run with `--ignored --nocapture`).
#[test]
#[ignore = "prints fixture bytes"]
fn print_adr0062_fixtures() {
    let hex = |bytes: Vec<u8>| {
        bytes
            .chunks(16)
            .map(|c| {
                c.iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let sprint_min = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::Sprint { dir_x: 1, dir_z: 0 },
    });
    let sprint_max = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::Sprint {
            dir_x: 127,
            dir_z: -127,
        },
    });
    let mut sprint_oob = encode_client(&sprint_max).unwrap();
    let len = sprint_oob.len();
    sprint_oob[len - 2] = 0x80;
    sprint_oob[len - 1] = 0x00;

    let mut encoder = SnapshotEncoder::default();
    let winded = encoder
        .encode(Arc::new(snap(1, 10, 0x8000 | 120, 0)))
        .unwrap();
    let drained = encoder
        .encode(Arc::new(snap(2, 12, 0x8000 | 112, 42)))
        .unwrap();
    let recovered = encoder.encode(Arc::new(snap(3, 80, 252, 42))).unwrap();

    for (name, bytes) in [
        ("sprint_min", encode_client(&sprint_min).unwrap()),
        ("sprint_max", encode_client(&sprint_max).unwrap()),
        ("sprint_out_of_range", sprint_oob),
        ("snapshot_stamina_winded", winded),
        ("delta_stamina_drain", drained),
        ("delta_stamina_recover", recovered),
    ] {
        println!("[{name}]\n{}\n", hex(bytes));
    }
}
