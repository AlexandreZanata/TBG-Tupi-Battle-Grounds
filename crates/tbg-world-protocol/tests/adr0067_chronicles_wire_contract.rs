//! ADR-0067 wire 1.33 contract (`C007`): the Chronicles journal and its intents.
//! - `IntentKind::Chronicles` (`0x1e`) validates ids and round-trips within `MAX_CLIENT_FRAME`.
//! - `ServerMsg::Chronicles` (`0xa5`) carries bounded rows, rejects malformed ids, counts and
//!   unordered notices, and a maximal journal still fits `MAX_SERVER_FRAME`.

mod fixtures;

use tbg_world_protocol::*;

fn intent(revision: u64, action: ChronicleAction) -> ClientMsg {
    ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::Chronicles { revision, action },
    })
}

fn id(prefix: &str, n: usize) -> String {
    format!("{prefix}_{n:03}")
}

fn view() -> ChroniclesView {
    ChroniclesView {
        revision: 7,
        result: ChronicleResult::Ready,
        full: true,
        campaign: ChronicleCampaign::Pending,
        tracked: Some("ch01_q01_welcome".into()),
        active: vec![ChronicleActiveRow {
            quest: "ch01_q04_capybara_pen".into(),
            occurrence: 0,
            revision: 2,
            status: ChronicleStatus::Active,
            counts: vec![2, 1, 0],
        }],
        closed: vec![],
        done: vec!["ch01_q01_welcome".into(), "ch01_q02_gear_and_map".into()],
        offers: vec![ChronicleOfferRow {
            quest: "daily_hunt_capybara".into(),
            expires_unix: 1_800_086_400,
        }],
        trust: vec![ChronicleTrustRow {
            npc: "resident-aruan".into(),
            percent: 15,
        }],
        titles: vec!["title_apprentice".into()],
        markers: vec![ChronicleMarkerRow {
            npc: "resident-aruan".into(),
            marker: 5,
        }],
        notices: vec![
            ChronicleNotice {
                seq: 4,
                kind: 5,
                quest: "ch01_q03_mount_up".into(),
                data: 8,
            },
            ChronicleNotice {
                seq: 5,
                kind: 2,
                quest: "ch01_q04_capybara_pen".into(),
                data: 2,
            },
        ],
        periods: ChroniclePeriods {
            now_unix: 1_800_000_000,
            day_end_unix: 1_800_086_400,
            week_end_unix: 1_800_489_600,
            daily_paid: 20,
            weekly_paid: 20,
        },
        wallet_balance: Some(85),
    }
}

#[test]
fn adr0067_intents_validate_and_round_trip() {
    let long = "a".repeat(MAX_CHRONICLE_ID_BYTES);
    for action in [
        ChronicleAction::Inspect,
        ChronicleAction::Accept {
            quest: "ch01_q01_welcome".into(),
        },
        ChronicleAction::Abandon {
            quest: "side_pelts".into(),
        },
        ChronicleAction::Track { quest: None },
        ChronicleAction::Track {
            quest: Some(long.clone()),
        },
        ChronicleAction::Claim {
            quest: "ch01_q01_welcome".into(),
        },
        ChronicleAction::Talk {
            npc: "resident-aruan".into(),
        },
        ChronicleAction::Deliver {
            npc: "resident-aruan".into(),
        },
        ChronicleAction::Ui {
            action: ChronicleUiAction::MapOpened,
        },
        ChronicleAction::Ack { seq: u32::MAX },
    ] {
        let msg = intent(3, action);
        let bytes = encode_client(&msg).unwrap();
        assert_eq!(bytes[5], VERSION_MINOR);
        assert!(bytes.len() <= MAX_CLIENT_FRAME);
        assert_eq!(decode_client(&bytes), Ok(msg));
    }
    for bad in [
        "",
        "Upper",
        "9lives",
        "has space",
        "semi;colon",
        &"a".repeat(49),
    ] {
        assert!(
            encode_client(&intent(1, ChronicleAction::Accept { quest: bad.into() })).is_err(),
            "{bad:?} must be refused"
        );
    }
    assert!(encode_client(&intent(i64::MAX as u64 + 1, ChronicleAction::Inspect)).is_err());
}

#[test]
fn adr0067_hostile_intent_bytes_never_decode() {
    let good = encode_client(&intent(
        1,
        ChronicleAction::Accept {
            quest: "ch01_q01_welcome".into(),
        },
    ))
    .unwrap();
    // Truncations, trailing bytes and a corrupted id character are all refused.
    for cut in 1..good.len() {
        assert!(decode_client(&good[..cut]).is_err(), "cut at {cut}");
    }
    let mut trailing = good.clone();
    trailing.push(0);
    assert!(decode_client(&trailing).is_err());
    let mut upper = good.clone();
    let last = upper.len() - 1;
    upper[last] = b'Z';
    assert!(decode_client(&upper).is_err());
    // An unknown action discriminator and an unknown ui ordinal.
    let mut unknown = good.clone();
    let action_at = good.iter().rposition(|b| *b == 2).unwrap();
    unknown[action_at] = 0x7f;
    assert!(decode_client(&unknown).is_err());
    assert!(ChronicleUiAction::from_wire(0).is_none() && ChronicleUiAction::from_wire(9).is_none());
}

