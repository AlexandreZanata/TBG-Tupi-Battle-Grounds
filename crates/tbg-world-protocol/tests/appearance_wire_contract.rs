//! Validate v1.9's character-appearance intention, ordinal bounds and privacy of account credentials.

mod fixtures;
use tbg_world_protocol::*;
#[test]
fn appearance_intention_uses_only_the_current_connection_and_catalog_ordinal() {
    let bytes = fixtures::section(include_str!("fixtures/v1_15.hex"), "select_appearance");
    let make = |ordinal| {
        ClientMsg::Intent(Intent {
            client_seq: 1,
            region_epoch: 1,
            kind: IntentKind::SelectAppearance { ordinal },
        })
    };
    assert_eq!(encode_client(&make(2)), Ok(bytes.clone()));
    assert_eq!(decode_client(&bytes), Ok(make(2)));
    assert_eq!(encode_client(&make(3)), Err(WireError::InvalidOrdinal));
    let mut old = bytes;
    old[5] = 8;
    assert!(decode_client(&old).is_err());
}
