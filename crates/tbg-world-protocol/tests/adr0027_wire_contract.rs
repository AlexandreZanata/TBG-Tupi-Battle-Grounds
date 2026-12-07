//! ADR-0027 wire 1.5: the Dismount and Mount intentions at their exact
//! octets, rows that show a climb (actions 4 and 5) and parked mounts
//! (life 4), and the first unknown codes after them.

mod fixtures;

use tbg_world_protocol::{
    ClientMsg, EntityLife, Intent, IntentKind, ServerMsg, WireError, decode_client, decode_server,
    encode_client,
};

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_32.hex"), name)
}

#[test]
fn adr0027_ride_intents_round_trip_without_a_payload() {
    for (name, kind) in [
        ("dismount", IntentKind::Dismount),
        ("mount", IntentKind::Mount),
    ] {
        let message = ClientMsg::Intent(Intent {
            client_seq: 1,
            region_epoch: 1,
            kind,
        });
        let bytes = fixture(name);
        assert_eq!(decode_client(&bytes), Ok(message.clone()), "{name}");
        assert_eq!(encode_client(&message).unwrap(), bytes, "{name}");
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert!(
            decode_client(&trailing).is_err(),
            "{name} carries no payload"
        );
    }
    let mut unknown = fixture("mount");
    // 0x06 is ShootTarget (ADR-0028); 0x07/0x08 are SelectWeapon/SelectMount (ADR-0030);
    // 0x09 selects aim and 0x0a selects appearance. 0xff is reserved.
    *unknown.last_mut().unwrap() = 0xff;
    assert_eq!(decode_client(&unknown), Err(WireError::UnknownOpcode));
}

#[test]
fn adr0027_rows_show_climbs_and_parked_mounts() {
    let decode = |life: u8, action: u8| {
        let mut bytes = fixture("snapshot_min");
        // ADR-0035 (1.14) appends the row's level, one more byte at the end.
        // ECO06 (1.19, ADR-0041) appends the row's standing, one more byte at the end.
        let last = bytes.len() - 6;
        bytes[last - 3] = life;
        bytes[last - 2] = action;
        decode_server(&bytes)
    };
    for action in [4, 5] {
        let Ok(ServerMsg::Snapshot(view)) = decode(1, action) else {
            panic!("action {action} decodes");
        };
        assert_eq!(view.rows[0].action, action);
    }
    let Ok(ServerMsg::Snapshot(view)) = decode(4, 0) else {
        panic!("a parked row decodes");
    };
    assert_eq!(view.rows[0].life, EntityLife::Parked);
    assert_eq!(decode(5, 0), Err(WireError::Malformed));
}
