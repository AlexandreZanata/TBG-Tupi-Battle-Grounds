//! ADR-0052 dinosaur commerce on disposable PostgreSQL through the real authority and wire
//! clients at the Grand Frontier Ranch: the migrate seed lists the first stock once, every
//! visitor sees the same stored individuals, a purchase in coins, materials or both transfers
//! that very individual with its genes and experience, a retry never charges twice, two buyers
//! never get one animal, refusals change nothing, a restart adds no stock, lazy restock stops
//! at capacity, and the bought animal rides after a reconnect. Coins reconcile at the end.
//! First, migration 1015 runs again over a pre-1015 world and keeps every animal, its genes
//! and its experience, and records how each one arrived. Run
//! with `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test dino_commerce_pg -- --ignored --test-threads=1`.

mod city_support;
mod ranch_support;

use city_support::*;
use std::time::Duration;
use tbg_world_backend::{persistence::MIGRATION_1015_SQL, pg_store::monetary::reconcile};
use tbg_world_protocol::{
    INSTANCE_ACTIVE, IntentKind, RanchAction, RanchBoard, RanchOffer, RanchPayment, RanchResult,
    ResultCode,
};
use tbg_world_server::{load_catalog, persistence::Database};

const RANCH: &str = "grand_ranch";

/// What storage says about one individual: owner, custody, genes and experience.
#[derive(Debug, PartialEq)]
struct Stored {
    owner: Option<i64>,
    ownership: String,
    genes: [i16; 4],
    experience: i64,
}

async fn stored(fx: &Fixture, instance: u64) -> Stored {
    let id = i64::try_from(instance).unwrap();
    let row = fx
        .sql
        .query_one(
            "SELECT m.owner_character_id, m.ownership, m.vitality, m.strength, m.resistance,
                    m.agility, COALESCE(e.experience, 0)
             FROM tbg_origins.mount_instances m
             LEFT JOIN tbg_origins.mount_instance_experience e USING (instance_id)
             WHERE m.instance_id = $1",
            &[&id],
        )
        .await
        .unwrap();
    Stored {
        owner: row.get(0),
        ownership: row.get(1),
        genes: [row.get(2), row.get(3), row.get(4), row.get(5)],
        experience: row.get(6),
    }
}

/// Listed animals and animals ever generated, per family.
async fn stock(fx: &Fixture, family: &str) -> (i64, i64) {
    let row = fx
        .sql
        .query_one(
            "SELECT (SELECT count(*) FROM tbg_origins.ranch_stock
                     WHERE ranch_id = $1 AND family = $2 AND state = 'listed'),
                    generated
             FROM tbg_origins.ranch_families WHERE ranch_id = $1 AND family = $2",
            &[&RANCH, &family],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1))
}

async fn bag(fx: &Fixture, who: i64, item: &str) -> i64 {
    fx.sql
        .query_one(
            "SELECT COALESCE(sum(quantity), 0)::bigint FROM tbg_origins.inventory_slots
             WHERE world_id = 1 AND character_id = $1 AND item_id = $2",
            &[&who, &item],
        )
        .await
        .unwrap()
        .get(0)
}

/// Bundle units in stacks the bag accepts (pelts stack to 50).
fn bundles(units: i32) -> Vec<(&'static str, i32)> {
    let mut goods = Vec::new();
    for (item, per, stack) in [
        ("wood", 4, 100),
        ("capybara_pelt", 4, 50),
        ("animal_bone", 2, 100),
    ] {
        let mut left = units * per;
        while left > 0 {
            goods.push((item, left.min(stack)));
            left -= stack;
        }
    }
    goods
}

/// Wait until the pushed board satisfies `ready`.
async fn board_until(client: &mut WireClient, ready: impl Fn(&RanchBoard) -> bool) -> RanchBoard {
    for _ in 0..100 {
        if let Some(board) = client.board.as_ref().filter(|b| ready(b)) {
            return board.clone();
        }
        client.drain(Duration::from_millis(100)).await;
    }
    panic!(
        "the ranch board never reached the expected state: {:?}",
        client.board
    );
}

fn family_offers<'a>(board: &'a RanchBoard, family: &str) -> Vec<&'a RanchOffer> {
    let index = board.families.iter().position(|f| f.key == family).unwrap();
    board
        .offers
        .iter()
        .filter(|o| usize::from(o.family) == index)
        .collect()
}

