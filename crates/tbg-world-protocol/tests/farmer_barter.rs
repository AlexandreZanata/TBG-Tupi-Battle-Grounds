//! Farm intentions and private material receipts preserve bounded C007 and C016 fields.
use tbg_world_protocol::*;
#[test]
fn c007_c016_farmer_service_messages_bound_role_and_quantity() {
    let intent = ClientMsg::Intent(Intent {
        client_seq: 2,
        region_epoch: 1,
        kind: IntentKind::Farm {
            farmer: 3,
            operation: 1,
            revision: 42,
        },
    });
    assert_eq!(
        decode_client(&encode_client(&intent).unwrap()).unwrap(),
        intent
    );
    let notice = FarmNotice {
        farmer: 3,
        result: 1,
        revision: 43,
        bag: [6, 7, 3],
        stock: [3, 2, 48],
    };
    let msg = ServerMsg::FarmNotice(notice);
    assert_eq!(decode_server(&encode_server(&msg).unwrap()).unwrap(), msg);
    assert!(
        encode_server(&ServerMsg::FarmNotice(FarmNotice {
            stock: [1000, 0, 0],
            ..notice
        }))
        .is_err()
    );
    assert!(
        encode_client(&ClientMsg::Intent(Intent {
            client_seq: 2,
            region_epoch: 1,
            kind: IntentKind::Farm {
                farmer: 4,
                operation: 1,
                revision: 0
            }
        }))
        .is_err()
    );
}
