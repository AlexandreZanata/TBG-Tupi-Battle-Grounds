//! Golden hex wire tests for domain protocol v2, v1 refusal, and zero-leakage replies (`BE018`, `BE25` F2).

use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::{Uuid128, hex_decode, hex_encode};
use tbg_world_backend::protocol::{
    DOMAIN_PROTOCOL_VERSION, DomainCommand, DomainEnvelope, DomainReply, Secret, decode_envelope,
    decode_reply, encode_envelope, encode_reply,
};

const GOLDEN_FIXTURES: &str = include_str!("../fixtures/domain_v2.hex");

fn op(n: u128) -> Uuid128 {
    Uuid128::from_u128(0x0195_0000_0000_7000_8000_0000_0000_0000 | n)
}

fn canonical_v2_cases() -> Vec<(&'static str, DomainEnvelope)> {
    vec![
        (
            "trade_add_stack",
            DomainEnvelope {
                protocol_version: DOMAIN_PROTOCOL_VERSION,
                session_generation: 7,
                operation_id: op(1),
                command: DomainCommand::TradeAddStack {
                    trade_id: Uuid128::from_u128(0x1111_2222_3333_4444_5555_6666_7777_8888),
                    item_id: "healing_herb".into(),
                    qty: 3,
                },
            },
        ),
        (
            "storage_deposit_instance",
            DomainEnvelope {
                protocol_version: DOMAIN_PROTOCOL_VERSION,
                session_generation: 7,
                operation_id: op(2),
                command: DomainCommand::StorageDepositInstance {
                    instance_id: Uuid128::from_u128(0xaaaa_bbbb_cccc_dddd_eeee_ffff_0000_1111),
                },
            },
        ),
        (
            "storage_withdraw_instance",
            DomainEnvelope {
                protocol_version: DOMAIN_PROTOCOL_VERSION,
                session_generation: 7,
                operation_id: op(3),
                command: DomainCommand::StorageWithdrawInstance {
                    instance_id: Uuid128::from_u128(0xaaaa_bbbb_cccc_dddd_eeee_ffff_0000_1111),
                },
            },
        ),
        (
            "claim_pending_reward",
            DomainEnvelope {
                protocol_version: DOMAIN_PROTOCOL_VERSION,
                session_generation: 7,
                operation_id: op(4),
                command: DomainCommand::ClaimPendingReward {
                    reward_id: Uuid128::from_u128(0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10),
                },
            },
        ),
        (
            "start_password_recovery",
            DomainEnvelope {
                protocol_version: DOMAIN_PROTOCOL_VERSION,
                session_generation: 0,
                operation_id: op(5),
                command: DomainCommand::StartPasswordRecovery {
                    username: "tupi_scout".into(),
                },
            },
        ),
        (
            "complete_password_recovery",
            DomainEnvelope {
                protocol_version: DOMAIN_PROTOCOL_VERSION,
                session_generation: 0,
                operation_id: op(6),
                command: DomainCommand::CompletePasswordRecovery {
                    recovery_token: Secret("rec_tok_0123456789abcdef".into()),
                    new_password: Secret("NewStrongPass!2026".into()),
                },
            },
        ),
        (
            "claim_preview_character",
            DomainEnvelope {
                protocol_version: DOMAIN_PROTOCOL_VERSION,
                session_generation: 3,
                operation_id: op(7),
                command: DomainCommand::ClaimPreviewCharacter {
                    dev_credential: Secret("00112233445566778899aabbccddeeff".into()),
                },
            },
        ),
    ]
}

#[test]
fn domain_protocol_v2_matches_golden_hex_fixtures_and_rejects_v1() {
    assert_eq!(DOMAIN_PROTOCOL_VERSION, 2);

    let mut expected_map = std::collections::BTreeMap::new();
    for line in GOLDEN_FIXTURES.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (name, hex) = trimmed
            .split_once('=')
            .expect("golden fixture line must be name=hex");
        expected_map.insert(name.trim(), hex.trim());
    }

    let cases = canonical_v2_cases();
    assert_eq!(expected_map.len(), cases.len() + 1);

    for (name, env) in &cases {
        let encoded = encode_envelope(env).unwrap();
        let actual_hex = hex_encode(&encoded);
        let expected_hex = *expected_map
            .get(name)
            .unwrap_or_else(|| panic!("missing golden hex fixture for {name}"));
        assert_eq!(
            actual_hex, expected_hex,
            "wire format drift for v2 command {name}"
        );
        let raw = hex_decode(expected_hex).unwrap();
        assert_eq!(decode_envelope(&raw).unwrap(), *env);
    }

    let reply = DomainReply::ok(op(1), &serde_json::json!({ "ok": true }));
    let reply_hex = hex_encode(&encode_reply(&reply).unwrap());
    assert_eq!(reply_hex, expected_map["reply_ok"]);
    assert_eq!(
        decode_reply(&hex_decode(expected_map["reply_ok"]).unwrap()).unwrap(),
        reply
    );

    // Explicit v1 frame rejection (even when the payload after the version uses v1 layout).
    let mut v1_frame = encode_envelope(&cases[0].1).unwrap();
    v1_frame[0] = 0x01; // postcard varint for protocol_version = 1
    let err = decode_envelope(&v1_frame).unwrap_err();
    assert!(
        matches!(&err, BackendError::Protocol(msg) if msg.contains("version 1") && msg.contains("expected 2")),
        "v1 envelope must be refused with explicit version mismatch error, got: {err:?}"
    );

    let mut v1_reply = encode_reply(&reply).unwrap();
    v1_reply[0] = 0x01;
    let reply_err = decode_reply(&v1_reply).unwrap_err();
    assert!(
        matches!(&reply_err, BackendError::Protocol(msg) if msg.contains("got 1") && msg.contains("expected 2")),
        "v1 reply must be refused with explicit version mismatch error, got: {reply_err:?}"
    );
}

#[test]
fn domain_reply_sanitizes_internal_errors_without_leakage() {
    let db_err = BackendError::DatabaseUnavailable(
        "postgresql://tbg_origins_runtime:secret@127.0.0.1:5432/tbg_origins failed".into(),
    );
    let reply = DomainReply::from_error(op(10), &db_err);
    assert_eq!(reply.protocol_version, DOMAIN_PROTOCOL_VERSION);
    assert!(!reply.ok);
    assert_eq!(reply.code, "SERVICE_UNAVAILABLE");
    assert!(!reply.payload_json.contains("secret"));
    assert!(!reply.payload_json.contains("postgresql://"));

    let susp = BackendError::AccountSuspended("internal moderator note: suspected botnet".into());
    let susp_reply = DomainReply::from_error(op(11), &susp);
    assert_eq!(susp_reply.code, "ACCOUNT_SUSPENDED");
    assert!(!susp_reply.payload_json.contains("moderator"));

    let stale = BackendError::StaleOwnerGeneration {
        expected: 9,
        provided: 8,
    };
    let stale_reply = DomainReply::from_error(op(12), &stale);
    assert_eq!(stale_reply.code, "RETRY_HANDOFF");

    let secret_cmd = DomainCommand::ClaimPreviewCharacter {
        dev_credential: Secret("super-secret-dev-token".into()),
    };
    assert!(!format!("{secret_cmd:?}").contains("super-secret-dev-token"));
}
