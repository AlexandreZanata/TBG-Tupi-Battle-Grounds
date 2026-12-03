//! Exercise inventory and wallet rollback, limited-stock contention, and durable replay.

use super::{Action, Request, Status, execute};
use crate::persistence::{Database, DatabaseConfig, DatabasePurpose};
use std::{
    path::Path,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tbg_world_backend::{content::BackendCatalog, ids::Uuid128};
use tbg_world_core::content::Catalog;
use tokio_postgres::Client;

fn config(var: &str, role: DatabasePurpose) -> DatabaseConfig {
    let value = std::env::var(var).expect("start scripts/origins-db-fixture.sh");
    DatabaseConfig::parse_test(&value, role).expect("disposable test database required")
}

async fn actor(admin: &Client, runtime: &Client) -> u64 {
    let id: i64 = admin
        .query_one(
            "INSERT INTO tbg_origins.characters(world_id,mount_content_id)
             VALUES(1,'starter-mount') RETURNING character_id",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    admin.execute(
        "INSERT INTO tbg_origins.character_locations(world_id,character_id,region_id,x_cm,z_cm,character_revision)
         VALUES(1,$1,1,0,0,1)",
        &[&id],
    ).await.unwrap();
    assert_ne!(
        admin
            .query_one("SELECT pg_backend_pid()", &[])
            .await
            .unwrap()
            .get::<_, i32>(0),
        runtime
            .query_one("SELECT pg_backend_pid()", &[])
            .await
            .unwrap()
            .get::<_, i32>(0)
    );
    id as u64
}

async fn seed(admin: &mut Client, id: u64) {
    let tx = admin.transaction().await.unwrap();
    super::super::ground::goods::lock(&tx, id as i64)
        .await
        .unwrap();
    for (index, item, quantity) in [
        (0i16, "wood", 4i32),
        (1, "plant_fiber", 2),
        (2, "toxodon_hide", 2),
        (3, "resin", 1),
    ] {
        tx.execute(
            "INSERT INTO tbg_origins.inventory_slots (world_id,character_id,slot_index,item_id,quantity)
             VALUES(1,$1,$2,$3,$4)",
            &[&(id as i64), &index, &item, &quantity],
        ).await.unwrap();
    }
    tx.commit().await.unwrap();
}

fn operation() -> u128 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let id = Uuid128::v7_at(now.as_millis() as u64).unwrap();
    u128::from_be_bytes(id.0)
}

fn shop_order(
    catalog: &Arc<BackendCatalog>,
    character: u64,
    entry: &str,
    quantity: u16,
    operation: u128,
) -> Request {
    let revision = (u64::from(catalog.revision) << 32) | 1;
    Request {
        character,
        region: "capital".into(),
        x_cm: 1050,
        z_cm: 1350,
        action: Action::Execute {
            operation,
            vendor: "resource_trader".into(),
            entry: entry.into(),
            revision,
            quantity,
        },
        catalog: Arc::clone(catalog),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn c016_be007_shop_atomicity_limited_stock_and_durable_replay() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let migrator = config("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime = config("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    Database::migrate(&migrator, &Catalog::shipped().unwrap())
        .await
        .unwrap();
    Database::prepare_hunting(&migrator, &root).await.unwrap();
    let mut catalog = BackendCatalog::load_from_dir(&root.join("backend")).unwrap();
    let trader = catalog.shops.get_mut("resource_trader").unwrap();
    let iron = trader
        .exchanges
        .iter_mut()
        .find(|offer| offer.id == "last_iron_ore")
        .unwrap();
    iron.id = "storage_fixture_iron_ore".into();
    let catalog = Arc::new(catalog);
    let mut admin = migrator
        .connect(DatabasePurpose::Migrate, None)
        .await
        .unwrap();
    let mut first = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();
    let mut second = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();
    let a = actor(&admin, &first).await;
    let b = actor(&admin, &second).await;

    let no_money = execute(
        &mut first,
        shop_order(&catalog, a, "storage_fixture_iron_ore", 1, operation()),
    )
    .await
    .unwrap();
    assert_eq!(no_money.status, Status::InsufficientCoins);
    assert_eq!(no_money.entry.unwrap().stock, Some(1));

    for (character, client) in [(a, &mut first), (b, &mut second)] {
        seed(&mut admin, character).await;
        let sale = execute(
            client,
            shop_order(&catalog, character, "sell_wood", 4, operation()),
        )
        .await
        .unwrap();
        assert_eq!((sale.status, sale.balance), (Status::Applied, 16));
        let barter = execute(
            client,
            shop_order(&catalog, character, "exchange_fiber", 1, operation()),
        )
        .await
        .unwrap();
        assert_eq!((barter.status, barter.balance), (Status::Applied, 16));
        assert_eq!(barter.entry.unwrap().outputs[0].owned, 1);
    }

    let keys = [operation(), operation()];
    let (one, two) = tokio::join!(
        execute(
            &mut first,
            shop_order(&catalog, a, "storage_fixture_iron_ore", 1, keys[0])
        ),
        execute(
            &mut second,
            shop_order(&catalog, b, "storage_fixture_iron_ore", 1, keys[1])
        ),
    );
    let one = one.unwrap();
    let two = two.unwrap();
    let (winner, winner_key, loser) = match (one.status, two.status) {
        (Status::Applied, Status::SoldOut) => (a, keys[0], two),
        (Status::SoldOut, Status::Applied) => (b, keys[1], one),
        statuses => panic!("one winner and one sold-out reply required: {statuses:?}"),
    };
    assert_eq!(loser.balance, 16);
    let replay = execute(
        &mut first,
        shop_order(&catalog, winner, "storage_fixture_iron_ore", 1, winner_key),
    )
    .await
    .unwrap();
    assert_eq!((replay.status, replay.balance), (Status::Applied, 4));
    assert_eq!(replay.entry.unwrap().outputs[0].owned, 1);
    let mismatched = execute(
        &mut second,
        shop_order(&catalog, winner, "storage_fixture_iron_ore", 2, winner_key),
    )
    .await
    .unwrap();
    assert_eq!(
        (mismatched.status, mismatched.balance),
        (Status::Conflict, 4)
    );
    let row = admin
        .query_one(
            "SELECT (SELECT count(*) FROM tbg_origins.item_transactions
                   WHERE operation_id=$1::text::uuid),
                (SELECT count(*) FROM tbg_origins.wallet_transactions
                   WHERE operation_id=$1::text::uuid),
                (SELECT remaining FROM tbg_origins.npc_exchange_stock
                   WHERE world_id=1 AND shop_id='resource_trader' AND offer_id='storage_fixture_iron_ore')",
            &[&Uuid128::from_u128(winner_key).to_hyphenated()],
        )
        .await
        .unwrap();
    assert_eq!(
        (
            row.get::<_, i64>(0),
            row.get::<_, i64>(1),
            row.get::<_, i32>(2)
        ),
        (1, 1, 0)
    );

    let loser_character = if winner == a { b } else { a };
    let craft = execute(
        &mut first,
        Request {
            character: loser_character,
            region: "capital".into(),
            x_cm: 1100,
            z_cm: 1900,
            action: Action::Execute {
                operation: operation(),
                vendor: "outpost_market_workbench".into(),
                entry: "reinforce_leather_recipe".into(),
                revision: (u64::from(catalog.revision) << 32) | 1,
                quantity: 1,
            },
            catalog,
        },
    )
    .await
    .unwrap();
    assert_eq!((craft.status, craft.balance), (Status::Applied, 11));
    assert_eq!(craft.entry.unwrap().outputs[0].owned, 1);
}
