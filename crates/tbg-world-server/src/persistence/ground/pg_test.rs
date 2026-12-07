//! Exercise contention and expiry with independent real PostgreSQL runtime connections.

use super::{Hunting, Player, Round, Spawn, perform, perform_settled};
use crate::persistence::{Database, DatabaseConfig, DatabasePurpose};
use std::{path::Path, sync::Arc, time::Duration};
use tbg_world_core::content::Catalog;
use tokio_postgres::Client;

fn config(var: &str, role: DatabasePurpose) -> DatabaseConfig {
    let value = std::env::var(var).expect("start scripts/origins-db-fixture.sh");
    DatabaseConfig::parse_test(&value, role).expect("disposable test database required")
}

async fn actor(sql: &Client) -> i64 {
    let id: i64 = sql
        .query_one(
            "INSERT INTO tbg_origins.characters(world_id,mount_content_id)
        VALUES(1,'starter-mount') RETURNING character_id",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    sql.execute("INSERT INTO tbg_origins.character_locations(world_id,character_id,region_id,x_cm,z_cm,character_revision)
        VALUES(1,$1,2,0,0,1)",&[&id]).await.unwrap();
    id
}

fn player(id: i64, x: i32) -> Player {
    Player {
        id,
        x,
        z: 0,
        region: 2,
        epoch: 1,
        generation: 1,
        alive: true,
    }
}

fn make_round(h: &Arc<Hunting>, s: &Spawn, players: &[Player]) -> Round {
    Round {
        hunting: Arc::clone(h),
        spawns: vec![s.clone()],
        players: players.to_vec(),
    }
}

async fn receipt(sql: &Client, s: &Spawn) -> (i64, Option<i64>, i64) {
    let row = sql
        .query_one(
            "WITH matches AS (SELECT id,claimant FROM tbg_origins.ground_drops
        WHERE region_run_id=$1::text::uuid AND spawn_ordinal=$2 AND part=$3)
        SELECT count(*),min(claimant),(SELECT count(*) FROM tbg_origins.item_transactions t
        JOIN matches m ON t.operation_id=md5('tbg-ground-v1/'||m.id::text)::uuid
        WHERE t.reason='ground_pickup') FROM matches",
            &[&s.run, &s.ordinal, &s.part],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1), row.get(2))
}

