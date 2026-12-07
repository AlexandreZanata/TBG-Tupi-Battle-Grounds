//! ECO06 wire 1.19 (ADR-0041): the private life view and the wanted board fit one frame at
//! their largest; recoveries, consumptions and loot claims name a revision; a row's standing
//! carries reputation and notoriety consistently and nothing else; the board never carries a
//! position.
use tbg_world_protocol::*;

fn goods() -> Vec<LootGood> {
    (0..MAX_LOOT_GOODS)
        .map(|_| LootGood {
            item_id: "h".repeat(63),
            qty: u16::MAX,
        })
        .collect()
}

fn largest_life_view() -> LifeView {
    LifeView {
        epoch: u64::MAX,
        revision: i64::MAX as u64,
        result: LifeResult::Applied,
        human_hp: u16::MAX,
        human_max: u16::MAX,
        life: u32::MAX,
        active_mount: u64::MAX,
        mounts: (1..=MAX_STABLE_ROWS as u64)
            .map(|n| MountLife {
                instance: u64::MAX - n,
                mount_ref: u16::MAX,
                hp: 0,
                max_hp: u16::MAX,
                incapacitated: true,
                recover_in_s: u16::MAX,
            })
            .collect(),
        human_ready_s: u16::MAX,
        mount_ready_s: u16::MAX,
        protected_s: u16::MAX,
        record: Record {
            reputation: 4,
            notoriety: 4,
            remaining_s: u32::MAX,
            combat_s: u8::MAX,
            illegal_kills: u32::MAX,
            justice_kills: u32::MAX,
            pvp_deaths: u32::MAX,
        },
        loot: (1..=MAX_LOOT_OFFERS as u64)
            .map(|loot| LootOffer {
                loot,
                expires_in_s: 30,
                goods: goods(),
            })
            .collect(),
        death: Some(DeathSummary {
            life: u32::MAX,
            by: "n".repeat(MAX_WANTED_NAME),
            lost: goods(),
        }),
    }
}

#[test]
fn eco06_largest_life_view_and_wanted_board_round_trip_within_one_frame() {
    let message = ServerMsg::Life(largest_life_view());
    let bytes = encode_server(&message).unwrap();
    assert!(bytes.len() <= MAX_SERVER_FRAME);
    assert_eq!(decode_server(&bytes), Ok(message));

    let board = ServerMsg::Wanted(WantedView {
        epoch: 1,
        page: 254,
        pages: 255,
        rows: (0..MAX_WANTED_ROWS)
            .map(|_| WantedRow {
                name: "w".repeat(MAX_WANTED_NAME),
                notoriety: 4,
                remaining_s: u32::MAX,
                last_region: u16::MAX,
                illegal_kills: u32::MAX,
                online: true,
            })
            .collect(),
    });
    let bytes = encode_server(&board).unwrap();
    assert!(bytes.len() <= MAX_CONTROL_FRAME, "a board page is small");
    assert_eq!(decode_server(&bytes), Ok(board));
}

#[test]
fn eco06_life_view_rejects_impossible_health_and_records() {
    let mut view = largest_life_view();
    view.mounts[0].hp = 1;
    assert!(
        encode_server(&ServerMsg::Life(view)).is_err(),
        "a fallen dinosaur has no health"
    );
    let mut view = largest_life_view();
    view.record.reputation = 1;
    assert!(
        encode_server(&ServerMsg::Life(view)).is_err(),
        "only bandits have notoriety"
    );
    let mut view = largest_life_view();
    view.human_hp = 2;
    view.human_max = 1;
    assert!(encode_server(&ServerMsg::Life(view)).is_err());
}

#[test]
fn eco06_life_requests_name_a_revision() {
    let intent = |revision, action| {
        ClientMsg::Intent(Intent {
            client_seq: 1,
            region_epoch: 1,
            kind: IntentKind::Life { revision, action },
        })
    };
    for action in [
        LifeAction::Inspect,
        LifeAction::RecoverMount { mount: u64::MAX },
        LifeAction::Consume {
            slot: u8::MAX,
            mount: u64::MAX,
        },
        LifeAction::ClaimLoot { loot: u64::MAX },
        LifeAction::Wanted { page: u8::MAX },
    ] {
        let message = intent(i64::MAX as u64, action);
        let bytes = encode_client(&message).unwrap();
        assert!(bytes.len() <= MAX_CLIENT_FRAME);
        assert_eq!(decode_client(&bytes), Ok(message));
    }
    assert!(encode_client(&intent(0, LifeAction::RecoverMount { mount: 3 })).is_err());
    assert!(encode_client(&intent(1, LifeAction::RecoverMount { mount: 0 })).is_err());
    assert!(encode_client(&intent(0, LifeAction::Consume { slot: 0, mount: 0 })).is_err());
    assert!(encode_client(&intent(1, LifeAction::ClaimLoot { loot: 0 })).is_err());
    assert!(encode_client(&intent(0, LifeAction::Inspect)).is_ok());
}

#[test]
fn eco06_row_standing_is_reputation_notoriety_and_the_initiator_tag() {
    let bandit = encode_standing_status(4, 4).unwrap() | STANDING_INITIATOR;
    assert_eq!(decode_standing_status(bandit), Some((4, 4)));
    assert_ne!(bandit & STANDING_INITIATOR, 0);
    let snapshot = |standing: u8| {
        ServerMsg::Snapshot(Snapshot {
            region_epoch: 1,
            view_seq: 1,
            server_tick: 1,
            last_applied_move_seq: 0,
            last_resolved_client_seq: 0,
            self_attack_ready_tick: 0,
            self_experience: 0,
            self_stamina: 0,
            rows: vec![EntityRow {
                entity_id: 1,
                entity_generation: 1,
                content_ref: 1,
                x_cm: 0,
                z_cm: 0,
                facing: 0,
                hp: 1,
                max_hp: 1,
                life: EntityLife::Live,
                action: 0,
                weapon_id: 0,
                action_seq: 0,
                rider: None,
                pvp_flags: 0,
                appearance: 0,
                level: 0,
                standing,
            }],
        })
    };
    // ADR-0063 (wire 1.31): bits 0..=4 carry compact status 0..=7, bit 5 initiator,
    // bits 6..=7 carry 2-bit mount cargo visual tier (0..=3, ADR-0057).
    for valid in [
        STANDING_CITIZEN,
        STANDING_VIGILANTE,
        STANDING_OUTSIDER,
        STANDING_OUTSIDER | STANDING_INITIATOR,
        STANDING_FUGITIVE,
        bandit,
        1 << 6,
        bandit | (3 << 6),
    ] {
        let bytes = encode_server(&snapshot(valid)).unwrap();
        assert_eq!(decode_server(&bytes), Ok(snapshot(valid)));
    }
    for invalid in [8, 9, 15, 31, 8 | STANDING_INITIATOR, 31 | (3 << 6)] {
        assert!(encode_server(&snapshot(invalid)).is_err(), "{invalid:#b}");
    }
}
