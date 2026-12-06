//! ADR-0030 wire 1.7: SelectWeapon (0x07), SelectMount (0x08), and per-row
//! weapon_id + monotonic action_seq for zero-duplication ranged VFX sync.

mod fixtures;

use tbg_world_protocol::{
    ClientMsg, Intent, IntentKind, MAX_WEAPON_ID, ServerMsg, WireError, decode_client,
    decode_server, encode_client,
};

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_29.hex"), name)
}

#[test]
fn adr0030_select_weapon_round_trips_and_rejects_out_of_range_ids() {
    let message = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::SelectWeapon { weapon_id: 2 },
    });
    let bytes = fixture("select_weapon");
    assert_eq!(decode_client(&bytes), Ok(message.clone()));
    assert_eq!(encode_client(&message).unwrap(), bytes);

    for weapon_id in 0..=5 {
        let selected = ClientMsg::Intent(Intent {
            client_seq: 1,
            region_epoch: 1,
            kind: IntentKind::SelectWeapon { weapon_id },
        });
        assert_eq!(
            decode_client(&encode_client(&selected).unwrap()),
            Ok(selected)
        );
    }

    let invalid = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::SelectWeapon {
            weapon_id: MAX_WEAPON_ID + 1,
        },
    });
    assert_eq!(encode_client(&invalid), Err(WireError::InvalidOrdinal));

    let mut wire_invalid = bytes;
    *wire_invalid.last_mut().unwrap() = MAX_WEAPON_ID + 1;
    assert_eq!(decode_client(&wire_invalid), Err(WireError::InvalidOrdinal));
}

#[test]
fn adr0030_select_mount_round_trips_and_rejects_zero_ordinal() {
    let message = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::SelectMount { mount_ordinal: 11 },
    });
    let bytes = fixture("select_mount");
    assert_eq!(decode_client(&bytes), Ok(message.clone()));
    assert_eq!(encode_client(&message).unwrap(), bytes);

    let zero = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::SelectMount { mount_ordinal: 0 },
    });
    assert_eq!(encode_client(&zero), Err(WireError::InvalidOrdinal));

    let mut wire_zero = bytes;
    *wire_zero.last_mut().unwrap() = 0;
    assert_eq!(decode_client(&wire_zero), Err(WireError::InvalidOrdinal));
}

#[test]
fn adr0030_rows_carry_weapon_id_and_action_seq_and_reject_invalid_weapon() {
    let mut bytes = fixture("snapshot_min");
    // ADR-0035 (1.14) appends the row's level, one more byte at the end.
    // ECO06 (1.19, ADR-0041) appends the row's standing, one more byte at the end.
    let len = bytes.len() - 5;
    bytes[len - 2] = MAX_WEAPON_ID;
    bytes[len - 1] = 42;
    let Ok(ServerMsg::Snapshot(view)) = decode_server(&bytes) else {
        panic!("valid v1.7 snapshot decodes");
    };
    assert_eq!(view.rows[0].weapon_id, MAX_WEAPON_ID);
    assert_eq!(view.rows[0].action_seq, 42);

    bytes[len - 2] = MAX_WEAPON_ID + 1;
    assert_eq!(decode_server(&bytes), Err(WireError::InvalidOrdinal));
}

#[test]
fn adr0030_rejects_v1_6_frames_with_version_error() {
    let old = fixtures::section(include_str!("fixtures/v1_6.hex"), "shoot_target");
    assert_eq!(decode_client(&old), Err(WireError::Version));
}
