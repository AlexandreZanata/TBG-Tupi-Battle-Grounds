//! Exercise replay, owner isolation, weapon migration and durable item identity against PostgreSQL.
use super::*;
use crate::persistence::{Database, DatabaseConfig, DatabasePurpose};
use std::{path::Path, time::Duration};
use tbg_world_core::content::Catalog;
use tbg_world_protocol::WEAPON_IN_VAULT;

fn connection(variable: &str, role: DatabasePurpose) -> DatabaseConfig {
    DatabaseConfig::parse_test(
        &std::env::var(variable).expect("run the disposable fixture"),
        role,
    )
    .unwrap()
}

async fn request(db: &Database, who: i64, revision: u64, action: VaultAction) -> VaultView {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    db.try_vault(Request {
        character: who,
        epoch: 7,
        weapons: 0,
        revision,
        action,
        wear: Vec::new(),
        hunting: Arc::new(Hunting::load(&root).unwrap()),
    })
    .unwrap()
    .await
    .unwrap()
    .unwrap()
}
#[tokio::test]
#[ignore = "requires the isolated Origins PostgreSQL fixture"]
async fn vault_transfers_replay_and_survive_relogin() {
    let migrator = connection("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime = connection("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let catalog = Catalog::shipped().unwrap();
    Database::migrate(&migrator, &catalog).await.unwrap();
    let db = Database::open_authority(&runtime, &catalog).await.unwrap();
    let mut token = [0; 32];
    getrandom::fill(&mut token).unwrap();
    let mut other = [0; 32];
    getrandom::fill(&mut other).unwrap();
    let who = db
        .issue_credential(&token, Duration::from_secs(90))
        .await
        .unwrap()
        .character
        .get() as i64;
    let neighbor = db
        .issue_credential(&other, Duration::from_secs(90))
        .await
        .unwrap()
        .character
        .get() as i64;
    let admin = migrator
        .connect(DatabasePurpose::Migrate, None)
        .await
        .unwrap();
    admin.execute("UPDATE tbg_origins.character_balances SET balance=70 WHERE world_id=1 AND character_id=$1",&[&who]).await.unwrap();
    Database::prepare_hunting(&migrator, &root).await.unwrap();
    // ECO04: the legacy entitlement (two carried, all seven owned) became seven bound instances,
    // and converting again creates nothing.
    Database::prepare_hunting(&migrator, &root).await.unwrap();
    let owned: i64 = admin
        .query_one(
            "SELECT count(*) FROM tbg_origins.item_instances
             WHERE owner_character_id = $1 AND origin = 'legacy' AND bound",
            &[&who],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(owned, 7);
    let first = request(&db, who, 0, VaultAction::Inspect).await;
    assert_eq!(
        (first.carried_weapons, first.stored_weapons, first.wallet),
        (3, 124, 70)
    );
    assert_eq!(first.weapons.len(), 7);
    assert_eq!(
        request(&db, who, first.revision, VaultAction::WithdrawWeapon(5))
            .await
            .result,
        VaultResult::Rejected
    );
    let deposit = request(&db, who, first.revision, VaultAction::DepositWeapon(1)).await;
    assert_eq!((deposit.carried_weapons, deposit.stored_weapons), (1, 126));
    let replay = request(&db, who, first.revision, VaultAction::DepositWeapon(1)).await;
    assert_eq!(replay, deposit);
    assert_eq!(
        request(&db, who, first.revision, VaultAction::DepositWeapon(0))
            .await
            .result,
        VaultResult::Stale
    );
    assert_eq!(db.authenticate(&token).await.unwrap().carried_weapons, 1);
    let coins = request(&db, who, deposit.revision, VaultAction::DepositCoins(27)).await;
    assert_eq!(
        (coins.result, coins.wallet, coins.stored_coins),
        (VaultResult::Applied, 43, 27)
    );
    assert_eq!(
        request(&db, who, deposit.revision, VaultAction::DepositCoins(27)).await,
        coins
    );
    let own = request(&db, neighbor, 0, VaultAction::Inspect).await;
    assert_eq!((own.stored_coins, own.carried_weapons), (0, 3));
    assert_eq!(
        request(&db, neighbor, own.revision, VaultAction::WithdrawCoins(1))
            .await
            .result,
        VaultResult::Rejected
    );
    let withdraw = request(&db, who, coins.revision, VaultAction::WithdrawCoins(8)).await;
    assert_eq!((withdraw.wallet, withdraw.stored_coins), (51, 19));
    assert_eq!(db.authenticate(&token).await.unwrap().wallet.balance, 51);
    let asset:String=admin.query_one("INSERT INTO tbg_origins.item_instances(instance_id,world_id,item_id,owner_character_id,location_kind,location_ref,durability,max_durability,upgrade_level,bound)
        VALUES(gen_random_uuid(),1,'mosquete_cacador_alfa',$1,'Inventory',$1::bigint::text,9,210,3,true) RETURNING instance_id::text",&[&who]).await.unwrap().get(0);
    admin.execute("INSERT INTO tbg_origins.inventory_slots(world_id,character_id,slot_index,item_id,quantity,instance_id) VALUES(1,$1,3,'mosquete_cacador_alfa',1,$2::text::uuid)",&[&who,&asset]).await.unwrap();
    let stale = request(&db, who, withdraw.revision, VaultAction::DepositItem(3)).await;
    assert_eq!(stale.result, VaultResult::Stale);
    assert_eq!(stale.carried_weapons, 33);
    let bag = request(&db, who, stale.revision, VaultAction::DepositItem(3)).await;
    assert_eq!(bag.bag.len(), 1, "the converted crossbow stays on the belt");
    // Two muskets now: the converted one and this one, told apart by their instances.
    let stored = bag
        .weapons
        .iter()
        .find(|c| armory::instance_text(c.instance) == asset)
        .unwrap();
    assert_eq!(
        (stored.place, stored.upgrade, stored.durability),
        (WEAPON_IN_VAULT, 3, 9)
    );
    let stored_before = bag.storage.len();
    let restored = request(
        &db,
        who,
        bag.revision,
        VaultAction::WithdrawItem(stored.slot),
    )
    .await;
    assert_eq!(
        (
            restored.carried_weapons,
            restored.storage.len(),
            restored.bag.len()
        ),
        (33, stored_before - 1, 2)
    );
    let row=admin.query_one("SELECT location_kind,durability,upgrade_level,bound FROM tbg_origins.item_instances WHERE instance_id=$1::text::uuid",&[&asset]).await.unwrap();
    assert_eq!(
        (
            row.get::<_, String>(0),
            row.get::<_, i32>(1),
            row.get::<_, i16>(2),
            row.get::<_, bool>(3)
        ),
        ("Inventory".to_owned(), 9, 3, true)
    );
    assert_eq!(db.authenticate(&token).await.unwrap().carried_weapons, 33);
}
