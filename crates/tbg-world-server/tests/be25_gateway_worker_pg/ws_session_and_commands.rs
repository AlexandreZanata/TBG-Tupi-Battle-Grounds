//! Live WebSocket -> Gateway -> UDS -> Worker A -> PostgreSQL session, takeover, fencing, and metrics tests.

use std::time::Duration;

use tbg_world_backend::accounts::AuthConfig;
use tbg_world_backend::gateway::UdsWorkerFrame;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::protocol::{
    DOMAIN_PROTOCOL_VERSION, DomainCommand, DomainEnvelope, Secret, encode_envelope,
};
use tbg_world_backend::rolling_deploy::WorkerSlot;
use tbg_world_backend::runtime_wire::gateway::{GatewayConfig, start_gateway, worker_uds_path};
use tbg_world_backend::runtime_wire::worker::{WorkerConfig, start_worker};
use tbg_world_backend::runtime_wire::{WorkerUdsReply, WorkerUdsRequest, uds_rpc};

use crate::{
    content_backend_dir, http_get, prepare_fixture_db, unique_uds_dir, ws_connect, ws_rpc,
};

#[tokio::test]
async fn gateway_worker_auth_takeover_fencing_and_metrics_end_to_end() {
    let (_migrator_dsn, runtime_dsn) = prepare_fixture_db().await;

    let uds_dir = unique_uds_dir("ws-e2e");
    let worker_a = start_worker(WorkerConfig {
        slot: WorkerSlot::A,
        uds_path: worker_uds_path(&uds_dir, WorkerSlot::A),
        admin_listen: "127.0.0.1:0".parse().unwrap(),
        content_dir: content_backend_dir(),
        world_id: 1,
        db_dsn: runtime_dsn.clone(),
        auth_config: AuthConfig::fast_test(),
        admin_state_operators: Vec::new(),
    })
    .await
    .expect("start worker A");

    let gateway = start_gateway(GatewayConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        metrics_listen: "127.0.0.1:0".parse().unwrap(),
        uds_dir: uds_dir.clone(),
        world_id: 1,
        db_dsn: runtime_dsn.clone(),
        default_region: "capital".into(),
    })
    .await
    .expect("start gateway");

    // 1. Unauthenticated socket is rejected on non-auth commands (`BE24` §2.1).
    let mut ws1 = ws_connect(gateway.listen_addr).await;
    let unauth = ws_rpc(
        &mut ws1,
        0,
        DomainCommand::CreateCharacter {
            display_name: "Ghost".into(),
        },
    )
    .await;
    assert!(!unauth.ok, "unauthenticated CreateCharacter must fail");
    assert_eq!(unauth.code, "UNAUTHORIZED");

    // 2. Register + Login (Argon2id off-lock) + CreateCharacter + QuestAccept + PartyCreate.
    let reg = ws_rpc(
        &mut ws1,
        0,
        DomainCommand::RegisterAccount {
            username: "tupi_ws_hero".into(),
            email: Some("hero@example.test".into()),
            password: Secret("StrongPass#2026!".into()),
        },
    )
    .await;
    assert!(reg.ok, "register failed: {reg:?}");

    let login1 = ws_rpc(
        &mut ws1,
        0,
        DomainCommand::Login {
            username: "tupi_ws_hero".into(),
            password: Secret("StrongPass#2026!".into()),
        },
    )
    .await;
    assert!(login1.ok, "login1 failed: {login1:?}");
    let l1_json: serde_json::Value = serde_json::from_str(&login1.payload_json).unwrap();
    let gen1 = l1_json["session_generation"].as_u64().unwrap();
    assert!(gen1 >= 1);

    let create_char = ws_rpc(
        &mut ws1,
        gen1,
        DomainCommand::CreateCharacter {
            display_name: "JaciRanger".into(),
        },
    )
    .await;
    assert!(create_char.ok, "create_char failed: {create_char:?}");
    let char_json: serde_json::Value = serde_json::from_str(&create_char.payload_json).unwrap();
    let char_id = char_json["character_id"].as_u64().unwrap();
    assert!(char_id >= 1);

    let party = ws_rpc(&mut ws1, gen1, DomainCommand::PartyCreate).await;
    assert!(party.ok, "party_create failed: {party:?}");

    // 3. Session takeover: ws2 logs into same account (gen 2), superseding ws1 (`BE002`).
    let mut ws2 = ws_connect(gateway.listen_addr).await;
    let login2 = ws_rpc(
        &mut ws2,
        0,
        DomainCommand::Login {
            username: "tupi_ws_hero".into(),
            password: Secret("StrongPass#2026!".into()),
        },
    )
    .await;
    assert!(login2.ok, "login2 failed: {login2:?}");
    let l2_json: serde_json::Value = serde_json::from_str(&login2.payload_json).unwrap();
    let gen2 = l2_json["session_generation"].as_u64().unwrap();
    assert_eq!(gen2, gen1 + 1);

    let superseded = ws_rpc(&mut ws1, gen1, DomainCommand::PartyCreate).await;
    assert!(!superseded.ok);
    assert_eq!(superseded.code, "SESSION_SUPERSEDED");

    // ws2 can select the same character and keep playing cleanly.
    let sel = ws_rpc(
        &mut ws2,
        gen2,
        DomainCommand::SelectCharacter {
            character_id: char_id,
        },
    )
    .await;
    assert!(sel.ok, "select character failed: {sel:?}");
    let quest2 = ws_rpc(
        &mut ws2,
        gen2,
        DomainCommand::QuestAccept {
            quest_id: "quest_first_hunt".into(),
        },
    )
    .await;
    assert!(quest2.ok, "ws2 quest_accept failed: {quest2:?}");

    // 4. Stale owner_generation sent directly to Worker A over UDS is refused (`BE020`).
    let stale_env = encode_envelope(&DomainEnvelope {
        protocol_version: DOMAIN_PROTOCOL_VERSION,
        session_generation: gen2,
        operation_id: Uuid128::random_v4().unwrap(),
        command: DomainCommand::PartyCreate,
    })
    .unwrap();
    let stale_reply: WorkerUdsReply = uds_rpc(
        &worker_a.uds_path,
        &WorkerUdsRequest::Domain {
            frame: UdsWorkerFrame {
                region_id: "capital".into(),
                owner_generation: 99,
                account_id: l2_json["account_id"].as_u64().unwrap(),
                session_generation: gen2,
                payload: stale_env,
            },
            access_token: Some(l2_json["access_token"].as_str().unwrap().into()),
            active_character_id: Some(char_id),
            client_ip: "127.0.0.1".into(),
        },
    )
    .await
    .expect("stale uds rpc");
    match stale_reply {
        WorkerUdsReply::Domain(r) => {
            assert!(!r.reply.ok);
            assert_eq!(r.reply.code, "RETRY_HANDOFF");
        }
        _ => panic!("expected domain reply"),
    }

    // 5. Wait ~160 ms so 20 Hz tick loop executes >= 2 ticks, then verify live Worker & Gateway metrics.
    tokio::time::sleep(Duration::from_millis(160)).await;
    let (status, metrics) = http_get(worker_a.admin_addr, "/metrics").await;
    assert_eq!(status, 200);
    assert!(
        metrics.contains("tbg_ticks_total "),
        "missing tbg_ticks_total: {metrics}"
    );
    assert!(
        metrics.contains("tbg_db_pool_in_use "),
        "missing tbg_db_pool_in_use: {metrics}"
    );
    assert!(
        metrics.contains("tbg_db_pool_wait_us_p99 "),
        "missing tbg_db_pool_wait_us_p99: {metrics}"
    );
    assert!(
        metrics.contains("tbg_argon2_queue_wait_us_p99 "),
        "missing tbg_argon2_queue_wait_us_p99: {metrics}"
    );
    let ticks_line = metrics
        .lines()
        .find(|l| l.starts_with("tbg_ticks_total "))
        .unwrap();
    let ticks_val: u64 = ticks_line
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        ticks_val >= 2,
        "expected real 20 Hz ticks >= 2, got {ticks_val}"
    );

    let (gw_ready_code, gw_ready_body) = http_get(gateway.metrics_addr, "/health/ready").await;
    assert_eq!(gw_ready_code, 200);
    assert!(gw_ready_body.contains("\"ready\":true"));

    gateway.shutdown().await;
    worker_a.shutdown().await;
    let _ = std::fs::remove_dir_all(&uds_dir);
}
