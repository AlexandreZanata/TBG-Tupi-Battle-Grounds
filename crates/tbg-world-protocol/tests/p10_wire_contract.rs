//! C007, C012 and C016 exact combat and settlement frames for v1.2.

use tbg_world_protocol::{
    EntityLife, EntityRow, HEADER_LEN, MAX_CONTROL_FRAME, RewardCommit, RewardNotice, RewardPhase,
    ServerMsg, Snapshot, Welcome, WireError, decode_client, decode_server, encode_server,
};

mod fixtures;

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_33.hex"), name)
}

fn reward(region_run: [u8; 16], spawn_ordinal: u64, phase: RewardPhase) -> ServerMsg {
    ServerMsg::RewardNotice(RewardNotice {
        region_run,
        spawn_ordinal,
        phase,
    })
}

#[test]
fn combat_snapshot_keeps_cooldown_and_life_fields_at_their_wire_positions() {
    // C007-I01/I02 and C012-I03/I06.
    let snapshot = ServerMsg::Snapshot(Snapshot {
        region_epoch: 7,
        view_seq: 12,
        server_tick: 230,
        last_applied_move_seq: 11,
        last_resolved_client_seq: 12,
        self_attack_ready_tick: 240,
        self_experience: 42,
        self_stamina: 0,
        rows: vec![
            EntityRow {
                entity_id: 1,
                entity_generation: 1,
                content_ref: 2,
                x_cm: 0,
                z_cm: 0,
                facing: 0,
                hp: 30,
                max_hp: 80,
                life: EntityLife::Live,
                action: 1,
                weapon_id: 0,
                action_seq: 0,
                rider: None,
                pvp_flags: 0,
                appearance: 0,
                level: 0,
                standing: 0,
            },
            EntityRow {
                entity_id: 2,
                entity_generation: 1,
                content_ref: 1,
                x_cm: -15,
                z_cm: 40,
                facing: 3,
                hp: 7,
                max_hp: 30,
                life: EntityLife::Returning,
                action: 1,
                weapon_id: 0,
                action_seq: 0,
                rider: None,
                pvp_flags: 0,
                appearance: 0,
                level: 0,
                standing: 0,
            },
            EntityRow {
                entity_id: 3,
                entity_generation: 7,
                content_ref: 2,
                x_cm: 1,
                z_cm: -1,
                facing: 7,
                hp: 0,
                max_hp: 80,
                life: EntityLife::Defeated,
                action: 1,
                weapon_id: 0,
                action_seq: 0,
                rider: None,
                pvp_flags: 0,
                appearance: 0,
                level: 0,
                standing: 0,
            },
        ],
    });
    let exact = fixture("combat_view");
    assert_eq!(
        &exact[..HEADER_LEN],
        &[
            b'T',
            b'B',
            b'G',
            b'O',
            1,
            tbg_world_protocol::VERSION_MINOR,
            0x83,
            0
        ]
    );
    assert_eq!(encode_server(&snapshot), Ok(exact.clone()));
    assert_eq!(decode_server(&exact), Ok(snapshot));
}

#[test]
fn welcome_and_snapshot_reject_impossible_wallet_and_public_health() {
    let bytes = fixture("snapshot_min");
    // ADR-0035 (1.14) appends the row's level after the appearance byte.
    // ECO06 (1.19, ADR-0041) appends the row's standing, one more byte at the end.
    let size = bytes.len() - 5;
    for (offset, invalid, error) in [
        // ADR-0030 (1.7): weapon_id and action_seq follow action at the end of each row.
        (size - 4, 0, WireError::Malformed),
        (size - 4, 5, WireError::Malformed),
        (size - 4, 3, WireError::InvalidHealth),
        (size - 5, 0, WireError::InvalidHealth),
        (size - 6, 0, WireError::InvalidHealth),
        (size - 6, 2, WireError::InvalidHealth),
    ] {
        let mut corrupt = bytes.clone();
        corrupt[offset] = invalid;
        assert_eq!(decode_server(&corrupt), Err(error));
    }
    let ServerMsg::Snapshot(mut snapshot) = decode_server(&bytes).unwrap() else {
        panic!("expected snapshot fixture");
    };
    snapshot.rows[0].max_hp = 10_001;
    assert_eq!(
        encode_server(&ServerMsg::Snapshot(snapshot)),
        Err(WireError::InvalidHealth)
    );

    let mut bytes = fixture("welcome_min");
    let wallet_rev_index = bytes.len() - 16;
    bytes[wallet_rev_index] = 0;
    assert_eq!(decode_server(&bytes), Err(WireError::InvalidEconomy));
    let welcome = ServerMsg::Welcome(Welcome {
        session_generation: 1,
        world_id: 1,
        character_id: 1,
        wallet_balance: (i64::MAX as u64) + 1,
        wallet_revision: 1,
        nameplate_colors: tbg_world_core::Reputation::DEFAULT_NAMEPLATE_RGB,
    });
    assert_eq!(encode_server(&welcome), Err(WireError::InvalidEconomy));
}