async fn farmer_and_field_share_slots(
    client: &mut Client,
    admin: &Client,
    hunt: &Arc<Hunting>,
    seed: &Spawn,
) {
    use crate::persistence::farmers::{self, Request};
    let trader = actor(admin).await;
    let base = Request {
        character: trader,
        farmer: 1,
        operation: 0,
        revision: 0,
        give: [0, 2],
        take: [1, 1],
    };
    let start = farmers::perform(client, base).await.unwrap();
    let gathered = farmers::perform(
        client,
        Request {
            operation: 2,
            revision: start.revision,
            ..base
        },
    )
    .await
    .unwrap();
    assert_eq!((gathered.result, gathered.bag), (2, [2, 0, 0]));
    let round = || Round {
        hunting: Arc::clone(hunt),
        spawns: vec![],
        players: vec![player(trader, 0)],
    };
    let items = perform(client, round()).await.unwrap().remove(0).1.stacks;
    assert_eq!(
        items
            .iter()
            .map(|s| (s.item_id.as_str(), s.quantity))
            .collect::<Vec<_>>(),
        [("plant_fiber", 2)]
    );
    let herb = Spawn {
        reserved_for: None,
        ordinal: 4,
        item: "healing_herb".into(),
        quantity: 3,
        ..seed.clone()
    };
    perform(client, make_round(hunt, &herb, &[player(trader, 0)]))
        .await
        .unwrap();
    let merchant = Request {
        farmer: 2,
        give: [2, 1],
        take: [0, 2],
        ..base
    };
    let quote = farmers::perform(client, merchant).await.unwrap();
    assert_eq!(
        quote.bag,
        [2, 0, 3],
        "field herbs appear immediately in the merchant's quote"
    );
    let trade = Request {
        operation: 1,
        revision: quote.revision,
        ..merchant
    };
    let sold = farmers::perform(client, trade).await.unwrap();
    let replay = farmers::perform(client, trade).await.unwrap();
    assert_eq!((sold.result, sold.bag), (1, [0, 0, 4]));
    assert_eq!(
        (replay.result, replay.revision, replay.stock, replay.bag),
        (1, sold.revision, sold.stock, sold.bag)
    );
    let items = perform(client, round()).await.unwrap().remove(0).1.stacks;
    assert_eq!(
        items
            .iter()
            .map(|s| (s.item_id.as_str(), s.quantity))
            .collect::<Vec<_>>(),
        [("healing_herb", 4)]
    );
    let count:i64=admin.query_one("SELECT count(*) FROM tbg_origins.farmer_transfers WHERE character_id=$1 AND operation=1",&[&trader]).await.unwrap().get(0);
    assert_eq!(count, 1);
    assert_eq!(receipt(admin, &herb).await, (1, Some(trader), 1));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn concurrent_ground_claims_are_unique_prioritized_and_expire() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let migrator = config("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime = config("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    Database::migrate(&migrator, &Catalog::shipped().unwrap())
        .await
        .unwrap();
    Database::prepare_hunting(&migrator, &root).await.unwrap();
    let mut admin = migrator
        .connect(DatabasePurpose::Migrate, None)
        .await
        .unwrap();
    let mut blue = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();
    let mut green = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();
    let blue_pid: i32 = blue
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let green_pid: i32 = green
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    assert_ne!(blue_pid, green_pid);
    let low = actor(&admin).await;
    let high = actor(&admin).await;
    let run: String = admin
        .query_one("SELECT gen_random_uuid()::text", &[])
        .await
        .unwrap()
        .get(0);
    let spawn = Spawn {
        reserved_for: None,
        run,
        born: std::time::SystemTime::now(),
        ordinal: 1,
        part: 0,
        region: 2,
        x: 0,
        z: 0,
        item: "animal_bone".into(),
        quantity: 3,
        rarity: 0,
    };
    let hunt = Arc::new(Hunting::load(&root).unwrap());
    let one = make_round(&hunt, &spawn, &[player(high, 50), player(low, -50)]);
    let two = make_round(&hunt, &spawn, &[player(low, -50), player(high, 50)]);

    // Hold both writers at the same table before releasing them to compete.
    let barrier = admin.transaction().await.unwrap();
    barrier
        .batch_execute("LOCK TABLE tbg_origins.ground_drops IN SHARE MODE")
        .await
        .unwrap();
    let first = tokio::spawn(async move {
        perform(&mut blue, one).await.unwrap();
        blue
    });
    let second = tokio::spawn(async move { perform(&mut green, two).await.unwrap() });
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let count: i64 = barrier
                .query_one(
                    "SELECT count(DISTINCT pid) FROM pg_locks
              WHERE relation='tbg_origins.ground_drops'::regclass AND pid=ANY($1) AND NOT granted",
                    &[&vec![blue_pid, green_pid]],
                )
                .await
                .unwrap()
                .get(0);
            if count == 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    })
    .await
    .expect("both runtime backends must actually overlap");
    barrier.commit().await.unwrap();
    let mut client = first.await.unwrap();
    second.await.unwrap();
    assert_eq!(receipt(&admin, &spawn).await, (1, Some(low), 1));
    let view = perform(
        &mut client,
        make_round(&hunt, &spawn, &[player(high, 50), player(low, -50)]),
    )
    .await
    .unwrap();
    assert_eq!(receipt(&admin, &spawn).await, (1, Some(low), 1));
    for (p, inventory, visible) in view {
        assert!(visible.is_empty());
        let bones: u16 = inventory
            .stacks
            .iter()
            .filter(|s| s.item_id == "animal_bone")
            .map(|s| s.quantity)
            .sum();
        assert_eq!(bones, if p.id == low { 3 } else { 0 });
    }

    // Ten full distinct slots leave the nearer actor unable to accept pelt.
    admin.execute("UPDATE tbg_origins.character_progression SET inventory_capacity=10 WHERE world_id=1 AND character_id=$1",&[&low]).await.unwrap();
    admin.execute("INSERT INTO tbg_origins.inventory_slots(world_id,character_id,slot_index,item_id,quantity)
        SELECT 1,$1,idx::smallint,'wood',100 FROM generate_series(1,9) idx",&[&low]).await.unwrap();
    let pelt = Spawn {
        reserved_for: None,
        ordinal: 2,
        item: "capybara_pelt".into(),
        ..spawn.clone()
    };
    let both = [player(low, 5), player(high, 70)];
    perform(&mut client, make_round(&hunt, &pelt, &both))
        .await
        .unwrap();
    perform(&mut client, make_round(&hunt, &pelt, &both))
        .await
        .unwrap();
    assert_eq!(receipt(&admin, &pelt).await, (1, Some(high), 1));

    let mut short = Hunting::load(&root).unwrap();
    short.rules.lifetime_seconds = 1;
    let short = Arc::new(short);
    let expires = Spawn {
        reserved_for: None,
        born: std::time::SystemTime::now(),
        ordinal: 3,
        ..spawn
    };
    let view = perform(
        &mut client,
        make_round(&short, &expires, &[player(low, 450), player(high, 5000)]),
    )
    .await
    .unwrap();
    assert!(
        view.iter()
            .all(|(p, _, items)| items.len() == usize::from(p.id == low))
    );
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let view = perform(&mut client, make_round(&short, &expires, &both))
        .await
        .unwrap();
    assert!(view.iter().all(|(_, _, items)| items.is_empty()));
    assert_eq!(receipt(&admin, &expires).await, (1, None, 0));
    farmer_and_field_share_slots(&mut client, &admin, &hunt, &expires).await;
}

