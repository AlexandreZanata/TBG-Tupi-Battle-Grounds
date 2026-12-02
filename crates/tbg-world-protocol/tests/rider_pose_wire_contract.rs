//! Proposed ORIGIN-RIDER-ARC: only visible snapshot-local targets travel to observers.

mod fixtures;
use tbg_world_protocol::*;

#[test]
fn selecting_and_clearing_aim_have_canonical_v18_frames() {
    for (section, target) in [("aim_select", Some((2, 3))), ("aim_clear", None)] {
        let bytes = fixtures::section(include_str!("fixtures/v1_8.hex"), section);
        let message = ClientMsg::Intent(Intent {
            client_seq: 1,
            region_epoch: 1,
            kind: IntentKind::Aim { target },
        });
        assert_eq!(encode_client(&message), Ok(bytes.clone()));
        assert_eq!(decode_client(&bytes), Ok(message));
    }
    let err = encode_client(&ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::Aim {
            target: Some((0, 1)),
        },
    }));
    assert_eq!(err, Err(WireError::InvalidIdentity));
}

#[test]
fn dismount_reports_the_reserved_ground_and_rejects_invalid_row_references() {
    let bytes = fixtures::section(include_str!("fixtures/v1_8.hex"), "combat_view");
    let ServerMsg::Snapshot(mut snapshot) = decode_server(&bytes).unwrap() else {
        panic!("snapshot")
    };
    snapshot.rows[0].action = 5;
    snapshot.rows[0].rider = Some(RiderPose {
        aim_row: 2,
        parked_row: 0,
        ticks_left: 11,
        landing_delta_cm: Some((-85, 20)),
    });
    let message = ServerMsg::Snapshot(snapshot.clone());
    assert_eq!(
        decode_server(&encode_server(&message).unwrap()),
        Ok(message)
    );
    snapshot.rows[0].rider.as_mut().unwrap().aim_row = 4;
    assert_eq!(
        encode_server(&ServerMsg::Snapshot(snapshot)),
        Err(WireError::InvalidAction)
    );
}
