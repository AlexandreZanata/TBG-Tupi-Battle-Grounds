//! Real dual-slot Worker A -> Worker B rolling deploy, forward rollback, and crash recovery tests (`BE25` F5).

use std::time::Duration;

use tbg_world_backend::accounts::AuthConfig;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::pg_store::begin_guarded_tx;
use tbg_world_backend::pg_store::fencing::{mark_region_draining, open_deployment_journal};
use tbg_world_backend::protocol::{DomainCommand, Secret};
use tbg_world_backend::rolling_deploy::WorkerSlot;
use tbg_world_backend::runtime_wire::gateway::{GatewayConfig, start_gateway, worker_uds_path};
use tbg_world_backend::runtime_wire::rolling_controller::{
    RollingControllerConfig, recover_rolling_deploy, run_rolling_deploy,
};
use tbg_world_backend::runtime_wire::worker::{WorkerConfig, start_worker};

use crate::{
    connect_pg, content_backend_dir, prepare_fixture_db, unique_uds_dir, ws_connect, ws_rpc,
};

#[tokio::test]
async fn rolling_deploy_a_to_b_forward_rollback_and_crash_recovery() {
    let (_migrator_dsn, runtime_dsn) = prepare_fixture_db().await;

    let uds_dir = unique_uds_dir("rolling");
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

    let worker_b = start_worker(WorkerConfig {
        slot: WorkerSlot::B,
        uds_path: worker_uds_path(&uds_dir, WorkerSlot::B),
        admin_listen: "127.0.0.1:0".parse().unwrap(),
        content_dir: content_backend_dir(),
        world_id: 1,
        db_dsn: runtime_dsn.clone(),
        auth_config: AuthConfig::fast_test(),
        admin_state_operators: Vec::new(),
    })
    .await
    .expect("start worker B standby");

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

    // 1. Register & create character on Worker A before cutover.
    let mut ws = ws_connect(gateway.listen_addr).await;
    assert!(
        ws_rpc(
            &mut ws,
            0,
            DomainCommand::RegisterAccount {
                username: "rolling_hero".into(),
                email: None,
                password: Secret("RollingPass#2026!".into()),
            },
        )
        .await
        .ok
    );
    let login = ws_rpc(
        &mut ws,
        0,
        DomainCommand::Login {
            username: "rolling_hero".into(),
            password: Secret("RollingPass#2026!".into()),
        },
    )
    .await;
    assert!(login.ok);
    let session_gen = serde_json::from_str::<serde_json::Value>(&login.payload_json).unwrap()
        ["session_generation"]
        .as_u64()
        .unwrap();
    let create = ws_rpc(
        &mut ws,
        session_gen,
        DomainCommand::CreateCharacter {
            display_name: "CutoverHero".into(),
        },
    )
    .await;
    assert!(create.ok);
    let cid =
        serde_json::from_str::<serde_json::Value>(&create.payload_json).unwrap()["character_id"]
            .as_u64()
            .unwrap();

    // 2. Execute real rolling deploy Slot A -> Slot B!
    let report_ab = run_rolling_deploy(&RollingControllerConfig {
        db_dsn: runtime_dsn.clone(),
        world_id: 1,
        uds_dir: uds_dir.clone(),
        candidate_admin_addr: worker_b.admin_addr,
        from_slot: WorkerSlot::A,
        to_slot: WorkerSlot::B,
        readiness_timeout: Duration::from_secs(10),
    })
    .await
    .expect("rolling deploy A -> B");
    assert_eq!(report_ab.from_slot, "worker-a");
    assert_eq!(report_ab.to_slot, "worker-b");
    assert!(
        report_ab.regions_handed_off.len() >= 2,
        "expected capital + outer-forest handoff: {report_ab:?}"
    );
    assert!(report_ab.regions_handed_off.iter().all(|(_, g)| *g == 2));

    // Verify PostgreSQL region_ownership, world_checkpoints, and Completed deployment_journal.
    let mut pg = connect_pg(&runtime_dsn).await;
    let owner_rows = pg
        .query(
            "SELECT region_content_id, owner_worker_id, owner_generation, state
             FROM tbg_origins.region_ownership WHERE world_id = 1 ORDER BY region_content_id",
            &[],
        )
        .await
        .unwrap();
    for r in &owner_rows {
        let owner: String = r.get(1);
        let generation: i64 = r.get(2);
        let state: String = r.get(3);
        assert_eq!(owner, "worker-b");
        assert_eq!(generation, 2);
        assert_eq!(state, "Active");
    }
    let ckpt_count: i64 = pg
        .query_one(
            "SELECT COUNT(*) FROM tbg_origins.world_checkpoints WHERE world_id = 1",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert!(
        ckpt_count >= 2,
        "expected checkpoints saved for handed-off regions"
    );

    // Verify client seamlessly keeps executing fenced commands on Worker B at gen 2 without reconnect!
    let party_on_b = ws_rpc(&mut ws, session_gen, DomainCommand::PartyCreate).await;
    assert!(
        party_on_b.ok,
        "fenced PartyCreate on worker B after handoff failed: {party_on_b:?}"
    );
    let sel_b = ws_rpc(
        &mut ws,
        session_gen,
        DomainCommand::SelectCharacter { character_id: cid },
    )
    .await;
    assert!(sel_b.ok, "select character on worker B failed: {sel_b:?}");

    // 3. Forward rollback Slot B -> Slot A: owner_generation strictly advances 2 -> 3 (`BE020`).
    let report_ba = run_rolling_deploy(&RollingControllerConfig {
        db_dsn: runtime_dsn.clone(),
        world_id: 1,
        uds_dir: uds_dir.clone(),
        candidate_admin_addr: worker_a.admin_addr,
        from_slot: WorkerSlot::B,
        to_slot: WorkerSlot::A,
        readiness_timeout: Duration::from_secs(10),
    })
    .await
    .expect("forward rollback B -> A");
    assert!(
        report_ba.regions_handed_off.iter().all(|(_, g)| *g == 3),
        "forward rollback must advance generation to 3: {report_ba:?}"
    );

    // 4. Simulate interrupted deployment mid-handoff (capital DrainingSource at gen 3, outer-forest CutoverCommitted)
    // and verify `recover_rolling_deploy` advances capital strictly forward to gen 4 on Worker A.
    let interrupted_id = Uuid128::random_v4().unwrap();
    {
        let tx = begin_guarded_tx(&mut pg).await.unwrap();
        mark_region_draining(&tx, 1, "capital", WorkerSlot::A.worker_id(), 3)
            .await
            .unwrap();
        let regions_json = serde_json::json!({
            "capital": { "step": "DrainingSource", "drain_generation": 3 },
            "outer-forest": { "step": "CutoverCommitted", "new_generation": 3 }
        });
        open_deployment_journal(
            &tx,
            interrupted_id,
            WorkerSlot::A,
            WorkerSlot::B,
            &regions_json,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }
    let rec = recover_rolling_deploy(&runtime_dsn, 1, &uds_dir)
        .await
        .expect("recover rolling deploy")
        .expect("expected open deployment recovered");
    assert_eq!(rec.action, "recover");
    assert_eq!(rec.regions_handed_off, vec![("capital".to_string(), 4)]);

    let cap_row = pg
        .query_one(
            "SELECT owner_worker_id, owner_generation, state
             FROM tbg_origins.region_ownership
             WHERE world_id = 1 AND region_content_id = 'capital'",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(cap_row.get::<_, String>(0), "worker-a");
    assert_eq!(cap_row.get::<_, i64>(1), 4);
    assert_eq!(cap_row.get::<_, String>(2), "Active");

    gateway.shutdown().await;
    worker_b.shutdown().await;
    worker_a.shutdown().await;
    let _ = std::fs::remove_dir_all(&uds_dir);
}
