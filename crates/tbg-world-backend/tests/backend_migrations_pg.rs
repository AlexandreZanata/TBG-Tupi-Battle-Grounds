//! Backend migrations (every entry of `BACKEND_MIGRATIONS`) and content-driven region
//! registration on real PostgreSQL (`BE022`, `BE25` F1).
//!
//! Run under `scripts/origins-db-fixture.sh`, which exports the guarded
//! fixture URLs. The scenario verifies:
//! 1. Backend refuses a database without server schema `1..3`.
//! 2. Every registered backend migration applies cleanly on top of the preview schema, in
//!    order, and re-applies as a no-op.
//! 3. The preview migrator still accepts the database the backend extended.
//! 4. `tbg_origins_runtime` obeys least privilege on all `1006` tables (`operation_watermarks`,
//!    `account_recovery_tokens`, `account_mutes`, `item_definitions.bind_policy`).
//! 5. Adding one more content-driven region (`serra-verde`) via JSON + `Database::rebind_catalog`
//!    registers it after the shipped regions with zero Rust changes and unlocks backend region FKs.
//! 6. Recorded migration checksum drift on `1006` is rejected.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};
use tbg_world_backend::{
    error::BackendError,
    ids::{Uuid128, hex_encode, sha256_bytes},
    persistence::{BACKEND_MIGRATIONS, apply_backend_migrations},
};
use tbg_world_server::{
    load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose},
};
use tokio_postgres::{Client, NoTls};

fn fixture_url(var: &str, purpose: DatabasePurpose) -> String {
    let url = env::var(var)
        .unwrap_or_else(|_| panic!("Set {var} (run under scripts/origins-db-fixture.sh)"));
    DatabaseConfig::parse_test(&url, purpose)
        .unwrap_or_else(|_| panic!("Unsafe backend migration fixture database for {var}"));
    url
}

