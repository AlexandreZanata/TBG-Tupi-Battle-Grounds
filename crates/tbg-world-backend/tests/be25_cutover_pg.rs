//! End-to-end PostgreSQL verification of F4 cutover (`--dry-run`, `--apply`, idempotency),
//! server `wallet_accounts` / `character_progression` writes, and single-use `ClaimPreviewCharacter`.
//!
//! Run via `scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-backend --test be25_cutover_pg`.

use std::{env, path::PathBuf, time::Duration};

use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::cutover::{CutoverOptions, run_cutover};
use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::persistence::apply_backend_migrations;
use tbg_world_backend::pg_store::accounts::{claim_preview_character_tx, insert_account};
use tbg_world_backend::pg_store::wallet::reconcile_sql;
use tbg_world_backend::pg_store::{begin_guarded_tx, open_client};
use tbg_world_server::{
    load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose, RewardRequest, credential_digest},
};

const TEST_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$c2FsdHNhbHQ$aGFzaGhhc2g";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cutover_dry_run_apply_idempotency_server_writes_and_preview_claim() {
    let mig_url = env::var("TBG_ORIGINS_TEST_MIGRATOR_URL")
        .expect("Set TBG_ORIGINS_TEST_MIGRATOR_URL (origins-db-fixture.sh)");
    let run_url = env::var("TBG_ORIGINS_TEST_RUNTIME_URL")
        .expect("Set TBG_ORIGINS_TEST_RUNTIME_URL (origins-db-fixture.sh)");
    let mig_cfg = DatabaseConfig::parse_test(&mig_url, DatabasePurpose::Migrate).unwrap();
    let run_cfg = DatabaseConfig::parse_test(&run_url, DatabasePurpose::Runtime).unwrap();

    // 1. Install preview schema 1..3 and create one preview character with balance=42, xp=180.
    let world_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let world_catalog = load_catalog(&world_dir).unwrap();
    Database::migrate(&mig_cfg, &world_catalog).await.unwrap();

    let preview_token = [0x5Au8; 32];
    let preview_digest = credential_digest(&preview_token);
    let preview_char = {
        let preview_db = Database::open(&run_cfg, &world_catalog).await.unwrap();
        preview_db
            .issue_credential(&preview_token, Duration::from_secs(3600))
            .await
            .unwrap()
    };
    let preview_char_id = preview_char.character.get() as i64;

    let mut mig = open_client(&mig_url, Duration::from_secs(5)).await.unwrap();
    mig.execute(
        "UPDATE tbg_origins.character_balances SET balance = 42, economy_revision = 5
         WHERE world_id = 1 AND character_id = $1",
        &[&preview_char_id],
    )
    .await
    .unwrap();
    mig.execute(
        "UPDATE tbg_origins.character_locations SET experience = 180
         WHERE world_id = 1 AND character_id = $1",
        &[&preview_char_id],
    )
    .await
    .unwrap();

    // 2. Apply backend schema 1004..1006.
    assert_eq!(
        apply_backend_migrations(&mut mig).await.unwrap(),
        vec![1004, 1005, 1006]
    );

    let backend_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
    let backend_catalog = BackendCatalog::load_from_dir(&backend_dir).unwrap();

    // 3. Dry-run cutover computes exact parity and rolls back leaving DB untouched.
    let dry = run_cutover(
        &mut mig,
        &backend_catalog,
        &CutoverOptions {
            world_id: 1,
            apply: false,
            provision_bots: 2,
            ..CutoverOptions::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(dry.mode, "dry-run");
    assert_eq!(dry.before.wallet_balance_total, 0);
    assert_eq!(dry.after.wallet_balance_total, 42);
    assert_eq!(dry.after.progression_xp_total, 180);
    assert_eq!(dry.tokens_backfilled, 42);
    assert_eq!(dry.bots_provisioned, 2);

    let wallet_rows_after_dry: i64 = mig
        .query_one("SELECT count(*) FROM tbg_origins.wallet_accounts", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(wallet_rows_after_dry, 0, "dry-run must not commit any rows");

    // 4. Apply cutover commits backfill, region_ownership, items, and 2 bot accounts.
    let applied = run_cutover(
        &mut mig,
        &backend_catalog,
        &CutoverOptions {
            world_id: 1,
            apply: true,
            provision_bots: 2,
            ..CutoverOptions::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(applied.mode, "apply");
    assert_eq!(applied.wallets_created, 1);
    assert_eq!(applied.balances_backfilled, 1);
    assert_eq!(applied.tokens_backfilled, 42);
    assert_eq!(applied.progression_backfilled, 1);
    assert_eq!(applied.regions_seeded, 2);
    assert_eq!(applied.bots_provisioned, 2);
    assert_eq!(applied.after.unclaimed_preview_characters, 1);
    assert_eq!(applied.after.owned_characters, 2);

    // 5. Re-running cutover --apply is strictly idempotent (zero new mutations).
    let rerun = run_cutover(
        &mut mig,
        &backend_catalog,
        &CutoverOptions {
            world_id: 1,
            apply: true,
            provision_bots: 2,
            ..CutoverOptions::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(rerun.wallets_created, 0);
    assert_eq!(rerun.balances_backfilled, 0);
    assert_eq!(rerun.tokens_backfilled, 0);
    assert_eq!(rerun.progression_backfilled, 0);
    assert_eq!(rerun.regions_seeded, 0);
    assert_eq!(rerun.bots_provisioned, 0);
    assert_eq!(rerun.after.wallet_balance_total, 42);

    // 6. Server reward + XP writes target wallet_accounts (balanced) & character_progression.xp
    //    while character_balances stays frozen at 42 and character_locations.experience at 180!
    {
        let auth_db = Database::open_authority(&run_cfg, &world_catalog)
            .await
            .unwrap();
        let origin_forest = tbg_world_server::RegionId::new(2).unwrap(); // outer-forest
        let permit = auth_db.try_reserve_reward().unwrap();
        let rx = permit
            .dispatch(RewardRequest {
                world: preview_char.world,
                origin: origin_forest,
                region_run: tbg_world_core_region_run(),
                spawn_ordinal: tbg_world_core_spawn_ordinal(),
                beneficiary: preview_char.character,
                catalog_digest: world_catalog.digest(),
                reward_key: world_catalog.reward().key().to_owned(),
                currency_key: world_catalog.reward().currency_key().to_owned(),
                delta: world_catalog.reward().delta() as u64,
            })
            .unwrap();
        let receipt = rx.await.unwrap().unwrap();
        assert_eq!(receipt.previous.balance, 42);
        assert_eq!(receipt.settled.balance, 43);

        // ADR-0031: the write names its mount; the starter keeps the BE25 path.
        let xp_rx = auth_db
            .try_record_experience(
                preview_char.world,
                preview_char.character,
                tbg_world_server::MountLedger::Coat(world_catalog.mount().key().to_owned()),
                250,
            )
            .unwrap();
        xp_rx.await.unwrap().unwrap();
    }

    let frozen_preview_bal: i64 = mig
        .query_one(
            "SELECT balance FROM tbg_origins.character_balances WHERE world_id = 1 AND character_id = $1",
            &[&preview_char_id],
        )
        .await
        .unwrap()
        .get(0);
    let live_wallet_bal: i64 = mig
        .query_one(
            "SELECT available FROM tbg_origins.wallet_accounts WHERE world_id = 1 AND character_id = $1",
            &[&preview_char_id],
        )
        .await
        .unwrap()
        .get(0);
    let frozen_preview_xp: i64 = mig
        .query_one(
            "SELECT experience FROM tbg_origins.character_locations WHERE world_id = 1 AND character_id = $1",
            &[&preview_char_id],
        )
        .await
        .unwrap()
        .get(0);
    let live_prog_xp: i64 = mig
        .query_one(
            "SELECT xp FROM tbg_origins.character_progression WHERE world_id = 1 AND character_id = $1",
            &[&preview_char_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(frozen_preview_bal, 42, "character_balances remains frozen");
    assert_eq!(
        live_wallet_bal, 43,
        "wallet_accounts receives reward in same tx as reward_receipts"
    );
    assert_eq!(
        frozen_preview_xp, 180,
        "character_locations.experience stays frozen"
    );
    assert_eq!(
        live_prog_xp, 250,
        "character_progression.xp receives server XP write"
    );

    // 7. Single-use audited ClaimPreviewCharacter links preview character to a logged-in account.
    let mut rt = open_client(&run_url, Duration::from_secs(5)).await.unwrap();
    let tx = begin_guarded_tx(&mut rt).await.unwrap();
    let owner_acc = insert_account(&tx, "preview_owner", None, TEST_HASH)
        .await
        .unwrap();
    let claimed_id = claim_preview_character_tx(
        &tx,
        1,
        owner_acc,
        preview_digest,
        "PreviewHero",
        "raptor_forest",
        Uuid128::random_v4().unwrap(),
        50_000,
    )
    .await
    .unwrap();
    assert_eq!(claimed_id, preview_char.character.get());
    tx.commit().await.unwrap();

    // Second claim attempt with same dev credential must fail cleanly.
    let tx2 = begin_guarded_tx(&mut rt).await.unwrap();
    let other_acc = insert_account(&tx2, "preview_thief", None, TEST_HASH)
        .await
        .unwrap();
    let second = claim_preview_character_tx(
        &tx2,
        1,
        other_acc,
        preview_digest,
        "StolenHero",
        "raptor_forest",
        Uuid128::random_v4().unwrap(),
        50_010,
    )
    .await;
    assert!(matches!(second, Err(BackendError::Expired(_))));
    tx2.rollback().await.unwrap();

    // 8. Final zero-sum SQL reconciliation passes with zero drift across all postings.
    let recon = reconcile_sql(&mig, 1).await.unwrap();
    assert_eq!(recon.unbalanced_tx_count, 0);
    assert_eq!(recon.wallet_mismatch_count, 0);
    assert_eq!(recon.total_character_tokens, 43);
}

fn tbg_world_core_region_run() -> tbg_world_server::RegionRunId {
    tbg_world_server::RegionRunId::new(0x0195_0000_0000_7000_8000_0000_0000_0042).unwrap()
}

fn tbg_world_core_spawn_ordinal() -> tbg_world_server::SpawnOrdinal {
    tbg_world_server::SpawnOrdinal::new(1).unwrap()
}