#[test]
fn reward_phases_use_exact_identity_and_commit_fields() {
    // C007-I01/I02 and C016-I02: only phase 2 carries a confirmed effect.
    let numbered_run = std::array::from_fn(|i| (i + 1) as u8);
    let mut first_run = [0; 16];
    first_run[15] = 1;
    let maximum = i64::MAX as u64;
    let samples = [
        (
            "reward_pending",
            reward(numbered_run, 1, RewardPhase::Pending),
        ),
        (
            "reward_unavailable",
            reward(numbered_run, 128, RewardPhase::Unavailable),
        ),
        (
            "reward_committed",
            reward(
                first_run,
                1,
                RewardPhase::Committed(RewardCommit {
                    delta: 1,
                    balance_before: 0,
                    balance_after: 1,
                    revision_before: 1,
                    revision_after: 2,
                }),
            ),
        ),
        (
            "reward_largest",
            reward(
                [u8::MAX; 16],
                maximum,
                RewardPhase::Committed(RewardCommit {
                    delta: (1 << 62) - 1,
                    balance_before: 1 << 62,
                    balance_after: maximum,
                    revision_before: maximum - 1,
                    revision_after: maximum,
                }),
            ),
        ),
    ];
    for (name, notice) in samples {
        let exact = fixture(name);
        assert_eq!(
            &exact[..HEADER_LEN],
            &[
                b'T',
                b'B',
                b'G',
                b'O',
                1,
                tbg_world_protocol::VERSION_MINOR,
                0x88,
                0
            ]
        );
        assert_eq!(encode_server(&notice), Ok(exact.clone()));
        assert_eq!(decode_server(&exact), Ok(notice));
    }
}

#[test]
fn reward_rejects_invalid_identity_phase_suffix_and_arithmetic() {
    // C007-I01/I02 and C016-I04/I06: malformed data never claims success.
    const ORDINAL: usize = HEADER_LEN + 16;
    const PHASE: usize = ORDINAL + 1;
    let pending = fixture("reward_pending");
    assert_eq!(decode_client(&pending), Err(WireError::WrongDirection));
    let mut old = pending.clone();
    old[5] = 1;
    assert_eq!(decode_server(&old), Err(WireError::Version));
    for (offset, invalid, reason) in [
        (ORDINAL, 0, WireError::InvalidIdentity),
        (PHASE, 0, WireError::UnknownOpcode),
        (PHASE, 4, WireError::UnknownOpcode),
        (PHASE, 2, WireError::Truncated),
    ] {
        let mut modified = pending.clone();
        modified[offset] = invalid;
        assert_eq!(decode_server(&modified), Err(reason));
    }
    let mut modified = pending.clone();
    modified[HEADER_LEN..ORDINAL].fill(0);
    assert_eq!(decode_server(&modified), Err(WireError::InvalidIdentity));
    let mut modified = pending;
    modified.push(1);
    assert_eq!(decode_server(&modified), Err(WireError::TrailingBytes));
    modified.resize(MAX_CONTROL_FRAME + 1, 0);
    assert_eq!(decode_server(&modified), Err(WireError::Oversized));

    let committed = fixture("reward_committed");
    let receipt = PHASE + 1;
    for (offset, invalid) in [
        (receipt, 0),
        (receipt + 2, 2),
        (receipt + 3, 0),
        (receipt + 4, 3),
    ] {
        let mut modified = committed.clone();
        modified[offset] = invalid;
        assert_eq!(decode_server(&modified), Err(WireError::InvalidEconomy));
    }
    assert_eq!(
        encode_server(&reward(
            [1; 16],
            (i64::MAX as u64) + 1,
            RewardPhase::Pending
        )),
        Err(WireError::InvalidEconomy)
    );
}