async fn connect(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls)
        .await
        .unwrap_or_else(|_| panic!("fixture connection failed"));
    tokio::spawn(connection);
    client
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let target = dst.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir_recursive(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn build_three_region_catalog(content_root: &Path) -> PathBuf {
    let dir = env::temp_dir().join(format!(
        "tbg-f1-catalog-{}",
        hex_encode(&Uuid128::random_v4().unwrap().0)
    ));
    copy_dir_recursive(content_root, &dir);
    let manifest_raw = fs::read(dir.join("catalog.json")).unwrap();
    let mut manifest: Value = serde_json::from_slice(&manifest_raw).unwrap();
    // The synthetic region takes the next free online id, so shipping a new region (ADR-0070
    // added `ancestral-arena` as 15) never collides with it.
    let next_online_id = fs::read_dir(dir.join("regions"))
        .unwrap()
        .map(|entry| {
            let region: Value =
                serde_json::from_slice(&fs::read(entry.unwrap().path()).unwrap()).unwrap();
            region["online_id"].as_u64().unwrap()
        })
        .max()
        .unwrap()
        + 1;
    let extra_region = json!({
        "schema_version": 1,
        "id": "serra-verde",
        "online_id": next_online_id,
        "bounds": { "min_x_cm": -3000, "min_z_cm": -3000, "max_x_cm": 3000, "max_z_cm": 3000 },
        "default_spawn_pad": "serra-arrival",
        "obstacles": [],
        "spawn_pads": [
            {
                "id": "serra-arrival",
                "role": "arrival",
                "bounds": { "min_x_cm": -200, "min_z_cm": -200, "max_x_cm": 200, "max_z_cm": 200 }
            }
        ],
        "passages": [
            {
                "id": "return-capital",
                "trigger": { "min_x_cm": -2000, "min_z_cm": -200, "max_x_cm": -1600, "max_z_cm": 200 },
                "destination_region": "capital",
                "destination_pad": "capital-arrival"
            }
        ],
        "water": [],
        "species": [],
        "territories": []
    });
    let extra_bytes = serde_json::to_vec_pretty(&extra_region).unwrap();
    let extra_sha = hex_encode(&sha256_bytes(&extra_bytes));
    fs::write(dir.join("regions/serra-verde.json"), &extra_bytes).unwrap();

    // Update climate/world.json so the synthetic region has a climate entry.
    let mut climate: Value =
        serde_json::from_slice(&fs::read(dir.join("climate/world.json")).unwrap()).unwrap();
    let mut serra_climate = climate["regions"][0].clone();
    serra_climate["region"] = json!("serra-verde");
    serra_climate["position"] = json!([900, 900]);
    climate["regions"]
        .as_array_mut()
        .unwrap()
        .push(serra_climate);
    let climate_bytes = serde_json::to_vec_pretty(&climate).unwrap();
    let climate_sha = hex_encode(&sha256_bytes(&climate_bytes));
    fs::write(dir.join("climate/world.json"), &climate_bytes).unwrap();

    let entries = manifest["entries"].as_array_mut().unwrap();
    for entry in entries.iter_mut() {
        if entry["path"].as_str() == Some("climate/world.json") {
            entry["sha256"] = json!(climate_sha);
        }
    }
    let serra_entry = json!({
        "path": "regions/serra-verde.json",
        "kind": "region",
        "id": "serra-verde",
        "sha256": extra_sha
    });
    // Preserve canonical DefinitionKind order: insert among "region" entries sorted by id.
    let insert_at = entries
        .iter()
        .position(|e| {
            e["kind"].as_str() == Some("region") && e["id"].as_str().unwrap() > "serra-verde"
        })
        .or_else(|| {
            entries
                .iter()
                .rposition(|e| e["kind"].as_str() == Some("region"))
                .map(|i| i + 1)
        })
        .unwrap_or(entries.len());
    entries.insert(insert_at, serra_entry);
    manifest["revision"] = json!(manifest["revision"].as_u64().unwrap() + 1);
    fs::write(
        dir.join("catalog.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    dir
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn backend_migrations_apply_once_on_the_preview_schema_and_refuse_drift() {
    let migrator_url = fixture_url("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime_url = fixture_url("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    let mut client = connect(&migrator_url).await;

    let refused = apply_backend_migrations(&mut client).await;
    assert!(
        matches!(refused, Err(BackendError::DeploymentRejected(_))),
        "backend migrations need server versions 1..3 first: {refused:?}"
    );

    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let catalog = load_catalog(&content).unwrap();
    let config = DatabaseConfig::parse_test(&migrator_url, DatabasePurpose::Migrate).unwrap();
    Database::migrate(&config, &catalog).await.unwrap();

    // The registry is the contract: a new backend migration needs no edit here.
    let registered: Vec<_> = BACKEND_MIGRATIONS.iter().map(|m| m.version).collect();
    assert_eq!(
        apply_backend_migrations(&mut client).await.unwrap(),
        registered
    );
    assert!(
        apply_backend_migrations(&mut client)
            .await
            .unwrap()
            .is_empty()
    );
    // The preview migrator still accepts the database the backend extended.
    Database::migrate(&config, &catalog).await.unwrap();

    // Verify 1006 schema objects and least-privilege grants for tbg_origins_runtime.
    let runtime = connect(&runtime_url).await;
    let op_uuid = "01950000-0000-7000-8000-000000000001";
    runtime
        .execute(
            "INSERT INTO tbg_origins.operation_watermarks (actor_id, watermark_op_id)
             VALUES ('char:1', $1::text::uuid)
             ON CONFLICT (actor_id) DO UPDATE SET watermark_op_id = EXCLUDED.watermark_op_id",
            &[&op_uuid],
        )
        .await
        .expect("runtime can upsert operation_watermarks");

    let account_id: i64 = runtime
        .query_one(
            "INSERT INTO tbg_origins.accounts (username, email, password_hash)
             VALUES ('f1_tester', 'f1@example.test', '$argon2id$v=19$m=19456,t=2,p=1$c2FsdHNhbHQ$aGFzaGhhc2g')
             RETURNING account_id",
            &[],
        )
        .await
        .expect("runtime can insert account without touching role")
        .get(0);

    let token_hash = [0xABu8; 32];
    runtime
        .execute(
            "INSERT INTO tbg_origins.account_recovery_tokens (token_hash, account_id, expires_at)
             VALUES ($1, $2, clock_timestamp() + interval '15 minutes')",
            &[&token_hash.as_slice(), &account_id],
        )
        .await
        .expect("runtime can insert recovery token hash");
    runtime
        .execute(
            "UPDATE tbg_origins.account_recovery_tokens
             SET used_at = clock_timestamp() WHERE token_hash = $1",
            &[&token_hash.as_slice()],
        )
        .await
        .expect("runtime can mark recovery token used");

    runtime
        .execute(
            "INSERT INTO tbg_origins.account_mutes (account_id, muted_until, reason)
             VALUES ($1, clock_timestamp() + interval '10 minutes', 'spam test')
             ON CONFLICT (account_id) DO UPDATE
               SET muted_until = EXCLUDED.muted_until, reason = EXCLUDED.reason",
            &[&account_id],
        )
        .await
        .expect("runtime can upsert account_mutes");

    // Migrator writes item_definitions.bind_policy; runtime can SELECT it but NEVER mutate it.
    client
        .execute(
            "INSERT INTO tbg_origins.item_definitions
                 (item_id, category, stackable, max_stack, max_durability, catalog_revision, bind_policy)
             VALUES ('bone_amulet', 'Equipment', false, 1, 100, 1, 'BindOnEquip')",
            &[],
        )
        .await
        .expect("migrator writes item_definitions with bind_policy");
    let bind_policy: String = runtime
        .query_one(
            "SELECT bind_policy FROM tbg_origins.item_definitions WHERE item_id = 'bone_amulet'",
            &[],
        )
        .await
        .expect("runtime can read item_definitions.bind_policy")
        .get(0);
    assert_eq!(bind_policy, "BindOnEquip");

    let refused_item_write = runtime
        .execute(
            "UPDATE tbg_origins.item_definitions SET bind_policy = 'None' WHERE item_id = 'bone_amulet'",
            &[],
        )
        .await;
    assert!(
        refused_item_write.is_err(),
        "runtime must be refused writes to item_definitions"
    );

    let refused_role_escalation = runtime
        .execute(
            "UPDATE tbg_origins.accounts SET role = 'Admin' WHERE account_id = $1",
            &[&account_id],
        )
        .await;
    assert!(
        refused_role_escalation.is_err(),
        "runtime must be refused writes to accounts.role"
    );

    // Content-driven regions: adding a 3rd region in JSON + rebind_catalog registers it in DB.
    let expanded_dir = build_three_region_catalog(&content);
    let expanded = load_catalog(&expanded_dir).unwrap();
    let _ = fs::remove_dir_all(&expanded_dir);
    Database::rebind_catalog(&config, catalog.digest(), &expanded)
        .await
        .expect("rebind_catalog appends newly authored content regions");
    let region_rows: Vec<(i64, String)> = client
        .query(
            "SELECT region_id, region_content_id FROM tbg_origins.regions
             WHERE world_id = 1 ORDER BY region_id",
            &[],
        )
        .await
        .unwrap()
        .into_iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    // The shipped regions keep their ids in catalog order; the authored one is appended.
    let mut expected: Vec<(i64, String)> = catalog
        .ordered_regions()
        .iter()
        .enumerate()
        .map(|(i, region)| (i as i64 + 1, region.key().to_string()))
        .collect();
    expected.push((expected.len() as i64 + 1, "serra-verde".to_string()));
    assert_eq!(region_rows, expected);
    runtime
        .execute(
            "INSERT INTO tbg_origins.region_ownership
                 (world_id, region_content_id, owner_worker_id, owner_generation, state, lease_expires_at)
             VALUES (1, 'serra-verde', 'worker-a', 1, 'Active', clock_timestamp() + interval '15 seconds')",
            &[],
        )
        .await
        .expect("backend region_ownership FK accepts dynamically registered content region");

    // Verify checksum drift detection on migration 1006.
    client
        .execute(
            "UPDATE tbg_origins.backend_schema_migrations
             SET checksum = decode(repeat('00', 32), 'hex') WHERE version = 1006",
            &[],
        )
        .await
        .unwrap();
    let drift = apply_backend_migrations(&mut client).await;
    assert!(
        matches!(&drift, Err(BackendError::DeploymentRejected(m)) if m.contains("checksum drift")),
        "a changed migration 1006 is refused: {drift:?}"
    );
}
