//! Golden inherited bodies under the current envelope and C007/C009 boundaries.

use tbg_world_protocol::{
    ClientMsg, ClientSequence, ClientView, EntityLife, EntityRow, HEADER_LEN, Hello, Intent,
    IntentKind, IntentResult, MAX_CLIENT_FRAME, MAX_CONTROL_FRAME, MAX_SNAPSHOT_FRAME,
    MAX_SNAPSHOT_ROWS, ProtocolErrorCode, RegionBegin, ResultCode, Resync, ServerMsg, Snapshot,
    Welcome, WireError, decode_client, decode_hello, decode_server, encode_client, encode_server,
};

mod fixtures;

const MAX_SEQUENCE: u64 = u64::MAX - 1;
const MINIMAL_VIEW_COUNT_OFFSET: usize = HEADER_LEN + 6 + 1 + 1;
// ADR-0024: the one-byte zero experience precedes the row count; ADR-0062 appends self_stamina.

fn legacy_fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1.hex"), name)
}

fn fixture(name: &str) -> Vec<u8> {
    if matches!(
        name,
        "welcome_min" | "welcome_max" | "snapshot_min" | "snapshot_max"
    ) {
        return fixtures::section(include_str!("fixtures/v1_31.hex"), name);
    }
    let mut bytes = legacy_fixture(name);
    assert_eq!(&bytes[..6], b"TBGO\x01\x00", "{name}");
    // The checked-in v1.0 fixture pins the body. The exact current header
    // uses the current minor byte on inherited client and server opcodes.
    bytes[5] = tbg_world_protocol::VERSION_MINOR;
    bytes
}

fn hello() -> Hello {
    Hello {
        catalog_digest: [0; 32],
        dev_credential: [0; 32],
    }
}

fn movement(client_seq: u64, region_epoch: u64) -> ClientMsg {
    ClientMsg::Intent(Intent {
        client_seq,
        region_epoch,
        kind: IntentKind::Move {
            dir_x: -1,
            dir_z: 1,
        },
    })
}

fn region_begin(region_epoch: u64) -> RegionBegin {
    RegionBegin {
        region_epoch,
        region_id: region_epoch,
        self_entity_id: 1,
        self_entity_generation: 1,
        begin_tick: 0,
    }
}

fn complete_view(region_epoch: u64, view_seq: u64) -> Snapshot {
    Snapshot {
        region_epoch,
        view_seq,
        server_tick: 0,
        last_applied_move_seq: 0,
        last_resolved_client_seq: 0,
        self_attack_ready_tick: 0,
        self_experience: 0,
        self_stamina: 0,
        rows: vec![EntityRow {
            entity_id: 1,
            entity_generation: 1,
            content_ref: 1,
            x_cm: 0,
            z_cm: 0,
            facing: 0,
            hp: 1,
            max_hp: 1,
            life: EntityLife::Live,
            action: 0,
            weapon_id: 0,
            action_seq: 0,
            rider: None,
            pvp_flags: 0,
            appearance: 0,
            level: 0,
            standing: 0,
        }],
    }
}