fn buy(instance: u64, price: u32, payment: RanchPayment) -> RanchAction {
    RanchAction::Buy {
        instance,
        price,
        payment,
    }
}

/// Undo migration 1015 and the ranch seed, as a database from before ADR-0052 looked.
const REWIND: &str = "
    DROP TABLE tbg_origins.ranch_receipts, tbg_origins.ranch_stock, tbg_origins.ranch_families,
        tbg_origins.mount_ownership_history, tbg_origins.mount_instance_experience;
    DELETE FROM tbg_origins.mount_instances WHERE ownership = 'stocked';
    ALTER TABLE tbg_origins.mount_instances DROP CONSTRAINT mount_instances_origin_check,
        DROP CONSTRAINT mount_instances_ownership_check,
        DROP CONSTRAINT mount_instances_custody_check;
    ALTER TABLE tbg_origins.mount_instances
        ADD CONSTRAINT mount_instances_origin_check
            CHECK (origin IN ('starter', 'legacy', 'grant')),
        ADD CONSTRAINT mount_instances_ownership_check
            CHECK (ownership IN ('owned', 'stabled', 'escrowed', 'transferred')),
        ADD CONSTRAINT mount_instances_check
            CHECK ((owner_character_id IS NULL) = (ownership IN ('escrowed', 'transferred')));
    DROP INDEX tbg_origins.mount_instances_owner;
    CREATE UNIQUE INDEX mount_instances_one_per_coat
        ON tbg_origins.mount_instances (world_id, owner_character_id, mount_content_id)
        WHERE owner_character_id IS NOT NULL;";

/// A veteran from before ADR-0052: starter experience in two places, a carnotaurus with
/// coat experience and an ankylosaurus that never earned any.
async fn veteran(fx: &Fixture) -> (i64, [i64; 3]) {
    let who: i64 = fx
        .sql
        .query_one(
            "INSERT INTO tbg_origins.characters (world_id, mount_content_id)
             VALUES (1, 'starter-mount') RETURNING character_id",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    fx.sql
        .batch_execute(&format!(
            "INSERT INTO tbg_origins.character_locations
                 (world_id, character_id, region_id, x_cm, z_cm, character_revision, experience)
             VALUES (1, {who}, 1, 0, 0, 1, 180);
             INSERT INTO tbg_origins.character_progression
                 (world_id, character_id, xp, active_mount_id, respawn_region_content_id)
             VALUES (1, {who}, 240, 'starter-mount', 'capital');
             INSERT INTO tbg_origins.mount_experience
                 (world_id, character_id, mount_content_id, experience)
             VALUES (1, {who}, 'carnotaurus-forest', 45);"
        ))
        .await
        .unwrap();
    let mut ids = [0; 3];
    for (slot, (coat, origin)) in [
        ("starter-mount", "starter"),
        ("carnotaurus-forest", "legacy"),
        ("ankylosaurus-moss", "legacy"),
    ]
    .into_iter()
    .enumerate()
    {
        ids[slot] = fx
            .sql
            .query_one(
                "INSERT INTO tbg_origins.mount_instances (world_id, owner_character_id,
                     mount_content_id, origin, generation_version, vitality, strength,
                     resistance, agility, seed, ownership)
                 VALUES (1, $1, $2, $3, 1, 61, 47, 52, 70,
                         sha256(convert_to($2 || '-veteran', 'UTF8')), 'owned')
                 RETURNING instance_id",
                &[&who, &coat, &origin],
            )
            .await
            .unwrap()
            .get(0);
    }
    (who, ids)
}

/// Hunt rewards in issuances the creature source accepts (at most 1000 each).
async fn fund(fx: &mut Fixture, who: i64, mut total: i64, label: &str) {
    let mut part = 0;
    while total > 0 {
        let amount = total.min(1000);
        fx.reward(who, amount, &format!("{label}:{part}")).await;
        total -= amount;
        part += 1;
    }
}

