//! End-to-end PostgreSQL proof that adding 1 new region (`serra-dourada`), 1 new mob (`serra_boar`),
//! and 1 new weapon (`lanca_serra`) requires ONLY JSON edits + migrate/cutover — zero Rust changes (`BE25` F8).

mod json_fixtures;

use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use tbg_world_backend::accounts::{AccountRole, AuthConfig};
use tbg_world_backend::content::{BackendCatalog, EquipSlot};
use tbg_world_backend::cutover::{CutoverOptions, run_cutover};
use tbg_world_backend::engine::BackendEngine;
use tbg_world_backend::ids::{SeededRng, Uuid128};
use tbg_world_backend::loot::{KillPosition, KillRewardKey};
use tbg_world_backend::persistence::apply_backend_migrations;
use tbg_world_backend::pg_store::accounts::{create_character_tx, insert_account};
use tbg_world_backend::pg_store::begin_guarded_tx;
use tbg_world_backend::pg_store::commerce::mint_instance_to_inventory_tx;
use tbg_world_backend::pg_store::wallet::{credit_from_mint_tx, reconcile_sql};
use tbg_world_server::load_catalog;
use tbg_world_server::persistence::{Database, DatabaseConfig, DatabasePurpose};

use json_fixtures::{author_test_content_json_only, copy_dir_recursive};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = env::temp_dir().join(format!("tbg-f8-{label}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

async fn connect_pg(dsn: &str) -> tokio_postgres::Client {
    let cfg: tokio_postgres::Config = dsn.parse().expect("parse PG dsn");
    let (client, conn) = cfg
        .connect(tokio_postgres::NoTls)
        .await
        .expect("connect PG");
    tokio::spawn(async move {
        let _ = conn.await;
    });
    client
}

#[test]
fn cross_validator_catches_besta_tupi_world_backend_stat_drift() {
    let world_dir = repo_root().join("content");
    let mut catalog =
        BackendCatalog::load_from_dir(&repo_root().join("content/backend")).expect("load backend");
    let assets_raw = fs::read_to_string(repo_root().join("assets/registry.json")).unwrap();
    assert!(
        catalog
            .validate_against_world_and_assets(&world_dir, Some(&assets_raw))
            .is_ok()
    );
    catalog.items.get_mut("besta_tupi").unwrap().attack_bonus = 99;
    let err = catalog
        .validate_against_world_and_assets(&world_dir, Some(&assets_raw))
        .expect_err("drifted besta_tupi damage must fail cross-validation");
    assert!(err.to_string().contains("diverge from backend"));
}

#[tokio::test]
async fn json_only_new_region_mob_weapon_end_to_end_with_postgres() {
    let migrator_dsn = env::var("TBG_ORIGINS_TEST_MIGRATOR_URL")
        .expect("run via scripts/origins-db-fixture.sh (TBG_ORIGINS_TEST_MIGRATOR_URL unset)");
    let runtime_dsn = env::var("TBG_ORIGINS_TEST_RUNTIME_URL")
        .expect("run via scripts/origins-db-fixture.sh (TBG_ORIGINS_TEST_RUNTIME_URL unset)");

    let tmp = unique_temp_dir("extensibility");
    let world_dir = tmp.join("content");
    copy_dir_recursive(&repo_root().join("content"), &world_dir);
    let backend_dir = world_dir.join("backend");

    // 1. Author 1 new region + 1 new mob + 1 new weapon using ONLY JSON edits.
    author_test_content_json_only(&world_dir, &backend_dir);

    // 2. Load world & backend catalogs and cross-validate against assets/registry.json.
    let world_catalog = load_catalog(&world_dir).expect("world catalog loads 3rd region");
    assert_eq!(world_catalog.regions().len(), 3);
    let backend_catalog =
        BackendCatalog::load_from_dir(&backend_dir).expect("backend catalog loads rev 2");
    assert_eq!(backend_catalog.revision, 2);

    let assets_raw = fs::read_to_string(repo_root().join("assets/registry.json")).unwrap();
    let cross = backend_catalog
        .validate_against_world_and_assets(&world_dir, Some(&assets_raw))
        .expect("world + backend + assets cross-validation passed");
    assert_eq!(cross.regions_verified, 3);
    assert_eq!(cross.world_species_verified, 5);
    assert_eq!(cross.world_weapons_verified, 6);
    assert!(cross.asset_refs_verified >= 41);

    // 3. Apply migrations (1..3 + 1004..1006) & cutover on disposable PG 19.
    let db_cfg = DatabaseConfig::parse(&migrator_dsn, DatabasePurpose::Migrate).unwrap();
    Database::migrate(&db_cfg, &world_catalog)
        .await
        .expect("migrate registers serra-dourada in tbg_origins.regions");

    let mut mig_pg = connect_pg(&migrator_dsn).await;
    apply_backend_migrations(&mut mig_pg)
        .await
        .expect("backend migrations 1004..1006");
    let cutover = run_cutover(
        &mut mig_pg,
        &backend_catalog,
        &CutoverOptions {
            world_id: 1,
            apply: true,
            ..CutoverOptions::default()
        },
    )
    .await
    .expect("cutover seeds region_ownership and syncs item_definitions");
    assert!(cutover.regions_seeded >= 3);

    let has_serra_owner: bool = mig_pg
        .query_one(
            "SELECT EXISTS (
                 SELECT 1 FROM tbg_origins.region_ownership
                 WHERE world_id = 1 AND region_content_id = 'serra-dourada'
             )",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert!(has_serra_owner);

    let has_lanca_def: bool = mig_pg
        .query_one(
            "SELECT EXISTS (
                 SELECT 1 FROM tbg_origins.item_definitions
                 WHERE item_id = 'lanca_serra' AND bind_policy = 'BindOnEquip'
             )",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert!(has_lanca_def);

    // 4. Exercise gameplay loop: craft `lanca_serra`, equip (BindOnEquip), enter `serra-dourada`,
    //    kill `serra_boar` (XP + tokens + loot), and verify economy reconciliation!
    let mut engine =
        BackendEngine::new(1, backend_catalog.clone(), AuthConfig::fast_test(), 10_000);
    let aid = engine
        .accounts
        .register(
            "serra_explorer",
            None,
            "SerraPass#2026!",
            AccountRole::Player,
            "127.0.0.1",
            10_000,
        )
        .unwrap();
    let cid = engine
        .create_character(aid, "TupaScout", "capital")
        .unwrap();
    let station = backend_catalog.stations.get("capital_workbench").unwrap();
    {
        let ch = engine.characters.get_mut(&cid).unwrap();
        ch.region_id = station.region_id.clone();
        ch.x_cm = station.x_cm;
        ch.z_cm = station.z_cm;
    }
    for (item_id, qty) in [("wood", 2u32), ("animal_bone", 2u32)] {
        engine
            .inventories
            .get_mut(&cid)
            .unwrap()
            .add_stack(&backend_catalog, item_id, qty)
            .unwrap();
        engine.items.record_tx(
            Uuid128::random_v4().unwrap(),
            Some(cid),
            item_id,
            None,
            qty as i32,
            "test_seed",
            10_200,
        );
    }
    engine
        .admin_grant_tokens(
            "admin_test",
            AccountRole::Admin,
            cid,
            50,
            "test crafting seed",
            Uuid128::random_v4().unwrap(),
            10_202,
        )
        .unwrap();

    let crafted = engine
        .craft_recipe(
            cid,
            "craft_lanca_serra",
            None,
            Uuid128::random_v4().unwrap(),
            10_300,
        )
        .expect("craft lanca_serra");
    let weapon_inst = crafted.output_instance_id.expect("weapon instance minted");
    assert!(!engine.items.get(weapon_inst).unwrap().bound);
    engine
        .equip_item(cid, weapon_inst, EquipSlot::Weapon)
        .expect("equip lanca_serra");
    assert!(engine.items.get(weapon_inst).unwrap().bound);

    {
        let ch = engine.characters.get_mut(&cid).unwrap();
        ch.region_id = "serra-dourada".into();
        ch.x_cm = 1_400;
        ch.z_cm = 1_200;
    }
    let mut rng = SeededRng::new(42);
    let kill = engine
        .settle_creature_kill_reward(
            cid,
            "serra_boar",
            &KillPosition {
                region_id: "serra-dourada".into(),
                x_cm: 1_450,
                z_cm: 1_220,
            },
            KillRewardKey {
                world_id: 1,
                region_run_id: Uuid128::random_v4().unwrap(),
                spawn_ordinal: 1,
            },
            &mut rng,
            Uuid128::random_v4().unwrap(),
            10_500,
        )
        .expect("kill serra_boar in serra-dourada");
    assert_eq!(kill.xp_granted, 45);
    assert_eq!(kill.tokens_granted, 15);
    assert!(!kill.dropped_items.is_empty());
    engine.reconcile_economy().expect("in-memory reconcile ok");

    // 5. Persist character in `serra-dourada`, crafted `lanca_serra`, and kill reward in PG 19.
    let mut rt_pg = connect_pg(&runtime_dsn).await;
    {
        let tx = begin_guarded_tx(&mut rt_pg).await.unwrap();
        let pg_aid = insert_account(
            &tx,
            "serra_pg_hero",
            None,
            "$argon2id$v=19$m=19456,t=2,p=1$c2FsdHNhbHQ$aGFzaGhhc2g",
        )
        .await
        .unwrap();
        let pg_cid = create_character_tx(
            &tx,
            1,
            pg_aid,
            "SerraHeroPG",
            "serra-dourada",
            "starter-mount",
            "raptor_forest",
            Uuid128::random_v4().unwrap(),
            11_000,
        )
        .await
        .unwrap();
        let (pg_inst, _slot) = mint_instance_to_inventory_tx(
            &tx,
            1,
            pg_cid,
            "lanca_serra",
            130,
            true,
            Uuid128::random_v4().unwrap(),
            "craft_lanca_serra",
        )
        .await
        .unwrap();
        assert_ne!(pg_inst, Uuid128::default());
        let bal = credit_from_mint_tx(
            &tx,
            1,
            pg_cid,
            15,
            "creature_kill",
            &format!("char:{pg_cid}"),
            Uuid128::random_v4().unwrap(),
            11_100,
        )
        .await
        .unwrap();
        assert_eq!(bal, 15);
        tx.commit().await.unwrap();
    }

    let sql_report = reconcile_sql(&rt_pg, 1)
        .await
        .expect("SQL reconciliation ok");
    assert_eq!(sql_report.unbalanced_tx_count, 0);
    assert_eq!(sql_report.wallet_mismatch_count, 0);
    assert_eq!(sql_report.duplicate_live_instances, 0);
    assert!(sql_report.total_character_tokens >= 15);

    let _ = fs::remove_dir_all(&tmp);
}