#[test]
fn client_opcodes_match_the_exact_shortest_and_longest_v1_fixtures() {
    // C007-I01/I02: fixed envelope, shortest varints, and explicit opcode and kind bytes.
    let samples = [
        ("hello_min", ClientMsg::Hello(hello()), 72),
        (
            "hello_max",
            ClientMsg::Hello(Hello {
                catalog_digest: std::array::from_fn(|n| n as u8),
                dev_credential: std::array::from_fn(|n| 32 + n as u8),
            }),
            72,
        ),
        ("move_min", movement(1, 1), 13),
        (
            "move_max",
            ClientMsg::Intent(Intent {
                client_seq: MAX_SEQUENCE,
                region_epoch: u64::MAX,
                kind: IntentKind::Move {
                    dir_x: 1,
                    dir_z: -1,
                },
            }),
            31,
        ),
        (
            "attack_min",
            ClientMsg::Intent(Intent {
                client_seq: 1,
                region_epoch: 1,
                kind: IntentKind::AttackTarget {
                    entity_id: 1,
                    entity_generation: 1,
                },
            }),
            13,
        ),
        (
            "attack_max",
            ClientMsg::Intent(Intent {
                client_seq: MAX_SEQUENCE,
                region_epoch: u64::MAX,
                kind: IntentKind::AttackTarget {
                    entity_id: u64::MAX,
                    entity_generation: u64::MAX,
                },
            }),
            49,
        ),
        (
            "resync_min",
            ClientMsg::Resync(Resync {
                client_seq: 1,
                known_region_epoch: 0,
                known_view_seq: 0,
            }),
            11,
        ),
        (
            "resync_max",
            ClientMsg::Resync(Resync {
                client_seq: MAX_SEQUENCE,
                known_region_epoch: u64::MAX,
                known_view_seq: u64::MAX,
            }),
            38,
        ),
        ("pong_min", ClientMsg::Pong { nonce: 0 }, 9),
        ("pong_max", ClientMsg::Pong { nonce: u64::MAX }, 18),
    ];
    for (name, message, length) in samples {
        let bytes = fixture(name);
        assert_eq!(bytes.len(), length, "{name}");
        assert_eq!(encode_client(&message), Ok(bytes.clone()), "{name}");
        assert_eq!(decode_client(&bytes), Ok(message), "{name}");
    }
}

#[test]
fn server_opcodes_match_exact_v1_fixtures_including_a_full_extreme_view() {
    // C006-I03/I06 and C007-I01/I06: the count is explicit and no collection tag
    // or runtime identity appears inside a public row.
    let rows = (u64::MAX - 127..=u64::MAX)
        .map(|id| EntityRow {
            entity_id: id,
            entity_generation: u64::MAX,
            content_ref: u16::MAX,
            x_cm: i32::MIN,
            z_cm: i32::MAX,
            facing: 7,
            hp: 10_000,
            max_hp: 10_000,
            life: EntityLife::Returning,
            action: 3,
            weapon_id: 2,
            action_seq: u16::MAX,
            rider: None,
            pvp_flags: 0,
            appearance: 0,
            level: 0,
            standing: 0,
        })
        .collect();
    let samples = [
        (
            "welcome_min",
            ServerMsg::Welcome(Welcome {
                session_generation: 1,
                world_id: 1,
                character_id: 1,
                wallet_balance: 0,
                wallet_revision: 1,
                nameplate_colors: tbg_world_core::Reputation::DEFAULT_NAMEPLATE_RGB,
            }),
            28,
        ),
        (
            "welcome_max",
            ServerMsg::Welcome(Welcome {
                session_generation: u64::MAX,
                world_id: u64::MAX,
                character_id: u64::MAX,
                wallet_balance: i64::MAX as u64,
                wallet_revision: i64::MAX as u64,
                nameplate_colors: [[255, 255, 255]; 5],
            }),
            71,
        ),
        (
            "region_begin_min",
            ServerMsg::RegionBegin(region_begin(1)),
            13,
        ),
        (
            "region_begin_max",
            ServerMsg::RegionBegin(RegionBegin {
                region_epoch: u64::MAX,
                region_id: u64::MAX,
                self_entity_id: u64::MAX,
                self_entity_generation: u64::MAX,
                begin_tick: u64::MAX,
            }),
            58,
        ),
        // ADR-0035 (1.14): each row ends with its level; ECO06 (1.19, ADR-0041) with its standing.
        // ADR-0062 (1.30): SnapshotHeader appends self_stamina after self_experience.
        ("snapshot_min", ServerMsg::Snapshot(complete_view(1, 1)), 34),
        (
            "snapshot_max",
            ServerMsg::Snapshot(Snapshot {
                region_epoch: u64::MAX,
                view_seq: u64::MAX,
                server_tick: u64::MAX,
                last_applied_move_seq: MAX_SEQUENCE,
                last_resolved_client_seq: MAX_SEQUENCE,
                self_attack_ready_tick: u64::MAX,
                self_experience: u32::MAX,
                self_stamina: u16::MAX,
                rows,
            }),
            HEADER_LEN + 70 + MAX_SNAPSHOT_ROWS * 49,
        ),
        (
            "intent_result_min",
            ServerMsg::IntentResult(IntentResult {
                client_seq: 1,
                result_code: ResultCode::Accepted,
            }),
            10,
        ),
        (
            "intent_result_max",
            ServerMsg::IntentResult(IntentResult {
                client_seq: MAX_SEQUENCE,
                result_code: ResultCode::RuleRejected,
            }),
            19,
        ),
        ("ping_min", ServerMsg::Ping { nonce: 0 }, 9),
        ("ping_max", ServerMsg::Ping { nonce: u64::MAX }, 18),
        (
            "protocol_error_min",
            ServerMsg::ProtocolError(ProtocolErrorCode::Malformed),
            9,
        ),
        (
            "protocol_error_max",
            ServerMsg::ProtocolError(ProtocolErrorCode::Unavailable),
            9,
        ),
    ];
    for (name, message, length) in samples {
        let bytes = fixture(name);
        assert_eq!(bytes.len(), length, "{name}");
        assert_eq!(encode_server(&message), Ok(bytes.clone()), "{name}");
        assert_eq!(decode_server(&bytes), Ok(message), "{name}");
    }
}

