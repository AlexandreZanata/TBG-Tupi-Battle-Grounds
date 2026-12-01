//! Live `/health/ready` 200/503 transitions and migrator-only content publish/rollback tests (`BE25` F6).

use std::path::Path;
use std::sync::atomic::Ordering;

use tbg_world_backend::accounts::AuthConfig;
use tbg_world_backend::content_ops::{publish_content_migrator, rollback_content_migrator};
use tbg_world_backend::ids::{hex_encode, sha256_bytes};
use tbg_world_backend::rolling_deploy::WorkerSlot;
use tbg_world_backend::runtime_wire::worker::{WorkerConfig, start_worker};

use crate::{
    assets_registry_path, connect_pg, content_backend_dir, http_request, prepare_fixture_db,
    unique_temp_dir,
};

fn copy_dir_recursive(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let target = dst.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir_recursive(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn bump_bundle_revision(bundle_dir: &Path, new_revision: u32) {
    let manifest_path = bundle_dir.join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest["revision"] = serde_json::json!(new_revision);
    // Recompute file digests to keep manifest valid.
    if let Some(files) = manifest["files"].as_object_mut() {
        for (rel, digest_val) in files.iter_mut() {
            let bytes = std::fs::read(bundle_dir.join(rel)).unwrap();
            *digest_val = serde_json::json!(hex_encode(&sha256_bytes(&bytes)));
        }
    }
    std::fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
}

#[tokio::test]
async fn live_readiness_and_migrator_content_publish_rollback() {
    let (migrator_dsn, runtime_dsn) = prepare_fixture_db().await;
    let mut mig_pg = connect_pg(&migrator_dsn).await;
    let rt_pg = connect_pg(&runtime_dsn).await;

    // 1. Runtime role is refused INSERT on content_revisions (Decision 5: migrator-only).
    let rt_err = rt_pg
        .execute(
            "INSERT INTO tbg_origins.content_revisions (revision, bundle_sha256, status, actor_id)
             VALUES (99, decode(repeat('aa', 32), 'hex'), 'Staged', 'rogue_worker')",
            &[],
        )
        .await
        .expect_err("tbg_origins_runtime must NOT write content_revisions");
    assert!(
        rt_err
            .as_db_error()
            .is_some_and(|e| e.message().contains("permission denied")),
        "unexpected runtime INSERT error: {rt_err:?}"
    );

    // Clean any prior content_revisions rows for repeatable test state.
    mig_pg
        .execute("DELETE FROM tbg_origins.content_revisions", &[])
        .await
        .unwrap();

    // 2. Start live Worker A at revision 1.
    let dir = unique_temp_dir("content-ops");
    let worker_uds = dir.join("worker-a.sock");
    let worker = start_worker(WorkerConfig {
        slot: WorkerSlot::A,
        uds_path: worker_uds.clone(),
        admin_listen: "127.0.0.1:0".parse().unwrap(),
        content_dir: content_backend_dir(),
        world_id: 1,
        db_dsn: runtime_dsn.clone(),
        auth_config: AuthConfig::fast_test(),
        admin_state_operators: Vec::new(),
    })
    .await
    .expect("start worker");

    // /health/ready -> 200 with content_revision = 1.
    let (code, body) = http_request(worker.admin_addr, "GET", "/health/ready", None, None).await;
    assert_eq!(code, 200);
    let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(parsed["ready"], true);
    assert_eq!(parsed["content_revision"], 1);

    // 3. Publish revision 1 baseline (no worker reload needed since worker booted on rev 1), then publish rev 2!
    let pub1 = publish_content_migrator(
        &mut mig_pg,
        &content_backend_dir(),
        &assets_registry_path(),
        "admin_cli",
        "record initial baseline revision 1",
        &[],
    )
    .await
    .expect("publish rev 1");
    assert_eq!(pub1.active_revision, 1);

    let rev2_dir = dir.join("content-rev2");
    copy_dir_recursive(&content_backend_dir(), &rev2_dir);
    bump_bundle_revision(&rev2_dir, 2);

    let pub2 = publish_content_migrator(
        &mut mig_pg,
        &rev2_dir,
        &assets_registry_path(),
        "admin_cli",
        "publish validated revision 2",
        std::slice::from_ref(&worker_uds),
    )
    .await
    .expect("publish rev 2");
    assert_eq!(pub2.previous_revision, Some(1));
    assert_eq!(pub2.active_revision, 2);
    assert_eq!(pub2.worker_notifications.len(), 1);
    assert!(
        pub2.worker_notifications[0].1,
        "worker reload ack failed: {:?}",
        pub2.worker_notifications
    );

    // Verify Worker /health/ready now reports content_revision = 2!
    let (code, body) = http_request(worker.admin_addr, "GET", "/health/ready", None, None).await;
    assert_eq!(code, 200);
    let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(parsed["content_revision"], 2);

    // 4. Rollback to revision 1 via migrator + notify worker over UDS!
    let rb = rollback_content_migrator(
        &mut mig_pg,
        1,
        "admin_cli",
        "rollback to baseline rev 1",
        std::slice::from_ref(&worker_uds),
    )
    .await
    .expect("rollback to rev 1");
    assert_eq!(rb.previous_revision, Some(2));
    assert_eq!(rb.active_revision, 1);
    assert!(
        rb.worker_notifications[0].1,
        "worker rollback ack failed: {:?}",
        rb.worker_notifications
    );

    let (code, body) = http_request(worker.admin_addr, "GET", "/health/ready", None, None).await;
    assert_eq!(code, 200);
    let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(parsed["content_revision"], 1);

    // 5. Flip shutting_down -> /health/ready MUST return 503 ("shutting_down")!
    worker
        .runtime_metrics
        .shutting_down
        .store(true, Ordering::Release);
    let (code, body) = http_request(worker.admin_addr, "GET", "/health/ready", None, None).await;
    assert_eq!(code, 503);
    let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(parsed["ready"], false);
    assert_eq!(parsed["detail"], "shutting_down");

    worker.shutdown().await;
    let _ = std::fs::remove_dir_all(&dir);
}
