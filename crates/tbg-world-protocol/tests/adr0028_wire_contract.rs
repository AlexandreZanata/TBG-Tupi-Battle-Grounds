//! ADR-0028 wire 1.6: the ShootTarget intention at its exact octets,
//! rows that show shooting (6) and reloading (7), and the first unknown codes.

mod fixtures;

use tbg_world_protocol::{
    ClientMsg, Intent, IntentKind, MAX_ACTION, ServerMsg, WireError, decode_client, decode_server,
    encode_client,
};

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_21.hex"), name)
}

#[test]
fn adr0028_shoot_target_round_trips_and_rejects_zero_identities() {
    let message = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::ShootTarget {
            entity_id: 2,
            entity_generation: 1,
        },
    });
    let bytes = fixture("shoot_target");
    assert_eq!(decode_client(&bytes), Ok(message.clone()));
    assert_eq!(encode_client(&message).unwrap(), bytes);

    for (entity_id, entity_generation) in [(0, 1), (2, 0)] {
        let invalid = ClientMsg::Intent(Intent {
            client_seq: 1,
            region_epoch: 1,
            kind: IntentKind::ShootTarget {
                entity_id,
                entity_generation,
            },
        });
        assert_eq!(encode_client(&invalid), Err(WireError::InvalidIdentity));
    }
}

#[test]
fn adr0028_rows_show_shoot_and_reload_actions() {
    let decode = |action: u8| {
        let mut bytes = fixture("snapshot_min");
        // ADR-0035 (1.14) appends the row's level, one more byte at the end.
        // ECO06 (1.19, ADR-0041) appends the row's standing, one more byte at the end.
        let action_offset = bytes.len() - 8;
        bytes[action_offset] = action;
        decode_server(&bytes)
    };
    for action in [6, 7, 8, 9] {
        let Ok(ServerMsg::Snapshot(view)) = decode(action) else {
            panic!("action {action} decodes");
        };
        assert_eq!(view.rows[0].action, action);
    }
    // Wire 1.13 made 10-12 the titans' planted attacks; the first unknown code follows them.
    assert_eq!(decode(MAX_ACTION + 1), Err(WireError::InvalidAction));
}