#[test]
fn unstable_opcode_and_code_values_do_not_become_v1_variants() {
    // C007-I01/I02: header, directional and nested discriminators are checked.
    let pong = fixture("pong_min");
    for (offset, invalid, error) in [
        (0, b'X', WireError::Magic),
        (4, 2, WireError::Version),
        (5, u8::MAX, WireError::Version),
        (6, 0x7f, WireError::UnknownOpcode),
        (6, 0x85, WireError::WrongDirection),
        (7, 1, WireError::Flags),
    ] {
        let mut bytes = pong.clone();
        bytes[offset] = invalid;
        assert_eq!(decode_client(&bytes), Err(error), "offset {offset}");
    }
    assert_eq!(decode_server(&pong), Err(WireError::WrongDirection));
    assert_eq!(
        decode_client(&pong[..HEADER_LEN - 1]),
        Err(WireError::Truncated)
    );

    let mut intent = fixture("move_min");
    // 3 is Steer (ADR-0024), 4/5 Dismount/Mount (ADR-0027), 6 ShootTarget
    // (ADR-0028), 7/8 SelectWeapon/SelectMount (ADR-0030), 9 aims and 10 selects appearance.
    intent[HEADER_LEN + 2] = 0xff;
    assert_eq!(decode_client(&intent), Err(WireError::UnknownOpcode));
    let mut outcome = fixture("intent_result_min");
    let outcome_code = outcome.last_mut().expect("fixture includes a result code");
    *outcome_code = 7;
    assert_eq!(decode_server(&outcome), Err(WireError::UnknownOpcode));
    let mut error = fixture("protocol_error_min");
    let error_code = error.last_mut().expect("fixture includes an error code");
    *error_code = 0;
    assert_eq!(decode_server(&error), Err(WireError::UnknownOpcode));
}

#[test]
fn both_wire_directions_require_the_exact_current_profile() {
    // C007-I01: historical frames are evidence for body compatibility.
    assert_eq!(
        decode_client(&legacy_fixture("hello_min")),
        Err(WireError::Version)
    );
    assert_eq!(
        decode_server(&legacy_fixture("welcome_min")),
        Err(WireError::Version)
    );
}

