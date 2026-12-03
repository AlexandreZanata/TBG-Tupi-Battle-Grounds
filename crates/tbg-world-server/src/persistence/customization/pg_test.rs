//! Verify C016/BE004 bag swaps, replay, and permanent collection on isolated PostgreSQL.

use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use tbg_world_backend::ids::Uuid128;
use tbg_world_core::content::Catalog;
use tokio_postgres::Client;

use super::{Action, Change, Reply, Request, Slot, Status, execute, load_all};
use crate::persistence::{Database, DatabaseConfig, DatabasePurpose};

fn config(variable: &str, purpose: DatabasePurpose) -> DatabaseConfig {
    let url = std::env::var(variable).expect("start scripts/origins-db-fixture.sh");
    DatabaseConfig::parse_test(&url, purpose).expect("disposable PostgreSQL required")
}

async fn seed_character(admin: &mut Client) -> (i64, u128, u128, u128) {
    let tx = admin.transaction().await.unwrap();
    let actor: i64 = tx
        .query_one(
            "INSERT INTO tbg_origins.characters(world_id,mount_content_id)
         VALUES(1,'starter-mount') RETURNING character_id",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    tx.execute(
        "INSERT INTO tbg_origins.character_locations
            (world_id,character_id,region_id,x_cm,z_cm,character_revision)
         VALUES(1,$1,1,0,0,1)",
        &[&actor],
    )
    .await
    .unwrap();
    super::super::ground::goods::lock(&tx, actor).await.unwrap();
    tx.execute(
        "INSERT INTO tbg_origins.mount_experience (world_id,character_id,mount_content_id,experience)
         VALUES(1,$1,'starter-mount',500),(1,$1,'carnotaurus-forest',70)",
        &[&actor],
    ).await.unwrap();
    let original = tack(&tx, actor, "raptor_saddle", 0, 180).await;
    let reinforced = tack(&tx, actor, "reinforced_saddle", 1, 240).await;
    let carnotaurus = tack(&tx, actor, "carnotaurus_saddle", 3, 220).await;
    tx.execute(
        "INSERT INTO tbg_origins.inventory_slots (world_id,character_id,slot_index,item_id,quantity)
         VALUES(1,$1,2,'raptor_ember_skin',2)",
        &[&actor],
    ).await.unwrap();
    tx.commit().await.unwrap();
    (actor, original, reinforced, carnotaurus)
}

async fn tack(
    tx: &tokio_postgres::Transaction<'_>,
    actor: i64,
    item: &str,
    slot: i16,
    durability: i32,
) -> u128 {
    let instance = Uuid128::random_v4().unwrap();
    let key = instance.to_hyphenated();
    tx.execute(
        "INSERT INTO tbg_origins.item_instances
            (instance_id,world_id,item_id,owner_character_id,location_kind,location_ref,durability,max_durability)
         VALUES($1::text::uuid,1,$2,$3,'Inventory',$4,$5,$5)",
        &[&key,&item,&actor,&format!("char:{actor}:slot:{slot}"),&durability],
    ).await.unwrap();
    tx.execute(
        "INSERT INTO tbg_origins.inventory_slots
            (world_id,character_id,slot_index,item_id,quantity,instance_id)
         VALUES(1,$1,$2,$3,1,$4::text::uuid)",
        &[&actor, &slot, &item, &key],
    )
    .await
    .unwrap();
    u128::from_be_bytes(instance.0)
}

fn operation() -> u128 {
    let milliseconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    u128::from_be_bytes(Uuid128::v7_at(milliseconds).unwrap().0)
}

fn saddle(id: u128, item: &str, required_level: u8) -> Change {
    Change::Equip {
        slot: Slot::Saddle,
        instance: id,
        item: item.into(),
        required_level,
    }
}

