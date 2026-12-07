//! ADR-0036 on disposable PostgreSQL: the Tupi Coins cutover, the monetary core under the
//! runtime role, and reconciliation. Run with
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test tupi_coins_pg -- --ignored`.

#[cfg(unix)]
mod contract {
    use std::{env, net::TcpListener, path::PathBuf, process::Command};

    use tbg_world_backend::{
        error::BackendError,
        ids::Uuid128,
        monetary::{MonetaryPolicy, TUPI_COINS},
        pg_store::monetary::{
            self, Coins, Issuance, Operation, Outcome, Recipient, finalize_cutover, reconcile,
        },
    };
    use tokio_postgres::{Client, NoTls};

    fn url(name: &str) -> String {
        env::var(name).expect("disposable PostgreSQL required")
    }

    async fn connect(name: &str) -> Client {
        let (client, connection) = tokio_postgres::connect(&url(name), NoTls).await.unwrap();
        tokio::spawn(connection);
        client
    }

    fn server(args: &[&str]) -> String {
        let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let free = || {
            TcpListener::bind("127.0.0.1:0")
                .unwrap()
                .local_addr()
                .unwrap()
        };
        let output = Command::new(env!("CARGO_BIN_EXE_tbg-world-server"))
            .args(args)
            .env("TBG_ORIGINS_DB_URL", url("TBG_ORIGINS_TEST_RUNTIME_URL"))
            .env(
                "TBG_ORIGINS_MIGRATOR_URL",
                url("TBG_ORIGINS_TEST_MIGRATOR_URL"),
            )
            .env("TBG_ORIGINS_CONTENT_DIR", &content)
            .env("TBG_ORIGINS_GAME_BIND", free().to_string())
            .env("TBG_ORIGINS_OPS_BIND", free().to_string())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// A real character made by the server's own `issue` command.
    async fn character(sql: &Client) -> i64 {
        let file = env::temp_dir().join(format!(
            "tbg-tc-{}",
            Uuid128::random_v4().unwrap().to_hyphenated()
        ));
        server(&["issue", "--dev", file.to_str().unwrap()]);
        let _ = std::fs::remove_file(file);
        sql.query_one("SELECT max(character_id) FROM tbg_origins.characters", &[])
            .await
            .unwrap()
            .get(0)
    }

    async fn available(sql: &Client, who: i64) -> (i64, i64) {
        let row = sql
            .query_one(
                "SELECT available, reserved FROM tbg_origins.wallet_accounts WHERE character_id = $1",
                &[&who],
            )
            .await
            .unwrap();
        (row.get(0), row.get(1))
    }

    fn op(kind: &str) -> Operation<'_> {
        Operation {
            id: Uuid128::random_v4().unwrap(),
            kind,
            world: 1,
        }
    }

    fn coins(value: i64) -> Coins {
        Coins::new(value).unwrap()
    }

    /// Reopen the legacy authority, as a database from before ADR-0036 would be.
    async fn reopen_legacy(sql: &Client) {
        sql.execute(
            "UPDATE tbg_origins.monetary_authority
             SET state = 'legacy', cutover_at = NULL, before_report = NULL, after_report = NULL",
            &[],
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    #[ignore = "requires scripts/origins-db-fixture.sh"]
    async fn adr0036_tupi_coins_have_one_reconciled_authority() {
        server(&["migrate"]);
        let mut sql = connect("TBG_ORIGINS_TEST_MIGRATOR_URL").await;
        let state: String = sql
            .query_one("SELECT state FROM tbg_origins.monetary_authority", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(
            state, "ledger",
            "a fresh world starts on the ledger authority"
        );

        // 1. A legacy balance migrates once, and a repeated migration never doubles it.
        let legacy = character(&sql).await;
        let banker = character(&sql).await;
        reopen_legacy(&sql).await;
        for who in [legacy, banker] {
            sql.execute(
                "DELETE FROM tbg_origins.wallet_accounts WHERE character_id = $1",
                &[&who],
            )
            .await
            .unwrap();
            sql.execute(
                "UPDATE tbg_origins.character_balances SET balance = 70 WHERE character_id = $1",
                &[&who],
            )
            .await
            .unwrap();
        }
        server(&["migrate"]);
        assert_eq!(available(&sql, legacy).await, (70, 0));
        server(&["migrate"]);
        assert_eq!(
            available(&sql, legacy).await,
            (70, 0),
            "no double migration"
        );

        // 2. The pre-ADR-0036 vault escrow becomes the owner's bank at the cutover.
        reopen_legacy(&sql).await;
        let tx_id: String = sql
            .query_one(
                "INSERT INTO tbg_origins.wallet_transactions (tx_id, operation_id, kind)
                 VALUES (gen_random_uuid(), gen_random_uuid(), 'outpost_vault') RETURNING tx_id::text",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        sql.execute(
            "INSERT INTO tbg_origins.wallet_entries (tx_id, account_kind, account_ref, delta_amount)
             VALUES ($1::text::uuid, 'Character', $2, -20), ($1::text::uuid, 'EscrowPool', $3, 20)",
            &[&tx_id, &format!("char:{banker}"), &format!("outpost:1:{banker}")],
        )
        .await
        .unwrap();
        sql.execute(
            "UPDATE tbg_origins.wallet_accounts SET available = 50 WHERE character_id = $1",
            &[&banker],
        )
        .await
        .unwrap();
        // ECO04: converting weapon entitlements already gave this character its vault row.
        sql.execute(
            "INSERT INTO tbg_origins.outpost_vaults (world_id, character_id, stored_coins)
             VALUES (1, $1, 20)
             ON CONFLICT (world_id, character_id) DO UPDATE SET stored_coins = EXCLUDED.stored_coins",
            &[&banker],
        )
        .await
        .unwrap();
        server(&["migrate"]);
        let report = reconcile(&sql, 1).await.unwrap();
        assert!(report.clean(), "{report:?}");
        assert_eq!((report.banks, report.escrow, report.migrated), (20, 0, 140));

        // 3. The monetary core under the runtime role.
        let mut runtime = connect("TBG_ORIGINS_TEST_RUNTIME_URL").await;
        let policy = TUPI_COINS.as_ref().unwrap();
        let a = character(&sql).await;
        let b = character(&sql).await;
        let reward = op("preview_reward");
        let issuance = Issuance {
            source: "creature_rewards",
            beneficiary: a,
            amount: coins(40),
            event_key: "defeat:test:1",
            content_revision: 15,
            reason: "forest-encounter-reward",
            budget: None,
        };
        for attempt in 0..2 {
            let tx = runtime.transaction().await.unwrap();
            let outcome = monetary::mint(&tx, policy, reward, &issuance)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            assert_eq!(
                matches!(outcome, Outcome::Replayed),
                attempt == 1,
                "a retry mints nothing"
            );
        }
        assert_eq!(available(&sql, a).await, (40, 0));
        let tx = runtime.transaction().await.unwrap();
        // ADR-0067 enabled `quest_rewards`; a disabled source is still refused.
        let quest = Issuance {
            source: "world_boss_rewards",
            ..issuance
        };
        assert!(matches!(
            monetary::mint(&tx, policy, op("quest"), &quest).await,
            Err(BackendError::PermissionDenied(_))
        ));
        drop(tx);

        let tx = runtime.transaction().await.unwrap();
        monetary::transfer(&tx, op("trade"), a, b, coins(15))
            .await
            .unwrap();
        assert!(matches!(
            monetary::transfer(&tx, op("trade"), a, b, coins(1_000)).await,
            Err(BackendError::InsufficientFunds { .. })
        ));
        tx.commit().await.unwrap();
        assert_eq!(
            (available(&sql, a).await.0, available(&sql, b).await.0),
            (25, 15)
        );

        // Deposit and withdraw: the Explorer Bank row is the vault row.
        sql.execute(
            "INSERT INTO tbg_origins.outpost_vaults (world_id, character_id) VALUES (1, $1)
             ON CONFLICT DO NOTHING",
            &[&b],
        )
        .await
        .unwrap();
        let tx = runtime.transaction().await.unwrap();
        monetary::deposit(&tx, op("explorer_bank"), b, coins(10))
            .await
            .unwrap();
        monetary::withdraw(&tx, op("explorer_bank"), b, coins(4))
            .await
            .unwrap();
        assert!(
            monetary::withdraw(&tx, op("explorer_bank"), b, coins(7))
                .await
                .is_err()
        );
        tx.commit().await.unwrap();
        let banked: i64 = sql
            .query_one(
                "SELECT stored_coins FROM tbg_origins.outpost_vaults WHERE character_id = $1",
                &[&b],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!((available(&sql, b).await.0, banked), (9, 6));

        // Reserve, release, reserve again and capture to another explorer.
        let hold = op("hold");
        let tx = runtime.transaction().await.unwrap();
        monetary::reserve(&tx, hold, a, coins(10), "Trade", 600)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(available(&sql, a).await, (15, 10));
        let tx = runtime.transaction().await.unwrap();
        monetary::release(&tx, 1, hold.id).await.unwrap();
        assert!(matches!(
            monetary::release(&tx, 1, hold.id).await.unwrap(),
            Outcome::Replayed
        ));
        tx.commit().await.unwrap();
        assert_eq!(available(&sql, a).await, (25, 0));
        let second = op("hold");
        let tx = runtime.transaction().await.unwrap();
        monetary::reserve(&tx, second, a, coins(5), "Trade", 600)
            .await
            .unwrap();
        monetary::capture(&tx, op("trade"), second.id, Recipient::Character(b))
            .await
            .unwrap();
        assert!(matches!(
            monetary::capture(&tx, op("trade"), second.id, Recipient::Character(b))
                .await
                .unwrap(),
            Outcome::Replayed
        ));
        tx.commit().await.unwrap();
        assert_eq!(
            (available(&sql, a).await, available(&sql, b).await.0),
            ((20, 0), 14)
        );

        // Two concurrent spends of the same 20 coins: exactly one commits.
        let c = character(&sql).await;
        let spend = move |to: i64| async move {
            let mut client = connect("TBG_ORIGINS_TEST_RUNTIME_URL").await;
            let tx = client.transaction().await.unwrap();
            let ok = monetary::transfer(&tx, op("trade"), a, to, coins(20))
                .await
                .is_ok();
            if ok {
                tx.commit().await.unwrap();
            }
            ok
        };
        let (one, two) = tokio::join!(tokio::spawn(spend(b)), tokio::spawn(spend(c)));
        let (one, two) = (one.unwrap(), two.unwrap());
        assert!(one ^ two, "exactly one concurrent spend succeeds");
        assert_eq!(available(&sql, a).await.0, 0);

        // A World Boss style pool: authorized first, paid once per beneficiary, never above it.
        let boss = MonetaryPolicy::parse(
            &include_str!("../../../content/economy/tupi-coins.json").replace(
                r#""world_boss_rewards": { "enabled": false"#,
                r#""world_boss_rewards": { "enabled": true"#,
            ),
        )
        .unwrap();
        let tx = runtime.transaction().await.unwrap();
        monetary::open_budget(&tx, 1, "boss:test:1", "world_boss_rewards", 100)
            .await
            .unwrap();
        let payout = |who, amount| Issuance {
            source: "world_boss_rewards",
            beneficiary: who,
            amount: coins(amount),
            event_key: "boss:test:1",
            content_revision: 15,
            reason: "titan defeated",
            budget: Some("boss:test:1"),
        };
        monetary::issue_from_budget(&tx, &boss, op("boss_payout"), &payout(b, 60))
            .await
            .unwrap();
        assert!(
            monetary::issue_from_budget(&tx, &boss, op("boss_payout"), &payout(c, 60))
                .await
                .is_err()
        );
        tx.commit().await.unwrap();
        let issued: i64 = sql
            .query_one(
                "SELECT issued FROM tbg_origins.issuance_budgets WHERE budget_key = 'boss:test:1'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(issued, 60);

        // Retire coins: a burn and a system fee, counted apart.
        let tx = runtime.transaction().await.unwrap();
        monetary::burn(&tx, op("burn"), b, coins(3), "test")
            .await
            .unwrap();
        monetary::fee(&tx, op("fee"), b, coins(2), "test")
            .await
            .unwrap();
        tx.commit().await.unwrap();

        // A fresh connection sees the same balances; the supply equation holds.
        let after = connect("TBG_ORIGINS_TEST_RUNTIME_URL").await;
        let report = reconcile(&after, 1).await.unwrap();
        assert!(report.clean(), "{report:?}");
        assert_eq!((report.burned, report.fees), (3, 2));
        assert_eq!(
            report.minted,
            report.circulating() + report.burned + report.fees
        );
        let tx = sql.transaction().await.unwrap();
        finalize_cutover(&tx, 1).await.unwrap();
        tx.commit().await.unwrap();
        let printed = server(&["economy", "all"]);
        let json: serde_json::Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(json["supply"]["balanced"], true);
        assert_eq!(json["currency"]["symbol"], "TC");
        eprintln!("{printed}");
        drop(runtime);
    }
}
