//! C007 and C017 fixtures for the inherited reliable passage status.

use tbg_world_protocol::{
    HEADER_LEN, MAX_CONTROL_FRAME, ServerMsg, TransferNotice, TransferPhase, WireError,
    decode_client, decode_server, encode_server,
};

fn fixtures() -> impl Iterator<Item = Vec<u8>> {
    include_str!("fixtures/v1_1.hex")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            line.split_ascii_whitespace()
                .map(|byte| u8::from_str_radix(byte, 16).unwrap())
                .collect()
        })
}

fn current_fixtures() -> impl Iterator<Item = Vec<u8>> {
    fixtures().map(|mut frame| {
        assert_eq!(&frame[..HEADER_LEN], b"TBGO\x01\x01\x87\x00");
        frame[5] = tbg_world_protocol::VERSION_MINOR;
        frame
    })
}

fn notice(source_epoch: u64, destination_region_id: u64, phase: TransferPhase) -> ServerMsg {
    ServerMsg::TransferNotice(TransferNotice {
        source_epoch,
        destination_region_id,
        phase,
    })
}

#[test]
fn transfer_notice_keeps_stable_phase_bytes_and_postcard_field_order() {
    // C007-I01/I02 and C017: the server carries one reliable status notice.
    let samples = [
        notice(1, 2, TransferPhase::Pending),
        notice(2, 1, TransferPhase::Rejected),
        notice(1, 2, TransferPhase::Aborted),
        notice(u64::MAX, u64::MAX, TransferPhase::Aborted),
    ];
    let fixtures: Vec<_> = current_fixtures().collect();
    assert_eq!(fixtures.len(), samples.len());
    for (expected, message) in fixtures.into_iter().zip(samples) {
        assert_eq!(
            &expected[..HEADER_LEN],
            &[
                b'T',
                b'B',
                b'G',
                b'O',
                1,
                tbg_world_protocol::VERSION_MINOR,
                0x87,
                0
            ]
        );
        assert_eq!(encode_server(&message), Ok(expected.clone()));
        assert_eq!(decode_server(&expected), Ok(message));
    }
}

#[test]
fn transfer_notice_rejects_wrong_direction_version_invalid_ids_and_reserved_phase() {
    let legacy = fixtures().next().unwrap();
    assert_eq!(decode_server(&legacy), Err(WireError::Version));
    let frame = current_fixtures().next().unwrap();
    assert_eq!(decode_client(&frame), Err(WireError::WrongDirection));
    for (offset, invalid, error) in [
        (4, 2, WireError::Version),
        (5, 0, WireError::Version),
        (5, 1, WireError::Version),
        (6, 0xff, WireError::UnknownOpcode),
        (7, 1, WireError::Flags),
        (HEADER_LEN, 0, WireError::InvalidIdentity),
        (HEADER_LEN + 1, 0, WireError::InvalidIdentity),
        (HEADER_LEN + 2, 0, WireError::UnknownOpcode),
        (HEADER_LEN + 2, 4, WireError::UnknownOpcode),
        (HEADER_LEN + 2, u8::MAX, WireError::UnknownOpcode),
    ] {
        let mut modified = frame.clone();
        modified[offset] = invalid;
        assert_eq!(decode_server(&modified), Err(error), "offset {offset}");
    }
    for (source, destination) in [(0, 2), (1, 0)] {
        assert_eq!(
            encode_server(&notice(source, destination, TransferPhase::Pending)),
            Err(WireError::InvalidIdentity)
        );
    }
}

#[test]
fn transfer_notice_requires_exactly_three_canonical_fields() {
    let mut frame = current_fixtures().next().unwrap();
    for incomplete in HEADER_LEN..frame.len() {
        assert_eq!(
            decode_server(&frame[..incomplete]),
            Err(WireError::Truncated)
        );
    }
    let mut overlong = frame[..HEADER_LEN].to_vec();
    overlong.extend_from_slice(&[0x81, 0x00, 0x02, 0x01]);
    assert!(matches!(
        decode_server(&overlong),
        Err(WireError::NonCanonical | WireError::Malformed)
    ));
    frame.push(0);
    assert_eq!(decode_server(&frame), Err(WireError::TrailingBytes));
    frame.resize(MAX_CONTROL_FRAME + 1, 0);
    assert_eq!(decode_server(&frame), Err(WireError::Oversized));
}
