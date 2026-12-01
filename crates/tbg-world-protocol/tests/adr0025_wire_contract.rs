//! ADR-0025 wire 1.4: each entity row carries its visible action.

mod fixtures;

use tbg_world_protocol::{ServerMsg, WireError, decode_server};

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_6.hex"), name)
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
    // the first unknown code is now 8.
    let mut bytes = fixture("snapshot_min");
    *bytes.last_mut().expect("the row ends with its action") = 8;
    assert_eq!(decode_server(&bytes), Err(WireError::InvalidAction));
}