/// Grant owned individuals until the character holds `total`, as a long play history would.
async fn fill_roster(fx: &Fixture, who: i64, total: i64) {
    fx.sql
        .execute(
            "INSERT INTO tbg_origins.mount_instances (world_id, owner_character_id,
                 mount_content_id, origin, generation_version, vitality, strength, resistance,
                 agility, seed, ownership)
             SELECT 1, $1, 'starter-mount', 'grant', 1, 50, 50, 50, 50,
                    sha256(convert_to(g::text || '-' || $1::text, 'UTF8')), 'owned'
             FROM generate_series(1, $2 - (SELECT count(*) FROM tbg_origins.mount_instances
                  WHERE owner_character_id = $1 AND ownership IN ('owned', 'stabled'))) g",
            &[&who, &total],
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn adr0052_ranch_sells_each_stored_individual_once() {
    let catalog = load_catalog(content()).unwrap();
    let mut fx = Fixture::open(&catalog).await;
    let counter = place(&catalog, "city-grand-ranch");

    // Migration 1015 over a world from before ADR-0052 loses nothing.
    fx.sql.batch_execute(REWIND).await.unwrap();
    let (old, [starter, carnotaurus, ankylosaurus]) = veteran(&fx).await;
    fx.sql.batch_execute(MIGRATION_1015_SQL).await.unwrap();
    ranch_support::reject_occupied_titan_enclosures(&fx, &catalog, old).await;
    for (instance, experience) in [(starter, 240), (carnotaurus, 45), (ankylosaurus, 0)] {
        let kept = stored(&fx, u64::try_from(instance).unwrap()).await;
        assert_eq!(
            kept,
            Stored {
                owner: Some(old),
                ownership: "owned".to_owned(),
                genes: [61, 47, 52, 70],
                experience,
            }
        );
    }
    let arrivals: Vec<(i64, i32, String)> = fx
        .sql
        .query(
            "SELECT instance_id, sequence, cause FROM tbg_origins.mount_ownership_history
             WHERE to_character_id = $1 ORDER BY instance_id",
            &[&old],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect();
    assert_eq!(
        arrivals,
        vec![
            (starter, 1, "starter".to_owned()),
            (carnotaurus, 1, "legacy".to_owned()),
            (ankylosaurus, 1, "legacy".to_owned())
        ]
    );
    Database::prepare_hunting(&fx.migrator, content())
        .await
        .unwrap();

    // The migrate seed listed the first stock once; migrating again adds nothing.
    for (family, initial) in [
        ("raptor", 4),
        ("carnotaurus", 2),
        ("ankylosaurus", 2),
        ("parasaurolophus", 1),
        ("triceratops", 1),
        ("tyrannosaurus", 1),
        ("brontosaurus", 1),
    ] {
        assert_eq!(stock(&fx, family).await, (initial, initial), "{family}");
    }
    Database::prepare_hunting(&fx.migrator, content())
        .await
        .unwrap();
    assert_eq!(stock(&fx, "raptor").await, (4, 4));

    let issuer = Database::open(&fx.runtime, &catalog).await.unwrap();
    let tokens = [token(), token(), token(), token()];
    let mut who = Vec::new();
    for t in &tokens {
        let issued = issuer.issue_credential(t, LIFETIME).await.unwrap();
        who.push(number(issued.character));
    }
    drop(issuer);
    let (a, b, c, buyer) = (who[0], who[1], who[2], who[3]);
    for id in [a, b, c, buyer] {
        fx.place(id, counter).await;
    }
    fund(&mut fx, a, 4000, "adr0052:a").await;
    fund(&mut fx, b, 4000, "adr0052:b").await;
    fund(&mut fx, buyer, 14_000, "adr0052:titans").await;
    fx.give(
        buyer,
        &[
            ("reinforced_leather", 9),
            ("metal_plate", 2),
            ("metal_fittings", 6),
            ("treated_wood", 3),
        ],
    )
    .await;
    fx.sql
        .execute(
            "UPDATE tbg_origins.character_progression SET xp = 5000 WHERE character_id = $1",
            &[&buyer],
        )
        .await
        .unwrap();
    fx.give(b, &bundles(90)).await;
    fx.give(a, &bundles(45)).await;

    let mut server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, tokens[0], &catalog).await;
    let mut bruno = WireClient::enter(server.gameplay_addr, tokens[1], &catalog).await;
    let mut carla = WireClient::enter(server.gameplay_addr, tokens[2], &catalog).await;

    // Every visitor holds the same board, built from the stored individuals.
    let board = board_until(&mut alice, |b| b.offers.len() == 12).await;
    assert_eq!(
        board_until(&mut bruno, |b| b.offers.len() == 12).await,
        board
    );
    assert_eq!(board.families.len(), 7);
    assert!(board.families.iter().all(|family| family.open));
    assert_eq!(
        board
            .families
            .iter()
            .map(|family| usize::from(family.capacity))
            .sum::<usize>(),
        tbg_world_protocol::MAX_RANCH_OFFERS,
    );
    for offer in &board.offers {
        let genes = stored(&fx, offer.instance).await.genes;
        assert_eq!(genes.map(|g| g as u8), offer.genes, "{}", offer.instance);
    }
    let raptors = family_offers(&board, "raptor");
    let slotted = raptors.iter().filter(|o| !o.slot.is_empty()).count();
    assert_eq!(
        (raptors.len(), slotted),
        (4, 3),
        "three exhibit slots, one paddock"
    );

    // A purchase in coins hands over the very individual, unchanged.
    let (code, view) = alice.ranch(0, RanchAction::Inspect).await;
    assert_eq!(
        (code, view.result, view.revision),
        (ResultCode::Accepted, RanchResult::Ready, 1)
    );
    assert_eq!(view.wallet, 4000);
    let first = raptors[0].clone();
    let before = stored(&fx, first.instance).await;
    assert_eq!((before.owner, before.ownership.as_str()), (None, "stocked"));
    let (code, view) = alice
        .ranch(1, buy(first.instance, first.price, RanchPayment::Coins))
        .await;
    assert_eq!(
        (code, view.result),
        (ResultCode::Accepted, RanchResult::Applied)
    );
    let receipt = view.receipt.clone().unwrap();
    assert_eq!(
        (receipt.instance, receipt.coins, receipt.units),
        (first.instance, first.price, 0)
    );
    assert_eq!(view.wallet, 4000 - u64::from(first.price));
    assert_eq!(fx.wallet(a).await, 4000 - i64::from(first.price));
    let after = stored(&fx, first.instance).await;
    assert_eq!((after.owner, after.ownership.as_str()), (Some(a), "owned"));
    assert_eq!(
        (after.genes, after.experience),
        (before.genes, before.experience)
    );
    let history: Vec<(i32, Option<i64>, String)> = fx
        .sql
        .query(
            "SELECT sequence, to_character_id, cause FROM tbg_origins.mount_ownership_history
             WHERE instance_id = $1 ORDER BY sequence",
            &[&i64::try_from(first.instance).unwrap()],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2)))
        .collect();
    assert_eq!(
        history,
        vec![
            (1, None, "ranch_stock".to_owned()),
            (2, Some(a), "ranch_purchase".to_owned())
        ]
    );

    // A retry replays its receipt and charges nothing; other terms under it conflict.
    let (code, replay) = alice
        .ranch(1, buy(first.instance, first.price, RanchPayment::Coins))
        .await;
    assert_eq!(
        (code, replay.result),
        (ResultCode::Accepted, RanchResult::Applied)
    );
    assert_eq!(replay.receipt, Some(receipt));
    assert_eq!(fx.wallet(a).await, 4000 - i64::from(first.price));
    let other = raptors[1].clone();
    let (_, conflict) = alice
        .ranch(1, buy(other.instance, other.price, RanchPayment::Coins))
        .await;
    assert_eq!(conflict.result, RanchResult::Conflict);
    assert_eq!(stored(&fx, other.instance).await.owner, None);

    // A sold animal leaves every board; the paddock raptor takes the freed slot.
    let board = board_until(&mut bruno, |b| {
        b.offers.iter().all(|o| o.instance != first.instance)
    })
    .await;
    let raptors = family_offers(&board, "raptor");
    assert_eq!(raptors.len(), 3);
    assert!(raptors.iter().all(|o| !o.slot.is_empty()));
    let (_, sold) = bruno
        .ranch(1, buy(first.instance, first.price, RanchPayment::Coins))
        .await;
    assert_eq!(sold.result, RanchResult::Sold);
    assert_eq!(fx.wallet(b).await, 4000);

    // A stale price, an empty wallet and an empty bag refuse and change nothing.
    let carno = family_offers(&board, "carnotaurus")[0].clone();
    let (_, changed) = bruno
        .ranch(1, buy(carno.instance, carno.price - 1, RanchPayment::Coins))
        .await;
    assert_eq!(changed.result, RanchResult::OfferChanged);
    let (_, broke) = carla
        .ranch(1, buy(carno.instance, carno.price, RanchPayment::Coins))
        .await;
    assert_eq!(broke.result, RanchResult::InsufficientFunds);
    let (_, empty) = carla
        .ranch(1, buy(carno.instance, carno.price, RanchPayment::Materials))
        .await;
    assert_eq!(empty.result, RanchResult::MissingItems);
    assert_eq!(stored(&fx, carno.instance).await.ownership, "stocked");

    // Materials alone: the exact bundle units leave the bag, no coin moves.
    let ankylo = family_offers(&board, "ankylosaurus")[0].clone();
    let wood = bag(&fx, b, "wood").await;
    let (code, paid) = bruno
        .ranch(
            1,
            buy(ankylo.instance, ankylo.price, RanchPayment::Materials),
        )
        .await;
    assert_eq!(
        (code, paid.result),
        (ResultCode::Accepted, RanchResult::Applied)
    );
    let units = i64::from(ankylo.units);
    assert_eq!(units, (i64::from(ankylo.price) + 29) / 30);
    assert_eq!(bag(&fx, b, "wood").await, wood - 4 * units);
    assert_eq!(fx.wallet(b).await, 4000);
    assert_eq!(stored(&fx, ankylo.instance).await.owner, Some(b));

    // Mixed: half the bundle units and the coin remainder.
    let pelts = bag(&fx, a, "capybara_pelt").await;
    let (_, mixed) = alice
        .ranch(2, buy(carno.instance, carno.price, RanchPayment::Mixed))
        .await;
    assert_eq!(mixed.result, RanchResult::Applied);
    assert_eq!(
        u32::from(carno.mixed_units) * 30 + carno.mixed_coins,
        carno.price
    );
    assert_eq!(
        bag(&fx, a, "capybara_pelt").await,
        pelts - 4 * i64::from(carno.mixed_units)
    );
    let spent = i64::from(first.price) + i64::from(carno.mixed_coins);
    assert_eq!(fx.wallet(a).await, 4000 - spent);

    // Two buyers at once: exactly one gets the animal, the other is told it is sold.
    let board = board_until(&mut alice, |b| {
        b.offers.iter().all(|o| o.instance != carno.instance)
    })
    .await;
    let contested = family_offers(&board, "raptor")[0].clone();
    let (alice_try, bruno_try) = tokio::join!(
        alice.ranch(
            3,
            buy(contested.instance, contested.price, RanchPayment::Coins)
        ),
        bruno.ranch(
            2,
            buy(contested.instance, contested.price, RanchPayment::Coins)
        ),
    );
    let mut results = [alice_try.1.result, bruno_try.1.result];
    results.sort_by_key(|r| *r as u8);
    assert_eq!(results, [RanchResult::Applied, RanchResult::Sold]);
    let receipts: i64 = fx
        .sql
        .query_one(
            "SELECT count(*) FROM tbg_origins.ranch_receipts WHERE instance_id = $1",
            &[&i64::try_from(contested.instance).unwrap()],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(receipts, 1);

    // A full roster refuses before anything is charged.
    fill_roster(&fx, c, 16).await;
    fund(&mut fx, c, 2000, "adr0052:c").await;
    let spare = family_offers(&board, "raptor")[1].clone();
    let (_, full) = carla
        .ranch(1, buy(spare.instance, spare.price, RanchPayment::Coins))
        .await;
    assert_eq!(full.result, RanchResult::RosterFull);
    assert_eq!(fx.wallet(c).await, 2000);

    // The bought raptor joins the live roster where its buyer stands: nothing teleports, and
    // it is chosen at Casa da Montaria like any owned mount.
    alice.drain(Duration::from_millis(300)).await;
    let rows = &alice.stable.as_ref().unwrap().individuals;
    let bought_row = rows
        .iter()
        .find(|r| r.instance_id == first.instance)
        .cloned()
        .expect("the bought raptor in the live roster");
    let (code, _) = alice
        .request(IntentKind::SelectIndividual {
            instance_id: first.instance,
        })
        .await;
    assert_eq!(code, ResultCode::RuleRejected, "away from Casa da Montaria");

    // A restart lists nothing new; the purchase survives a reconnect and rides. Stock is
    // numbered when bred, before this explorer's starter: the bought raptor neither takes the
    // starter's place at login nor the starter coat's legacy experience.
    let listed = [stock(&fx, "raptor").await, stock(&fx, "carnotaurus").await];
    let alice_starter: i64 = fx
        .sql
        .query_one(
            "SELECT min(instance_id) FROM tbg_origins.mount_instances
             WHERE owner_character_id = $1 AND origin <> 'ranch'
               AND mount_content_id = 'starter-mount'",
            &[&a],
        )
        .await
        .unwrap()
        .get(0);
    assert!(i64::try_from(first.instance).unwrap() < alice_starter);
    fx.sql
        .execute(
            "UPDATE tbg_origins.character_progression SET xp = 5000 WHERE character_id = $1",
            &[&a],
        )
        .await
        .unwrap();
    drop((alice, bruno, carla));
    let stable = place(&catalog, "mount-stable");
    server = restart(server, &fx, &[(a, stable), (b, counter)]).await;
    assert_eq!(
        [stock(&fx, "raptor").await, stock(&fx, "carnotaurus").await],
        listed
    );
    let mut alice = WireClient::enter(server.gameplay_addr, tokens[0], &catalog).await;
    let mut bruno = WireClient::enter(server.gameplay_addr, tokens[1], &catalog).await;
    alice.drain(Duration::from_millis(300)).await;
    let rows = &alice.stable.as_ref().unwrap().individuals;
    let row = rows
        .iter()
        .find(|r| r.instance_id == first.instance)
        .expect("the bought raptor after a reconnect");
    assert_eq!(row.genes.map(i16::from), before.genes);
    assert_eq!(
        (row.level, row.earned),
        (bought_row.level, bought_row.earned)
    );
    let active = rows.iter().find(|r| r.flags & INSTANCE_ACTIVE != 0);
    assert_eq!(
        active.map(|r| r.instance_id),
        Some(u64::try_from(alice_starter).unwrap())
    );
    let (code, _) = alice
        .request(IntentKind::SelectIndividual {
            instance_id: first.instance,
        })
        .await;
    assert_eq!(code, ResultCode::Accepted);

    // Lazy restock: three elapsed intervals add at most up to capacity, once.
    let (raptors_now, generated) = stock(&fx, "raptor").await;
    fx.sql
        .execute(
            "UPDATE tbg_origins.ranch_families
             SET next_restock_at = clock_timestamp() - interval '2 hours'
             WHERE ranch_id = $1 AND family = 'raptor'",
            &[&RANCH],
        )
        .await
        .unwrap();
    let revision = board_until(&mut bruno, |_| true).await.revision;
    bruno.ranch(0, RanchAction::Inspect).await;
    let added = (6 - raptors_now).min(3);
    assert_eq!(
        stock(&fx, "raptor").await,
        (raptors_now + added, generated + added)
    );
    let board = board_until(&mut bruno, |b| b.revision > revision).await;
    assert_eq!(
        family_offers(&board, "raptor").len() as i64,
        raptors_now + added
    );
    // Asking again forces nothing.
    bruno.ranch(0, RanchAction::Inspect).await;
    assert_eq!(
        stock(&fx, "raptor").await,
        (raptors_now + added, generated + added)
    );

    let mut explorer = WireClient::enter(server.gameplay_addr, tokens[3], &catalog).await;
    let titans = ranch_support::buy_titans(&fx, &mut explorer, buyer).await;
    drop((alice, bruno, explorer));
    let artisan = place(&catalog, "city-mount-artisan");
    server = restart(server, &fx, &[(buyer, artisan)]).await;
    let mut explorer = WireClient::enter(server.gameplay_addr, tokens[3], &catalog).await;
    ranch_support::craft_saddles(&mut explorer).await;
    drop(explorer);
    server = restart(server, &fx, &[(buyer, stable)]).await;
    let mut explorer = WireClient::enter(server.gameplay_addr, tokens[3], &catalog).await;
    ranch_support::equip_and_mount_titans(&mut explorer, &titans).await;
    let ledger = reconcile(&fx.sql, 1).await.unwrap();
    assert!(ledger.clean(), "{ledger:?}");
    drop(explorer);
    assert!(server.shutdown().await.unwrap().clean);
}
