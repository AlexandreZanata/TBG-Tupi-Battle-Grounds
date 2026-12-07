//! ADR-0063 wire 1.31 contract (`C007`):
//! - `Welcome` carries the 5 server-defined sRGB nameplate colors (`NameplatePalette`).
//! - `EntityRow.standing` packs all 8 `(Reputation, notoriety)` states in bits 0..=4 without
//!   disturbing bit 5 (`STANDING_INITIATOR`) or bits 6..=7 (`STANDING_CARGO_SHIFT`) and rejects
//!   reserved codes `8..=31`.
//! - `Record.reputation` accepts `0..=4` and enforces Bandit-only notoriety.
//! - `WantedView` lists both Fugitives (`notoriety = 0`) and Bandits (`notoriety = 1..=4`).

mod fixtures;

use tbg_world_core::Reputation;
use tbg_world_protocol::*;

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_31.hex"), name)
}

#[test]
fn adr0063_welcome_carries_server_defined_nameplate_palette() {
    let custom: NameplatePalette = [
        [140, 209, 133],
        [92, 200, 255],
        [245, 179, 76],
        [242, 116, 53],
        [242, 82, 68],
    ];
    let message = ServerMsg::Welcome(Welcome {
        session_generation: 7,
        world_id: 1,
        character_id: 42,
        wallet_balance: 500,
        wallet_revision: 3,
        nameplate_colors: custom,
    });
    let bytes = encode_server(&message).unwrap();
    assert_eq!(bytes[5], VERSION_MINOR);
    assert_eq!(decode_server(&bytes), Ok(message));

    let golden = fixture("welcome_min");
    let decoded = decode_server(&golden).unwrap();
    let ServerMsg::Welcome(welcome) = decoded else {
        panic!("expected Welcome");
    };
    assert_eq!(welcome.nameplate_colors, Reputation::DEFAULT_NAMEPLATE_RGB);
}

#[test]
fn adr0063_standing_status_encoding_round_trips_all_eight_states_and_rejects_reserved() {
    let expected = [
        (0u8, 0u8, 0u8),
        (1, 0, 1),
        (2, 0, 2),
        (3, 0, 3),
        (4, 1, 4),
        (4, 2, 5),
        (4, 3, 6),
        (4, 4, 7),
    ];
    for (rep, not, code) in expected {
        assert_eq!(encode_standing_status(rep, not), Some(code));
        for initiator in [0u8, STANDING_INITIATOR] {
            for cargo in 0u8..=3 {
                let byte = code | initiator | (cargo << STANDING_CARGO_SHIFT);
                assert_eq!(decode_standing_status(byte), Some((rep, not)));
                assert_eq!((byte & STANDING_CARGO_MASK) >> STANDING_CARGO_SHIFT, cargo);
            }
        }
    }
    for reserved in 8u8..=31 {
        assert_eq!(decode_standing_status(reserved), None);
        assert_eq!(decode_standing_status(reserved | STANDING_INITIATOR), None);
    }
    // Non-bandits cannot carry notoriety; Bandits require 1..=4.
    assert_eq!(encode_standing_status(0, 1), None);
    assert_eq!(encode_standing_status(1, 1), None);
    assert_eq!(encode_standing_status(3, 1), None);
    assert_eq!(encode_standing_status(4, 0), None);
    assert_eq!(encode_standing_status(4, 5), None);
    assert_eq!(encode_standing_status(5, 0), None);
}

#[test]
fn adr0063_life_record_and_wanted_view_accept_fugitives_and_vigilantes() {
    let life = |reputation: u8, notoriety: u8| {
        ServerMsg::Life(LifeView {
            epoch: 1,
            revision: 1,
            result: LifeResult::Ready,
            human_hp: 120,
            human_max: 120,
            life: 1,
            active_mount: 0,
            mounts: Vec::new(),
            human_ready_s: 0,
            mount_ready_s: 0,
            protected_s: 0,
            record: Record {
                reputation,
                notoriety,
                remaining_s: if reputation == 0 { 0 } else { 600 },
                ..Record::default()
            },
            loot: Vec::new(),
            death: None,
        })
    };
    for (rep, not) in [(0, 0), (1, 0), (2, 0), (3, 0), (4, 1), (4, 4)] {
        let msg = life(rep, not);
        let bytes = encode_server(&msg).unwrap();
        assert_eq!(decode_server(&bytes), Ok(msg));
    }
    for (rep, not) in [(1, 1), (2, 1), (3, 1), (5, 0), (4, 5)] {
        assert!(encode_server(&life(rep, not)).is_err());
    }

    let wanted = ServerMsg::Wanted(WantedView {
        epoch: 1,
        page: 0,
        pages: 1,
        rows: vec![
            WantedRow {
                name: "ForagidoUm".to_owned(),
                notoriety: 0,
                remaining_s: 1200,
                last_region: 2,
                illegal_kills: 1,
                online: true,
            },
            WantedRow {
                name: "BandidoDois".to_owned(),
                notoriety: 2,
                remaining_s: 2700,
                last_region: 2,
                illegal_kills: 3,
                online: false,
            },
        ],
    });
    let bytes = encode_server(&wanted).unwrap();
    assert_eq!(decode_server(&bytes), Ok(wanted));
}