#[test]
fn codec_rejects_large_envelopes_excessive_counts_and_truncated_rows() {
    // C007-I01/I02: content body bounds precede DTO allocation.
    let client = vec![0; MAX_CLIENT_FRAME + 1];
    assert_eq!(decode_client(&client), Err(WireError::Oversized));
    let mut control = fixture("ping_min");
    control.resize(MAX_CONTROL_FRAME + 1, 0);
    assert_eq!(decode_server(&control), Err(WireError::Oversized));
    let mut view = fixture("snapshot_min");
    view.resize(MAX_SNAPSHOT_FRAME + 1, 0);
    assert_eq!(decode_server(&view), Err(WireError::Oversized));

    let view = fixture("snapshot_min");
    let count_offset = MINIMAL_VIEW_COUNT_OFFSET;
    for encoded_count in [[0x81, 0x01], [0xff, 0x7f]] {
        // No row data follows the declared count. It is rejected before
        // allocating space for, or trying to decode, any row.
        let mut declared = view[..count_offset].to_vec();
        declared.extend_from_slice(&encoded_count);
        assert_eq!(decode_server(&declared), Err(WireError::InvalidCount));
    }
    assert_eq!(
        decode_server(&view[..view.len() - 1]),
        Err(WireError::Truncated)
    );
    let mut zero = view.clone();
    zero[count_offset] = 0;
    assert_eq!(decode_server(&zero), Err(WireError::InvalidCount));
}

#[test]
fn codec_rejects_noncanonical_values_trailing_bytes_and_invalid_scalars() {
    let mut bytes = fixture("pong_min");
    bytes[HEADER_LEN] = 0x80;
    bytes.push(0x00);
    assert!(matches!(
        decode_client(&bytes),
        Err(WireError::NonCanonical | WireError::Malformed)
    ));

    let mut bytes = fixture("pong_max");
    *bytes.last_mut().expect("fixture includes a nonce") = 2;
    assert!(decode_client(&bytes).is_err(), "nonce overflow must fail");
    let mut bytes = fixture("pong_min");
    bytes.push(0);
    assert_eq!(decode_client(&bytes), Err(WireError::TrailingBytes));

    let mut bytes = fixture("move_min");
    *bytes.last_mut().expect("fixture includes a direction") = 2;
    assert_eq!(decode_client(&bytes), Err(WireError::InvalidDirection));
    let mut bytes = fixture("welcome_min");
    bytes[HEADER_LEN] = 0;
    assert_eq!(decode_server(&bytes), Err(WireError::InvalidIdentity));
    let mut bytes = fixture("snapshot_min");
    // hp, max_hp, life, action, weapon_id, action_seq and (1.14) level follow the facing byte.
    // ECO06 (1.19, ADR-0041) appends the row's standing, one more byte at the end.
    let facing = bytes.len() - 12;
    bytes[facing] = 8;
    assert_eq!(decode_server(&bytes), Err(WireError::InvalidFacing));
    let mut bytes = fixture("snapshot_min");
    bytes[HEADER_LEN + 3] = 1;
    assert_eq!(decode_server(&bytes), Err(WireError::InvalidWatermark));
}

#[test]
fn full_views_reject_duplicate_and_out_of_order_entity_ids() {
    // C006-I03 and C007-I06: another generation of the same ID still duplicates an entity.
    let mut bytes = fixture("snapshot_min");
    let first_row = MINIMAL_VIEW_COUNT_OFFSET + 1;
    let mut second_row = bytes[first_row..].to_vec();
    second_row[1] = 2; // Keep ID 1, change generation.
    bytes[MINIMAL_VIEW_COUNT_OFFSET] = 2;
    bytes.extend_from_slice(&second_row);
    assert_eq!(decode_server(&bytes), Err(WireError::UnorderedEntities));
    bytes[first_row] = 2; // First row ID 2, second row ID 1.
    assert_eq!(decode_server(&bytes), Err(WireError::UnorderedEntities));
}

