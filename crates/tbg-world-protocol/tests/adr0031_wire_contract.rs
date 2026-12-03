//! Wire 1.12: the recipient's private stable ledger carries each mount's own experience (ADR-0031).
use tbg_world_protocol::{
    MAX_CONTROL_FRAME, MAX_STABLE_ROWS, MountExperience, ServerMsg, StableView, WireError,
    decode_server, encode_server,
};

mod fixtures;

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_12.hex"), name)
}

fn ledger(rows: &[(u16, u32)]) -> ServerMsg {
    ServerMsg::Stable(StableView {
        mounts: rows
            .iter()
            .map(|&(mount_ref, experience)| MountExperience {
                mount_ref,
                experience,
            })
            .collect(),
    })
}

#[test]
fn adr0031_an_empty_and_a_two_mount_ledger_match_their_pinned_frames() {
    for (name, message) in [
        ("stable_min", ledger(&[])),
        ("stable_pair", ledger(&[(2, 120), (11, 45)])),
    ] {
        let bytes = fixture(name);
        assert_eq!(encode_server(&message), Ok(bytes.clone()), "{name}");
        assert_eq!(decode_server(&bytes), Ok(message), "{name}");
    }
}

#[test]
fn adr0031_the_largest_ledger_fits_a_control_frame_and_one_more_mount_is_refused() {
    let mut rows: Vec<(u16, u32)> = (0..MAX_STABLE_ROWS as u16)
        .map(|index| (u16::MAX - (MAX_STABLE_ROWS as u16 - 1) + index, u32::MAX))
        .collect();
    let message = ledger(&rows);
    let bytes = encode_server(&message).unwrap();
    assert!(bytes.len() < MAX_CONTROL_FRAME);
    assert_eq!(decode_server(&bytes), Ok(message));

    rows.insert(0, (1, 1));
    assert_eq!(encode_server(&ledger(&rows)), Err(WireError::InvalidCount));
    let mut crowded = fixture("stable_min");
    crowded[8] = MAX_STABLE_ROWS as u8 + 1;
    assert_eq!(decode_server(&crowded), Err(WireError::InvalidCount));
}

#[test]
fn adr0031_one_ledger_has_one_encoding() {
    assert_eq!(
        encode_server(&ledger(&[(11, 45), (2, 120)])),
        Err(WireError::InvalidOrdinal),
        "mounts ascend by public ordinal"
    );
    assert_eq!(
        encode_server(&ledger(&[(2, 120), (2, 45)])),
        Err(WireError::InvalidOrdinal),
        "a mount appears once"
    );
    assert_eq!(
        encode_server(&ledger(&[(0, 120)])),
        Err(WireError::InvalidOrdinal),
        "ordinal zero names no definition"
    );
    assert_eq!(
        encode_server(&ledger(&[(2, 0)])),
        Err(WireError::NonCanonical),
        "a mount that earned nothing is left out"
    );
    // The same rules hold for bytes that did not come from this encoder.
    let mut zero = fixture("stable_pair");
    zero[10] = 0;
    assert_eq!(decode_server(&zero), Err(WireError::NonCanonical));
    let mut trailing = fixture("stable_pair");
    trailing.push(0);
    assert_eq!(decode_server(&trailing), Err(WireError::TrailingBytes));
}

#[test]
fn adr0031_a_1_11_peer_is_refused_by_version() {
    let mut previous = fixture("stable_min");
    previous[5] = 11;
    assert_eq!(decode_server(&previous), Err(WireError::Version));
    let mut welcome = fixture("welcome_min");
    welcome[5] = 11;
    assert_eq!(decode_server(&welcome), Err(WireError::Version));
}
