//! Verify bounded C007 v1.13 customization intentions and public updates.

use tbg_world_protocol::{
    ClientMsg, Intent, IntentKind, MAX_CONTROL_FRAME, MAX_STYLE_ROWS, MountAction, MountIntent,
    MountStyle, MountStyleRow, MountStyles, ServerMsg, WireError, decode_client, decode_server,
    encode_client, encode_server,
};

#[test]
fn c007_customization_requires_a_canonical_operation() {
    let command = |action, revision, operation| {
        ClientMsg::Intent(Intent {
            client_seq: 1,
            region_epoch: 1,
            kind: IntentKind::Customize(MountIntent {
                mount_ref: 2,
                action,
                revision,
                operation,
            }),
        })
    };
    let mut nonce = [0; 16];
    nonce[6] = 0x70;
    nonce[8] = 0x80;
    let valid = command(MountAction::ApplySkin(1), 10, nonce);
    let bytes = encode_client(&valid).unwrap();
    assert_eq!(decode_client(&bytes), Ok(valid));
    assert_eq!(bytes[5], 13);
    assert_eq!(
        encode_client(&command(MountAction::ApplySkin(1), 10, [0; 16])),
        Err(WireError::InvalidIdentity)
    );
    assert_eq!(
        encode_client(&command(MountAction::Browse, 10, nonce)),
        Err(WireError::NonCanonical)
    );
}

#[test]
fn c007_style_deltas_bound_their_rows_and_have_one_order() {
    let row = |id| MountStyleRow {
        entity_id: id,
        entity_generation: 1,
        style: MountStyle {
            skin: 1,
            saddle: 4,
            revision: 2,
            ..MountStyle::default()
        },
    };
    let delta = |rows| {
        ServerMsg::MountStyles(MountStyles {
            region_epoch: 1,
            rows,
        })
    };
    let last = MAX_STYLE_ROWS as u64;
    let full = delta((1..=last).map(row).collect());
    let bytes = encode_server(&full).unwrap();
    assert!(bytes.len() < MAX_CONTROL_FRAME);
    assert_eq!(decode_server(&bytes), Ok(full));
    assert_eq!(
        encode_server(&delta((1..=last + 1).map(row).collect())),
        Err(WireError::InvalidCount)
    );
    assert_eq!(
        encode_server(&delta(vec![row(2), row(1)])),
        Err(WireError::UnorderedEntities)
    );
}