async fn change(
    client: &mut Client,
    actor: i64,
    mount: &str,
    operation: u128,
    revision: u64,
    change: Change,
) -> Reply {
    execute(
        client,
        Request {
            character: actor,
            mount: mount.into(),
            action: Action::Change {
                operation,
                revision,
                change,
                denial: None,
            },
        },
    )
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn c016_be004_mount_swaps_and_skin_unlocks_survive_replay() {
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
    let mut a = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();
    let mut b = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();
    let (actor, original, reinforced, carnotaurus) = seed_character(&mut admin).await;
    let mount = "starter-mount";
    assert!(load_all(&a, actor).await.unwrap().is_empty());
    let skin = Some("raptor_ember".to_owned());
    let locked = change(
        &mut a,
        actor,
        mount,
        operation(),
        1,
        Change::Skin { skin: skin.clone() },
    )
    .await;
    assert_eq!(
        (locked.status, locked.state.revision),
        (Status::SkinLocked, 1)
    );

    let rejected = change(
        &mut a,
        actor,
        mount,
        operation(),
        1,
        saddle(original, "raptor_saddle", 2),
    )
    .await;
    assert_eq!(
        (rejected.status, rejected.state.revision),
        (Status::Level, 1)
    );
    let installed = change(
        &mut a,
        actor,
        mount,
        operation(),
        1,
        saddle(original, "raptor_saddle", 1),
    )
    .await;
    assert_eq!(
        (installed.status, installed.state.revision),
        (Status::Applied, 2)
    );
    admin.execute(
        "INSERT INTO tbg_origins.inventory_slots (world_id,character_id,slot_index,item_id,quantity)
         SELECT 1,$1,idx,'wood',1 FROM generate_series(0,29) AS idx ON CONFLICT DO NOTHING",
        &[&actor],
    ).await.unwrap();
    let full = change(
        &mut a,
        actor,
        mount,
        operation(),
        2,
        Change::Unequip { slot: Slot::Saddle },
    )
    .await;
    assert_eq!(
        (full.status, full.state.revision),
        (Status::InventoryFull, 2)
    );

    let swap = operation();
    let original_text = crate::persistence::uuid_text(original);
    for client in [&mut a, &mut b] {
        let result = change(
            client,
            actor,
            mount,
            swap,
            2,
            saddle(reinforced, "reinforced_saddle", 1),
        )
        .await;
        assert_eq!(
            (result.status, result.state.revision, result.bag.len()),
            (Status::Applied, 3, 30)
        );
        assert_eq!(result.state.equipment[0].item, "reinforced_saddle");
        assert!(
            result
                .bag
                .iter()
                .any(|item| item.instance.as_deref() == Some(original_text.as_str()))
        );
    }
    let conflict = change(
        &mut a,
        actor,
        mount,
        swap,
        2,
        saddle(original, "raptor_saddle", 1),
    )
    .await;
    assert_eq!(conflict.status, Status::Conflict);
    let duplicate = change(
        &mut a,
        actor,
        "carnotaurus-forest",
        operation(),
        1,
        saddle(reinforced, "reinforced_saddle", 1),
    )
    .await;
    assert_eq!(duplicate.status, Status::ItemUnavailable);

    let unlock = Change::Unlock {
        skin: "raptor_ember".into(),
        item: "raptor_ember_skin".into(),
    };
    let (one, other) = tokio::join!(
        change(&mut a, actor, mount, operation(), 3, unlock.clone()),
        change(&mut b, actor, mount, operation(), 3, unlock),
    );
    assert!(matches!(
        (one.status, other.status),
        (Status::Applied, Status::AlreadyUnlocked) | (Status::AlreadyUnlocked, Status::Applied)
    ));
    let item = other
        .bag
        .iter()
        .find(|item| item.item == "raptor_ember_skin")
        .unwrap();
    assert_eq!(item.quantity, 1);
    let active = change(
        &mut a,
        actor,
        mount,
        operation(),
        3,
        Change::Skin { skin: skin.clone() },
    )
    .await;
    assert_eq!(
        (active.status, active.state.revision, active.state.skin),
        (Status::Applied, 4, skin.clone())
    );
    let alternate = change(
        &mut a,
        actor,
        "carnotaurus-forest",
        operation(),
        1,
        saddle(carnotaurus, "carnotaurus_saddle", 1),
    )
    .await;
    assert_eq!(alternate.status, Status::Applied);
    assert!(alternate.state.skin.is_none());

    let reconnected = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();
    let mounts = load_all(&reconnected, actor).await.unwrap();
    assert_eq!(mounts.len(), 2);
    assert_eq!(mounts[0].equipment[0].item, "carnotaurus_saddle");
    assert!(mounts[0].skin.is_none());
    assert_eq!(
        (mounts[1].mount.as_str(), mounts[1].skin.as_ref()),
        (mount, skin.as_ref())
    );
    assert_eq!(mounts[1].equipment[0].item, "reinforced_saddle");
    let (xp, burns) = admin.query_one(
        "SELECT (SELECT sum(experience)::bigint FROM tbg_origins.mount_experience WHERE world_id=1 AND character_id=$1),
                (SELECT count(*) FROM tbg_origins.item_transactions
                     WHERE world_id=1 AND character_id=$1 AND reason='mount_skin_unlock')",
        &[&actor],
    ).await.map(|row| (row.get::<_, i64>(0),row.get::<_, i64>(1))).unwrap();
    assert_eq!((xp, burns), (570, 1));
    admin.execute(
        "INSERT INTO tbg_origins.inventory_slots (world_id,character_id,slot_index,item_id,quantity)
         VALUES(1,$1,3,'wood',1)",
        &[&actor],
    ).await.unwrap();
    let failed_reset = change(&mut a, actor, mount, operation(), 4, Change::Restore).await;
    assert_eq!(failed_reset.status, Status::InventoryFull);
    assert_eq!(failed_reset.state.skin, skin);
    assert_eq!(failed_reset.state.equipment[0].item, "reinforced_saddle");

    admin.execute(
        "DELETE FROM tbg_origins.inventory_slots WHERE world_id=1 AND character_id=$1 AND slot_index=29 AND item_id='wood'",
        &[&actor],
    ).await.unwrap();
    let reset = change(&mut a, actor, mount, operation(), 4, Change::Restore).await;
    assert_eq!((reset.status, reset.state.revision), (Status::Applied, 5));
    assert!(reset.state.skin.is_none() && reset.state.equipment.is_empty());
    assert!(
        reset
            .bag
            .iter()
            .any(|item| item.item == "reinforced_saddle")
    );

    let reconciled = tbg_world_backend::pg_store::wallet::reconcile_sql(&admin, 1)
        .await
        .unwrap();
    assert_eq!(reconciled.duplicate_live_instances, 0);
}
