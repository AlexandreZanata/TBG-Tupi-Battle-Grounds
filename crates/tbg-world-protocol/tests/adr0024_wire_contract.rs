//! ADR-0024 wire 1.3: the analog Steer intention at its exact octets.

mod fixtures;

use tbg_world_protocol::{ClientMsg, Intent, IntentKind, WireError, decode_client, encode_client};

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_30.hex"), name)
}

#[test]
fn adr0024_steer_round_trips_at_the_component_limits() {
    let message = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::Steer {
            dir_x: 127,
            dir_z: -127,
        },
    });
    let bytes = fixture("steer_max");
    assert_eq!(decode_client(&bytes), Ok(message.clone()));
    assert_eq!(encode_client(&message).unwrap(), bytes);
}

#[test]
fn adr0024_steer_rejects_the_asymmetric_minimum() {
    assert_eq!(
        decode_client(&fixture("steer_out_of_range")),
        Err(WireError::InvalidDirection)
    );
    let message = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::Steer {
            dir_x: i8::MIN,
            dir_z: 0,
        },
    });
    assert_eq!(encode_client(&message), Err(WireError::InvalidDirection));
}