/// ADR-0067 C-O05: a guaranteed objective drop is reserved for its explorer; a nearer
/// explorer never takes it, the owner picks it up and the round reports the pickup.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn c_o05_reserved_quest_drops_go_only_to_their_explorer() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let migrator = config("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime = config("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    Database::migrate(&migrator, &Catalog::shipped().unwrap())
        .await
        .unwrap();
    Database::prepare_hunting(&migrator, &root).await.unwrap();
    let admin = migrator
        .connect(DatabasePurpose::Migrate, None)
        .await
        .unwrap();
    let mut client = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();
    let owner = actor(&admin).await;
    let other = actor(&admin).await;
    let run: String = admin
        .query_one("SELECT gen_random_uuid()::text", &[])
        .await
        .unwrap()
        .get(0);
    let hunt = Arc::new(Hunting::load(&root).unwrap());
    let drop = Spawn {
        reserved_for: Some(owner),
        run,
        born: std::time::SystemTime::now(),
        ordinal: 1,
        part: 64,
        region: 2,
        x: 0,
        z: 0,
        item: "capybara_pelt".into(),
        quantity: 1,
        rarity: 0,
    };
    // The other explorer stands on the drop; the owner is out of reach.
    let first = perform_settled(
        &mut client,
        make_round(&hunt, &drop, &[player(other, 0), player(owner, 5_000)]),
    )
    .await
    .unwrap();
    assert!(
        first.pickups.is_empty(),
        "nobody else may take a reserved drop"
    );
    assert_eq!(receipt(&admin, &drop).await, (1, None, 0));
    let second = perform_settled(
        &mut client,
        make_round(&hunt, &drop, &[player(other, 0), player(owner, 10)]),
    )
    .await
    .unwrap();
    assert_eq!(receipt(&admin, &drop).await, (1, Some(owner), 1));
    assert_eq!(second.pickups.len(), 1);
    assert_eq!(second.pickups[0].0, owner);
    assert_eq!(second.pickups[0].2, "capybara_pelt");
}
