//! ADR-0025 wire 1.4: each entity row carries its visible action.

mod fixtures;

use tbg_world_protocol::{MAX_ACTION, ServerMsg, WireError, decode_server};

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_33.hex"), name)
}

#[test]
fn adr0025_rows_carry_actions_and_reject_unknown_codes() {
    let ServerMsg::Snapshot(view) = decode_server(&fixture("snapshot_max")).unwrap() else {
        panic!("a snapshot fixture");
    };
    assert!(
        view.rows.iter().all(|row| row.action == 3),
        "charge in every row"
    );
    // ADR-0027 (1.5) adds 4 and 5; ADR-0028 (1.6) adds 6 (shoot) and 7 (reload);
    // ADR-0030 (1.7) appends weapon_id and action_seq after action, and adds 8 (dual_attack).
    let mut bytes = fixture("snapshot_min");
    // ADR-0035 (1.14) appends the row's level, one more byte at the end; ECO06 (1.19,
    // ADR-0041) appends the row's standing, one more.
    let action_offset = bytes.len() - 8;
    bytes[action_offset] = MAX_ACTION + 1;
    assert_eq!(decode_server(&bytes), Err(WireError::InvalidAction));
}
