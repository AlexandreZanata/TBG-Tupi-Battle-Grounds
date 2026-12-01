//! Loopback bind guard, token file permissions, RBAC 401/403, transactional audit, and append-only trigger tests.

use tbg_world_backend::accounts::{AccountRole, AuthConfig};
use tbg_world_backend::admin::load_operator_tokens_file;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::pg_store::accounts::{create_character_tx, insert_account};
use tbg_world_backend::pg_store::begin_guarded_tx;
use tbg_world_backend::rolling_deploy::WorkerSlot;
use tbg_world_backend::runtime_wire::bind_loopback_tcp;
use tbg_world_backend::runtime_wire::worker::{WorkerConfig, start_worker};

use crate::{connect_pg, content_backend_dir, http_request, prepare_fixture_db, unique_temp_dir};

#[tokio::test]
async fn non_loopback_bind_and_world_readable_token_file_are_refused() {
    let non_loopback: std::net::SocketAddr = "0.0.0.0:0".parse().unwrap();
    let err = bind_loopback_tcp(non_loopback)
        .await
        .expect_err("0.0.0.0 must be refused for admin/metrics");
    assert!(err.to_string().contains("non-loopback"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = unique_temp_dir("tokens");
        let file = dir.join("admin-tokens.json");
        let mod_tok = "m".repeat(40);
        let admin_tok = "a".repeat(40);
        let json = serde_json::json!([
            { "actor_id": "mod_op", "role": "Moderator", "token": mod_tok },
            { "actor_id": "admin_op", "role": "Admin", "token": admin_tok }
        ]);
        std::fs::write(&file, json.to_string()).unwrap();

        // 0644 (world-readable) MUST be refused.
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(
            load_operator_tokens_file(&file).is_err(),
            "world-readable 0644 token file must be refused"
        );

        // 0640 MUST be accepted.
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).unwrap();
        let loaded = load_operator_tokens_file(&file).expect("0640 token file valid");
        assert_eq!(loaded.len(), 2);

        // Short token (< 32 bytes) or Player role MUST be refused even with 0600.
        let bad_file = dir.join("bad-tokens.json");
        std::fs::write(
            &bad_file,
            r#"[{"actor_id":"p1","role":"Player","token":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]"#,
        )
        .unwrap();
        std::fs::set_permissions(&bad_file, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(load_operator_tokens_file(&bad_file).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[tokio::test]
async fn loopback_admin_rbac_transactional_audit_and_append_only_trigger() {
    let (migrator_dsn, runtime_dsn) = prepare_fixture_db().await;

    // Seed one target account + character in PostgreSQL.
    let mut rt_pg = connect_pg(&runtime_dsn).await;
    let (target_account_id, target_char_id) = {
        let tx = begin_guarded_tx(&mut rt_pg).await.unwrap();
        let aid = insert_account(
            &tx,
            "f6_rbac_target",
            Some("f6@example.test"),
            "$argon2id$v=19$m=19456,t=2,p=1$c2FsdHNhbHQ$aGFzaGhhc2g",
        )
        .await
        .unwrap();
        let cid = create_character_tx(
            &tx,
            1,
            aid,
            "RbacTargetHero",
            "capital",
            "starter-mount",
            "raptor_forest",
            Uuid128::random_v4().unwrap(),
            1_000,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        (aid, cid)
    };

    let dir = unique_temp_dir("rbac");
    let mod_tok = "m".repeat(48);
    let admin_tok = "a".repeat(48);
    let worker = start_worker(WorkerConfig {
        slot: WorkerSlot::A,
        uds_path: dir.join("worker-a.sock"),
        admin_listen: "127.0.0.1:0".parse().unwrap(),
        content_dir: content_backend_dir(),
        world_id: 1,
        db_dsn: runtime_dsn.clone(),
        auth_config: AuthConfig::fast_test(),
        admin_state_operators: vec![
            (mod_tok.clone(), "mod_ana".into(), AccountRole::Moderator),
            (admin_tok.clone(), "admin_bia".into(), AccountRole::Admin),
        ],
    })
    .await
    .expect("start worker");

    // 1. Unauthenticated / bad token -> 401.
    let (code, _) = http_request(worker.admin_addr, "GET", "/admin/audit", None, None).await;
    assert_eq!(code, 401);
    let (code, _) = http_request(
        worker.admin_addr,
        "GET",
        "/admin/audit",
        Some("wrong-token"),
        None,
    )
    .await;
    assert_eq!(code, 401);

    // 2. Moderator allowed on /admin/mute and /admin/suspend, refused 403 on /admin/grant-tokens & /admin/content/*.
    let mute_body = serde_json::json!({
        "account_id": target_account_id,
        "duration_ms": 60_000,
        "reason": "spam in global chat",
        "operation_id": Uuid128::random_v4().unwrap()
    })
    .to_string();
    let (code, body) = http_request(
        worker.admin_addr,
        "POST",
        "/admin/mute",
        Some(&mod_tok),
        Some(&mute_body),
    )
    .await;
    assert_eq!(code, 200, "moderator mute failed: {body}");

    let suspend_body = serde_json::json!({
        "account_id": target_account_id,
        "suspended": true,
        "reason": "abuse investigation",
        "operation_id": Uuid128::random_v4().unwrap()
    })
    .to_string();
    let (code, body) = http_request(
        worker.admin_addr,
        "POST",
        "/admin/suspend",
        Some(&mod_tok),
        Some(&suspend_body),
    )
    .await;
    assert_eq!(code, 200, "moderator suspend failed: {body}");

    let grant_body = serde_json::json!({
        "character_id": target_char_id,
        "amount": 500,
        "reason": "support compensation",
        "operation_id": Uuid128::random_v4().unwrap()
    })
    .to_string();
    let (code, _) = http_request(
        worker.admin_addr,
        "POST",
        "/admin/grant-tokens",
        Some(&mod_tok),
        Some(&grant_body),
    )
    .await;
    assert_eq!(code, 403, "Moderator must get 403 on /admin/grant-tokens");

    let (code, _) = http_request(
        worker.admin_addr,
        "POST",
        "/admin/content/rollback",
        Some(&mod_tok),
        Some("{}"),
    )
    .await;
    assert_eq!(
        code, 403,
        "Moderator must get 403 on /admin/content/rollback"
    );

    // 3. Admin allowed on /admin/grant-tokens -> commits wallet_accounts + admin_audit_logs in PG!
    let (code, body) = http_request(
        worker.admin_addr,
        "POST",
        "/admin/grant-tokens",
        Some(&admin_tok),
        Some(&grant_body),
    )
    .await;
    assert_eq!(code, 200, "admin grant-tokens failed: {body}");
    let available: i64 = rt_pg
        .query_one(
            "SELECT available FROM tbg_origins.wallet_accounts
             WHERE world_id = 1 AND character_id = $1 AND currency_key = 'reward_token'",
            &[&(target_char_id as i64)],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(available, 500);

    // /admin/audit returns the durable PG audit entries.
    let (code, audit_json) = http_request(
        worker.admin_addr,
        "GET",
        "/admin/audit",
        Some(&mod_tok),
        None,
    )
    .await;
    assert_eq!(code, 200);
    assert!(audit_json.contains("mute_account"));
    assert!(audit_json.contains("set_account_suspension"));
    assert!(audit_json.contains("grant_tokens"));

    // 4. Append-only PG trigger refuses UPDATE and DELETE even as migrator role!
    let mig_pg = connect_pg(&migrator_dsn).await;
    let upd_err = mig_pg
        .execute(
            "UPDATE tbg_origins.admin_audit_logs SET reason = 'tampered'",
            &[],
        )
        .await
        .expect_err("UPDATE on admin_audit_logs must be refused by trigger");
    assert!(
        upd_err
            .as_db_error()
            .is_some_and(|e| e.message().contains("append-only")),
        "unexpected UPDATE error: {upd_err:?}"
    );
    let del_err = mig_pg
        .execute("DELETE FROM tbg_origins.admin_audit_logs", &[])
        .await
        .expect_err("DELETE on admin_audit_logs must be refused by trigger");
    assert!(
        del_err
            .as_db_error()
            .is_some_and(|e| e.message().contains("append-only")),
        "unexpected DELETE error: {del_err:?}"
    );

    worker.shutdown().await;
    let _ = std::fs::remove_dir_all(&dir);
}
