//! Exact wire-contract tests for per-individual cosmetic mount customization (`ADR-0055`, wire 1.27).

use tbg_world_protocol::{
    ClientMsg, HEADER_LEN, Intent, IntentKind, MountAction, MountCustomizationView, MountIntent,
    MountResult, MountSkinOption, MountStyle, MountStyleRow, MountStyles, ServerMsg, VERSION_MINOR,
    WireError, decode_client, decode_server, encode_client, encode_server,
};

fn uuidv7() -> [u8; 16] {
    let mut id = [0x22; 16];
    id[6] = 0x71;
    id[8] = 0x92;
    id
}

#[test]
fn adr0055_mount_customize_intent_round_trips_and_enforces_bounds() {
    assert!(
        VERSION_MINOR >= 27,
        "mount customization exists from 1.27 on"
    );
    let browse = ClientMsg::Intent(Intent {
        client_seq: 5,
        region_epoch: 1,
        kind: IntentKind::MountCustomize(MountIntent {
            mount_instance_id: 42,
            action: MountAction::Browse,
            revision: 0,
            operation: [0; 16],
        }),
    });
    let encoded = encode_client(&browse).unwrap();
    assert_eq!(
        &encoded[..HEADER_LEN],
        &[b'T', b'B', b'G', b'O', 1, VERSION_MINOR, 0x02, 0]
    );
    assert_eq!(decode_client(&encoded).unwrap(), browse);

    let apply = ClientMsg::Intent(Intent {
        client_seq: 6,
        region_epoch: 1,
        kind: IntentKind::MountCustomize(MountIntent {
            mount_instance_id: 42,
            action: MountAction::ApplySkin(1),
            revision: 1,
            operation: uuidv7(),
        }),
    });
    let encoded = encode_client(&apply).unwrap();
    assert_eq!(decode_client(&encoded).unwrap(), apply);

    // Zero instance_id is rejected.
    let zero_mount = ClientMsg::Intent(Intent {
        client_seq: 7,
        region_epoch: 1,
        kind: IntentKind::MountCustomize(MountIntent {
            mount_instance_id: 0,
            action: MountAction::Browse,
            revision: 0,
            operation: [0; 16],
        }),
    });
    assert_eq!(encode_client(&zero_mount), Err(WireError::InvalidIdentity));

    // Non-UUIDv7 operation on a mutation is rejected.
    let bad_op = ClientMsg::Intent(Intent {
        client_seq: 8,
        region_epoch: 1,
        kind: IntentKind::MountCustomize(MountIntent {
            mount_instance_id: 42,
            action: MountAction::ApplySaddleSkin(3),
            revision: 1,
            operation: [0x11; 16],
        }),
    });
    assert_eq!(encode_client(&bad_op), Err(WireError::InvalidIdentity));

    // UnlockSkin(0) is rejected.
    let bad_unlock = ClientMsg::Intent(Intent {
        client_seq: 9,
        region_epoch: 1,
        kind: IntentKind::MountCustomize(MountIntent {
            mount_instance_id: 42,
            action: MountAction::UnlockSkin(0),
            revision: 1,
            operation: uuidv7(),
        }),
    });
    assert_eq!(encode_client(&bad_unlock), Err(WireError::InvalidOrdinal));
}

#[test]
fn adr0055_mount_customization_view_and_public_styles_round_trip() {
    let view = ServerMsg::MountCustomization(MountCustomizationView {
        client_seq: 12,
        mount_instance_id: 42,
        status: MountResult::Applied,
        style: MountStyle {
            skin: 1,
            saddle_skin: 3,
            revision: 2,
        },
        skins: vec![
            MountSkinOption {
                definition: 1,
                unlocked: true,
                has_token: false,
            },
            MountSkinOption {
                definition: 3,
                unlocked: true,
                has_token: true,
            },
        ],
    });
    let bytes = encode_server(&view).unwrap();
    assert_eq!(
        &bytes[..HEADER_LEN],
        &[b'T', b'B', b'G', b'O', 1, VERSION_MINOR, 0x99, 0]
    );
    assert_eq!(decode_server(&bytes).unwrap(), view);

    let styles = ServerMsg::MountStyles(MountStyles {
        region_epoch: 3,
        rows: vec![
            MountStyleRow {
                entity_id: 10,
                entity_generation: 1,
                skin: 1,
                saddle_skin: 3,
            },
            MountStyleRow {
                entity_id: 14,
                entity_generation: 2,
                skin: 0,
                saddle_skin: 0,
            },
        ],
    });
    let bytes = encode_server(&styles).unwrap();
    assert_eq!(
        &bytes[..HEADER_LEN],
        &[b'T', b'B', b'G', b'O', 1, VERSION_MINOR, 0x9a, 0]
    );
    assert_eq!(decode_server(&bytes).unwrap(), styles);

    // Unordered style rows are rejected.
    let unordered = ServerMsg::MountStyles(MountStyles {
        region_epoch: 3,
        rows: vec![
            MountStyleRow {
                entity_id: 20,
                entity_generation: 1,
                skin: 1,
                saddle_skin: 0,
            },
            MountStyleRow {
                entity_id: 10,
                entity_generation: 1,
                skin: 2,
                saddle_skin: 0,
            },
        ],
    });
    assert_eq!(encode_server(&unordered), Err(WireError::UnorderedEntities));
}
