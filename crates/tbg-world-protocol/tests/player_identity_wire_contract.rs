//! Wire 1.25: the opt-in public player identities at their exact octets, bounded and ordered.

mod fixtures;

use tbg_world_protocol::{
    HEADER_LEN, MAGIC, MAX_PLAYER_IDENTITIES, PLAYER_IDENTITY_QUERY, PlayerIdentities,
    PlayerIdentityRow, ServerMsg, VERSION_MAJOR, VERSION_MINOR, WireError, decode_server,
    encode_server,
};

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_32.hex"), name)
}

fn row(entity_id: u64, generation: u64, name: &str, id: &str) -> PlayerIdentityRow {
    PlayerIdentityRow {
        entity_id,
        generation,
        display_name: name.into(),
        player_id: id.into(),
    }
}

fn view() -> ServerMsg {
    ServerMsg::PlayerIdentities(PlayerIdentities {
        epoch: 3,
        rows: vec![
            row(7, 1, "João da Mata", "joao-da-mata"),
            row(300, 2, "Iara", "iara"),
        ],
    })
}

#[test]
fn identities_are_written_at_their_canonical_octets() {
    assert!(VERSION_MINOR >= 25, "player identities exist from 1.25 on");
    assert_eq!(
        encode_server(&view()).unwrap(),
        fixture("player_identities")
    );
    assert_eq!(PLAYER_IDENTITY_QUERY, "player_identity=1");
}

#[test]
fn identities_decode_to_the_same_view() {
    assert_eq!(decode_server(&fixture("player_identities")), Ok(view()));
}

#[test]
fn identities_with_trailing_octets_are_refused() {
    let mut frame = fixture("player_identities");
    frame.push(0);
    assert!(decode_server(&frame).is_err());
}

#[test]
fn identities_must_name_ascending_entities() {
    let unordered = ServerMsg::PlayerIdentities(PlayerIdentities {
        epoch: 3,
        rows: vec![row(9, 1, "Iara", "iara"), row(7, 1, "Jaci", "jaci")],
    });
    assert_eq!(encode_server(&unordered), Err(WireError::UnorderedEntities));
}

#[test]
fn identities_refuse_bad_names_ids_and_counts() {
    let bad = |rows| {
        encode_server(&ServerMsg::PlayerIdentities(PlayerIdentities {
            epoch: 3,
            rows,
        }))
    };
    assert!(bad(vec![row(7, 1, "J", "jaci")]).is_err(), "name too short");
    assert!(
        bad(vec![row(7, 1, "Jaci", "Jaci")]).is_err(),
        "ID is lowercase"
    );
    assert!(bad(vec![row(7, 1, "Jaci", "ja")]).is_err(), "ID too short");
    assert!(
        bad(vec![row(0, 1, "Jaci", "jaci")]).is_err(),
        "entity is nonzero"
    );
    let crowd = (1..=MAX_PLAYER_IDENTITIES as u64 + 1)
        .map(|entity| row(entity, 1, "Jaci", "jaci"))
        .collect();
    assert_eq!(bad(crowd), Err(WireError::InvalidCount));
}

#[test]
fn identities_are_a_server_frame_with_the_header_of_the_current_minor() {
    let frame = encode_server(&view()).unwrap();
    assert_eq!(frame[..4], MAGIC);
    assert_eq!(frame[4], VERSION_MAJOR);
    assert_eq!(frame[5], VERSION_MINOR);
    assert_eq!(frame[6], 0x97);
    assert!(frame.len() > HEADER_LEN);
}
