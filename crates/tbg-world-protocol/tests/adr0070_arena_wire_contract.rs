//! ADR-0070 wire 1.34 contract (`C007`): the Ancestral Arena intent and view.
//! - `IntentKind::Arena` (`0x1f`) validates ids, round-trips and matches its exact bytes.
//! - `ServerMsg::Arena` (`0xa6`) carries bounded rows, rejects malformed ids, counts and names,
//!   and a maximal view still fits `MAX_SERVER_FRAME`.

mod fixtures;

use tbg_world_protocol::*;

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_34.hex"), name)
}

fn intent(action: ArenaAction) -> ClientMsg {
    ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::Arena { action },
    })
}

fn fighter(id: u64, knocked: bool) -> ArenaFighterRow {
    ArenaFighterRow {
        character_id: id,
        name: format!("Lutador {id}"),
        knocked,
    }
}

fn view() -> ArenaView {
    ArenaView {
        epoch: 3,
        result: ArenaResult::Applied,
        region_id: 15,
        entrant: true,
        bout: Some((7, 1)),
        cooldown_seconds: 0,
        clearance_seconds: 0,
        invites_off: false,
        free_fighters: 2,
        record: ArenaRecord {
            wins: 4,
            losses: 2,
            draws: 1,
            knockouts: 9,
        },
        incoming: vec![ArenaInviteRow {
            invite: 11,
            character_id: 42,
            name: "Iara".into(),
            group: false,
            seconds_left: 25,
        }],
        outgoing: vec![],
        bouts: vec![ArenaBoutRow {
            bout: 7,
            group: false,
            live: true,
            seconds_left: 170,
            sides: [vec![fighter(5, false)], vec![fighter(6, true)]],
        }],
        duelists: vec![ArenaDuelistRow {
            character_id: 42,
            name: "Iara".into(),
        }],
    }
}

#[test]
fn adr0070_intents_validate_and_round_trip() {
    for action in [
        ArenaAction::Inspect,
        ArenaAction::Enter,
        ArenaAction::Leave,
        ArenaAction::Invite {
            character_id: 42,
            group: true,
        },
        ArenaAction::Accept { invite: 11 },
        ArenaAction::Dismiss { invite: 11 },
        ArenaAction::SetInvites { accepting: false },
    ] {
        let msg = intent(action);
        let bytes = encode_client(&msg).unwrap();
        assert!(bytes.len() <= MAX_CLIENT_FRAME);
        assert_eq!(decode_client(&bytes), Ok(msg));
    }
    for bad in [
        ArenaAction::Invite {
            character_id: 0,
            group: false,
        },
        ArenaAction::Invite {
            character_id: i64::MAX as u64 + 1,
            group: false,
        },
        ArenaAction::Accept { invite: 0 },
        ArenaAction::Dismiss { invite: 0 },
    ] {
        assert!(encode_client(&intent(bad)).is_err(), "{bad:?}");
    }
}

#[test]
fn adr0070_intent_bytes_are_pinned() {
    let invite = intent(ArenaAction::Invite {
        character_id: 42,
        group: false,
    });
    assert_eq!(
        encode_client(&invite).unwrap(),
        fixture("arena_intent_invite")
    );
    assert_eq!(decode_client(&fixture("arena_intent_invite")), Ok(invite));
    let enter = intent(ArenaAction::Enter);
    assert_eq!(
        encode_client(&enter).unwrap(),
        fixture("arena_intent_enter")
    );
}

#[test]
fn adr0070_view_round_trips_and_is_pinned() {
    let msg = ServerMsg::Arena(view());
    let bytes = encode_server(&msg).unwrap();
    assert_eq!(bytes, fixture("arena_view"));
    assert_eq!(bytes[5], VERSION_MINOR);
    assert_eq!(decode_server(&bytes), Ok(msg));
    for cut in 0..bytes.len() {
        assert!(decode_server(&bytes[..cut]).is_err(), "cut at {cut}");
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(decode_server(&trailing).is_err());
}

#[test]
fn adr0070_view_rejects_malformed_rows() {
    let mut cases = Vec::new();
    let mut v = view();
    v.epoch = 0;
    cases.push(v);
    let mut v = view();
    v.region_id = 0;
    cases.push(v);
    let mut v = view();
    v.bout = Some((7, 2));
    cases.push(v);
    let mut v = view();
    v.entrant = false;
    cases.push(v);
    let mut v = view();
    v.incoming[0].character_id = 0;
    cases.push(v);
    let mut v = view();
    v.incoming = vec![v.incoming[0].clone(); MAX_ARENA_INVITES + 1];
    cases.push(v);
    let mut v = view();
    v.bouts[0].sides[1].clear();
    cases.push(v);
    let mut v = view();
    v.duelists[0].name = "x".repeat(MAX_ARENA_NAME_BYTES + 1);
    cases.push(v);
    let mut v = view();
    v.duelists[0].name = "a\u{7}b".into();
    cases.push(v);
    for v in cases {
        assert!(
            encode_server(&ServerMsg::Arena(v.clone())).is_err(),
            "{v:?}"
        );
    }
}

#[test]
fn adr0070_maximal_view_fits_the_server_frame() {
    let name = "ã".repeat(MAX_ARENA_NAME_BYTES / 2);
    let invite = ArenaInviteRow {
        invite: u32::MAX,
        character_id: i64::MAX as u64,
        name: name.clone(),
        group: true,
        seconds_left: u16::MAX,
    };
    let side: Vec<_> = (0..MAX_ARENA_SIDE as u64)
        .map(|i| ArenaFighterRow {
            character_id: i64::MAX as u64 - i,
            name: name.clone(),
            knocked: true,
        })
        .collect();
    let v = ArenaView {
        incoming: vec![invite.clone(); MAX_ARENA_INVITES],
        outgoing: vec![invite; MAX_ARENA_INVITES],
        bouts: (1..=MAX_ARENA_BOUTS as u32)
            .map(|bout| ArenaBoutRow {
                bout,
                group: true,
                live: true,
                seconds_left: u16::MAX,
                sides: [side.clone(), side.clone()],
            })
            .collect(),
        duelists: (1..=MAX_ARENA_DUELISTS as u64)
            .map(|id| ArenaDuelistRow {
                character_id: id,
                name: name.clone(),
            })
            .collect(),
        epoch: u64::MAX,
        ..view()
    };
    let bytes = encode_server(&ServerMsg::Arena(v.clone())).unwrap();
    assert!(bytes.len() <= MAX_SERVER_FRAME, "{} bytes", bytes.len());
    assert_eq!(decode_server(&bytes), Ok(ServerMsg::Arena(v)));
}