#[test]
fn handshake_catalog_check_does_not_expose_development_credentials() {
    // C014-I06 and C007-I06: comparison is against the configured digest,
    // and the wire DTO's diagnostic formatting redacts token material.
    let message = Hello {
        catalog_digest: [12; 32],
        dev_credential: [23; 32],
    };
    assert_eq!(message.check_catalog(&[12; 32]), Ok(()));
    assert_eq!(
        message.check_catalog(&[34; 32]),
        Err(WireError::CatalogMismatch)
    );
    assert_eq!(decode_hello(&fixture("hello_min"), &[0; 32]), Ok(hello()));
    assert_eq!(
        decode_hello(&fixture("hello_min"), &[34; 32]),
        Err(WireError::CatalogMismatch)
    );
    assert_eq!(
        decode_hello(&fixture("pong_min"), &[0; 32]),
        Err(WireError::UnexpectedMessage)
    );
    let debug = format!("{:?}", ClientMsg::Hello(message));
    assert!(debug.contains("[redacted]"));
    assert!(!debug.contains("23"));
}

#[test]
fn session_sequences_gap_rejection_and_resync_share_one_order() {
    // C007-I04/I08: established sessions reject Hello and Pong leaves the sequence intact.
    let mut sequence = ClientSequence::new();
    assert_eq!(
        sequence.observe(&ClientMsg::Hello(hello())),
        Err(WireError::UnexpectedMessage)
    );
    sequence.observe(&ClientMsg::Pong { nonce: 22 }).unwrap();
    assert_eq!(sequence.observe(&movement(2, 1)), Err(WireError::Sequence));
    assert_eq!(sequence.observe(&movement(1, 1)), Ok(()));
    assert_eq!(sequence.observe(&movement(1, 1)), Err(WireError::Sequence));
    assert_eq!(
        sequence.observe(&ClientMsg::Resync(Resync {
            client_seq: 2,
            known_region_epoch: 1,
            known_view_seq: 3,
        })),
        Ok(())
    );
    assert_eq!(sequence.observe(&movement(3, 2)), Ok(()));
    assert_eq!(ClientSequence::new().next_expected(), 1);
    assert_eq!(sequence.next_expected(), 4);
    assert_eq!(encode_client(&movement(0, 1)), Err(WireError::Sequence));
}

#[test]
fn client_view_acceptance_requires_begin_and_exact_local_lifetime() {
    // C007-I05/I06 and C009-I01/I02: gaps are allowed, unlike old epochs/views.
    let mut view = ClientView::default();
    let first = complete_view(1, 1);
    assert_eq!(
        view.begin(region_begin(2)),
        Err(WireError::UnestablishedEpoch)
    );
    assert_eq!(view.accept(&first, 2), Err(WireError::UnestablishedEpoch));
    view.begin(region_begin(1)).unwrap();
    let mut skipped = complete_view(1, 3);
    skipped.rows[0].entity_generation = 2;
    assert_eq!(view.accept(&skipped, 2), Err(WireError::MissingSelf));
    skipped.rows[0].entity_generation = 1;
    skipped.rows[0].content_ref = 3;
    assert_eq!(view.accept(&skipped, 2), Err(WireError::InvalidOrdinal));
    skipped.rows[0].content_ref = 1;
    skipped.last_resolved_client_seq = 3;
    skipped.last_applied_move_seq = 2;
    assert_eq!(view.accept(&skipped, 2), Ok(()));
    assert_eq!(view.last_view_seq(), 3);
    assert_eq!(view.accept(&skipped, 2), Err(WireError::StaleView));
    assert_eq!(view.accept(&first, 2), Err(WireError::StaleView));
    let mut future = complete_view(2, 1);
    assert_eq!(view.accept(&future, 2), Err(WireError::UnestablishedEpoch));

    view.begin(region_begin(2)).unwrap();
    assert_eq!(view.accept(&first, 2), Err(WireError::UnestablishedEpoch));
    assert_eq!(view.accept(&future, 2), Err(WireError::InvalidWatermark));
    future.last_resolved_client_seq = 3;
    assert_eq!(view.accept(&future, 2), Ok(()));
    assert_eq!(view.last_view_seq(), 1);
    assert_eq!(view.begin(region_begin(1)), Err(WireError::StaleView));
}
