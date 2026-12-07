//! ADR-0047 wire 1.20: a custom-look row carries only ordinal 3, and its 48-byte recipe travels
//! once per entity and revision in a bounded appearance notice.

mod fixtures;

use tbg_world_core::{BodyFrame, CharacterAppearance};
use tbg_world_protocol::{
    APPEARANCE_CUSTOM, AppearanceNotice, HEADER_LEN, LOCAL_APPEARANCE_PREFERENCE,
    MAX_CONTROL_FRAME, ServerMsg, VERSION_MINOR, WireError, decode_client, decode_server,
    encode_server,
};

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_30.hex"), name)
}

fn widest() -> CharacterAppearance {
    CharacterAppearance {
        frame: BodyFrame::Feminine,
        preset: 5,
        body: [100; 13],
        face: [100; 18],
        face_shape: 11,
        skin_tone: 15,
        eye_color: 9,
        hair_style: 23,
        hair_color: 11,
        beard_style: 11,
        brow_style: 7,
        wrinkles: 100,
        freckles: 100,
        scar: 12,
        paint: 16,
        tattoo: 12,
    }
}

fn notice(id: u64, generation: u64, revision: u32, recipe: CharacterAppearance) -> ServerMsg {
    ServerMsg::Appearance(AppearanceNotice {
        entity_id: id,
        entity_generation: generation,
        revision,
        recipe: recipe.encode(),
    })
}

#[test]
fn adr0047_appearance_notices_match_exact_fixtures() {
    assert!(VERSION_MINOR >= 20, "appearance notices exist from 1.20 on");
    let samples = [
        (
            "appearance_notice_min",
            notice(1, 1, 1, CharacterAppearance::default()),
            HEADER_LEN + 3 + 48,
        ),
        (
            "appearance_notice_max",
            notice(u64::MAX, u64::MAX, u32::MAX, widest()),
            HEADER_LEN + 25 + 48,
        ),
    ];
    for (name, message, length) in samples {
        let bytes = fixture(name);
        assert_eq!(bytes.len(), length, "{name}");
        assert!(bytes.len() <= MAX_CONTROL_FRAME);
        assert_eq!(
            &bytes[..HEADER_LEN],
            &[b'T', b'B', b'G', b'O', 1, VERSION_MINOR, 0x93, 0]
        );
        assert_eq!(encode_server(&message), Ok(bytes.clone()), "{name}");
        assert_eq!(decode_server(&bytes), Ok(message), "{name}");
        assert_eq!(decode_client(&bytes), Err(WireError::WrongDirection));
    }
}

#[test]
fn adr0047_malformed_appearance_notices_are_refused() {
    let good = fixture("appearance_notice_min");
    // Entity id, generation and revision are one byte each; the recipe starts at offset 11.
    let recipe = HEADER_LEN + 3;
    let edited = |offset: usize, value: u8| {
        let mut bytes = good.clone();
        bytes[offset] = value;
        decode_server(&bytes)
    };
    assert_eq!(edited(HEADER_LEN, 0), Err(WireError::InvalidIdentity));
    assert_eq!(edited(HEADER_LEN + 1, 0), Err(WireError::InvalidIdentity));
    assert_eq!(edited(HEADER_LEN + 2, 0), Err(WireError::InvalidAppearance));
    assert_eq!(edited(recipe, 2), Err(WireError::InvalidAppearance));
    assert_eq!(edited(recipe + 2, 2), Err(WireError::InvalidAppearance));
    assert_eq!(edited(recipe + 47, 1), Err(WireError::InvalidAppearance));
    assert_eq!(edited(5, 19), Err(WireError::Version));
    assert_eq!(
        decode_server(&good[..good.len() - 1]),
        Err(WireError::Truncated)
    );
    let mut trailing = good.clone();
    trailing.push(0);
    assert_eq!(decode_server(&trailing), Err(WireError::TrailingBytes));
    // The sender is held to the same bounds.
    let mut zero_revision = AppearanceNotice {
        entity_id: 1,
        entity_generation: 1,
        revision: 0,
        recipe: CharacterAppearance::default().encode(),
    };
    assert_eq!(
        encode_server(&ServerMsg::Appearance(zero_revision)),
        Err(WireError::InvalidAppearance)
    );
    zero_revision.revision = 1;
    zero_revision.recipe[47] = 9;
    assert_eq!(
        encode_server(&ServerMsg::Appearance(zero_revision)),
        Err(WireError::InvalidAppearance)
    );
    // Catalog identifiers are the receiver's to check against its own catalog limits.
    let unknown_tone = CharacterAppearance {
        skin_tone: 200,
        ..CharacterAppearance::default()
    };
    let bytes = encode_server(&notice(1, 1, 2, unknown_tone)).unwrap();
    assert_eq!(decode_server(&bytes), Ok(notice(1, 1, 2, unknown_tone)));
}

#[test]
fn adr0047_rows_accept_the_custom_ordinal_with_the_local_preference_bit() {
    let base = fixture("snapshot_min");
    // A row ends with its appearance, level and standing bytes.
    let appearance = base.len() - 3;
    assert_eq!(base[appearance], 0);
    for (value, accepted) in [
        (APPEARANCE_CUSTOM, true),
        (APPEARANCE_CUSTOM | LOCAL_APPEARANCE_PREFERENCE, true),
        (APPEARANCE_CUSTOM + 1, false),
        ((APPEARANCE_CUSTOM + 1) | LOCAL_APPEARANCE_PREFERENCE, false),
    ] {
        let mut bytes = base.clone();
        bytes[appearance] = value;
        match decode_server(&bytes) {
            Ok(ServerMsg::Snapshot(view)) => {
                assert!(accepted, "{value:#x}");
                assert_eq!(view.rows[0].appearance, value);
                // The custom ordinal adds no byte to a movement snapshot.
                assert_eq!(encode_server(&ServerMsg::Snapshot(view)), Ok(bytes));
            }
            other => {
                assert!(!accepted, "{value:#x}");
                assert_eq!(other, Err(WireError::InvalidOrdinal));
            }
        }
    }
}