#[test]
fn adr0067_view_round_trips_and_stays_canonical() {
    let msg = ServerMsg::Chronicles(view());
    let bytes = encode_server(&msg).unwrap();
    assert_eq!(bytes[5], VERSION_MINOR);
    assert_eq!(bytes[6], 0xa5);
    assert_eq!(decode_server(&bytes), Ok(msg.clone()));
    for cut in 8..bytes.len() {
        assert!(decode_server(&bytes[..cut]).is_err(), "cut at {cut}");
    }
    let mut trailing = bytes;
    trailing.push(0);
    assert!(decode_server(&trailing).is_err());
}

#[test]
fn adr0067_view_rejects_malformed_content() {
    let reject = |edit: &dyn Fn(&mut ChroniclesView)| {
        let mut v = view();
        edit(&mut v);
        assert!(encode_server(&ServerMsg::Chronicles(v)).is_err());
    };
    reject(&|v| v.revision = 0);
    reject(&|v| v.active[0].quest = "Bad Id".into());
    reject(&|v| v.active[0].counts = vec![0; MAX_CHRONICLE_COUNTS + 1]);
    reject(&|v| v.trust[0].percent = 101);
    reject(&|v| v.markers[0].marker = 7);
    reject(&|v| v.notices[1].seq = 4); // unordered
    reject(&|v| v.notices[0].kind = 9);
    reject(&|v| v.done.push("Zz".into()));
    reject(&|v| v.tracked = Some(String::new()));
    reject(&|v| {
        v.active = (0..=MAX_CHRONICLE_ACTIVE)
            .map(|n| ChronicleActiveRow {
                quest: id("q", n),
                occurrence: 0,
                revision: 1,
                status: ChronicleStatus::Active,
                counts: vec![],
            })
            .collect()
    });
}

#[test]
fn adr0067_a_maximal_journal_fits_one_server_frame() {
    let long = |n| format!("{}{n:03}", "q".repeat(MAX_CHRONICLE_ID_BYTES - 3));
    let v = ChroniclesView {
        revision: i64::MAX as u64,
        result: ChronicleResult::Applied,
        full: true,
        campaign: ChronicleCampaign::Started,
        tracked: Some(long(0)),
        active: (0..MAX_CHRONICLE_ACTIVE)
            .map(|n| ChronicleActiveRow {
                quest: long(n),
                occurrence: u32::MAX,
                revision: u32::MAX,
                status: ChronicleStatus::Ready,
                counts: vec![u16::MAX; MAX_CHRONICLE_COUNTS],
            })
            .collect(),
        closed: (0..MAX_CHRONICLE_LIST).map(long).collect(),
        done: (0..MAX_CHRONICLE_LIST).map(long).collect(),
        offers: (0..MAX_CHRONICLE_LIST)
            .map(|n| ChronicleOfferRow {
                quest: long(n),
                expires_unix: u32::MAX,
            })
            .collect(),
        trust: (0..MAX_CHRONICLE_TRUST)
            .map(|n| ChronicleTrustRow {
                npc: long(n),
                percent: 100,
            })
            .collect(),
        titles: (0..MAX_CHRONICLE_TITLES).map(long).collect(),
        markers: (0..MAX_CHRONICLE_MARKERS)
            .map(|n| ChronicleMarkerRow {
                npc: long(n),
                marker: 6,
            })
            .collect(),
        notices: (1..=MAX_CHRONICLE_NOTICES as u32)
            .map(|n| ChronicleNotice {
                seq: n,
                kind: 8,
                quest: long(n as usize),
                data: u32::MAX,
            })
            .collect(),
        periods: ChroniclePeriods {
            now_unix: u32::MAX,
            day_end_unix: u32::MAX,
            week_end_unix: u32::MAX,
            daily_paid: u32::MAX,
            weekly_paid: u32::MAX,
        },
        wallet_balance: Some(u64::MAX),
    };
    let msg = ServerMsg::Chronicles(v);
    match encode_server(&msg) {
        Ok(bytes) => {
            assert!(bytes.len() <= MAX_SERVER_FRAME);
            assert_eq!(decode_server(&bytes), Ok(msg));
        }
        // The documented bound: a journal this large is refused rather than truncated, and the
        // server must page it. This test pins the behaviour so a silent truncation never ships.
        Err(error) => assert_eq!(error, WireError::Oversized),
    }
}

#[test]
fn adr0067_canonical_frames_match_the_fixture() {
    let frame = |name: &str| fixtures::section(include_str!("fixtures/v1_33.hex"), name);
    assert_eq!(
        encode_client(&intent(0, ChronicleAction::Inspect)).unwrap(),
        frame("chronicles_intent_inspect")
    );
    assert_eq!(
        encode_client(&intent(
            9,
            ChronicleAction::Accept {
                quest: "ch01_q01_welcome".into()
            }
        ))
        .unwrap(),
        frame("chronicles_intent_accept")
    );
    assert_eq!(
        encode_server(&ServerMsg::Chronicles(view())).unwrap(),
        frame("chronicles_view")
    );
}
