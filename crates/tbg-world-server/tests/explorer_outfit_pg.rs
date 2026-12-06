//! ADR-0056 explorer equipment on disposable PostgreSQL through the real authority and two wire
//! clients: wear crafted once as signed instances at the outfitter (replay), worn only on foot
//! in the slots its kind fits (overlapping pieces return to the bag, a reserved piece stays), a
//! bag that grows with a backpack and refuses to shrink over items, dyes only where a piece
//! takes one, the bonuses on the explorer's own life, the attire another player receives
//! outside snapshots, family upgrades and repairs of a worn piece, an outfit kept across a
//! restart, and fees that only move coins.
//! Run with
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test explorer_outfit_pg -- --ignored`.

mod city_support;

use std::time::Duration;

use city_support::*;
use tbg_world_backend::pg_store::monetary::reconcile;
use tbg_world_core::walking_step;
use tbg_world_protocol::{
    CraftAction, CraftResult, CraftView, IntentKind, OutfitAction, OutfitResult, OutfitView,
    ResultCode, ServerMsg, WEAR_IN_BAG, WEAR_WORN, WearCard,
};
use tbg_world_server::{load_catalog, persistence::Database};
use tokio::time::timeout;

const CHEST: u8 = 1;
const LEGS: u8 = 5;
const BACKPACK: u8 = 9;
const RING_LEFT: u8 = 11;

fn recipe(view: &CraftView, output: &str) -> u8 {
    view.recipes
        .iter()
        .position(|r| r.output.item_id == output)
        .unwrap() as u8
}

fn bag<'a>(view: &'a OutfitView, item: &str) -> &'a WearCard {
    view.bag.iter().find(|c| c.item_id == item).unwrap()
}

fn worn<'a>(view: &'a OutfitView, slot: u8) -> &'a WearCard {
    view.worn.iter().find(|c| c.slot == slot).unwrap()
}

fn instance(text: &str) -> [u8; 16] {
    u128::from_str_radix(&text.replace('-', ""), 16)
        .unwrap()
        .to_be_bytes()
}

async fn capacity(fx: &Fixture, who: i64) -> i16 {
    fx.sql
        .query_one(
            "SELECT inventory_capacity FROM tbg_origins.character_progression
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .unwrap()
        .get(0)
}

/// An outfit request once the explorer stands on foot: climbing off is refused without a view,
/// so it is asked again.
async fn dress(client: &mut WireClient, revision: u64, action: OutfitAction) -> OutfitView {
    timeout(Duration::from_secs(15), async {
        loop {
            let kind = IntentKind::Outfit { revision, action };
            if let (_, Some(ServerMsg::Outfit(view))) = client.request(kind).await {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    })
    .await
    .expect("the outfit answers on foot")
}

/// Wait until the explorer's own row shows `want` as its maximum life.
async fn own_max_hp(client: &mut WireClient, want: u16) {
    let me = (
        client.begin.self_entity_id,
        client.begin.self_entity_generation,
    );
    timeout(Duration::from_secs(15), async {
        loop {
            match receive(&mut client.socket).await {
                ServerMsg::Snapshot(s)
                    if s.rows
                        .iter()
                        .any(|r| (r.entity_id, r.entity_generation) == me && r.max_hp == want) =>
                {
                    return;
                }
                ServerMsg::Outfit(view) => client.outfit = Some(view),
                ServerMsg::Attire(notice) => client.attires.push(notice),
                _ => {}
            }
        }
    })
    .await
    .expect("the explorer's life follows the outfit");
}

/// Wait until the latest pushed outfit view satisfies `want`.
async fn pushed(client: &mut WireClient, want: impl Fn(&OutfitView) -> bool) -> OutfitView {
    if let Some(view) = client.outfit.clone().filter(|v| want(v)) {
        return view;
    }
    timeout(Duration::from_secs(15), async {
        loop {
            match receive(&mut client.socket).await {
                ServerMsg::Outfit(view) if want(&view) => return view,
                ServerMsg::Attire(notice) => client.attires.push(notice),
                _ => {}
            }
        }
    })
    .await
    .expect("the authority pushes the outfit")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn adr0056_wear_is_crafted_worn_seen_serviced_and_kept() {
    let catalog = load_catalog(content()).unwrap();
    let mut fx = Fixture::open(&catalog).await;
    let outfitter = place(&catalog, "city-explorer-outfitter");
    let issuer = Database::open(&fx.runtime, &catalog).await.unwrap();
    let (token_a, token_b) = (token(), token());
    let a = number(
        issuer
            .issue_credential(&token_a, LIFETIME)
            .await
            .unwrap()
            .character,
    );
    let b = number(
        issuer
            .issue_credential(&token_b, LIFETIME)
            .await
            .unwrap()
            .character,
    );
    drop(issuer);
    fx.place(a, outfitter).await;
    fx.place(b, outfitter).await;
    fx.give(
        a,
        &[
            ("woven_cloth", 14),
            ("fiber_rope", 9),
            ("treated_leather", 4),
            ("plant_fiber", 2),
        ],
    )
    .await;
    fx.reward(a, 100, "adr0056:a").await;
    let supply = reconcile(&fx.sql, 1).await.unwrap().minted;
    let mut server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let mut bruno = WireClient::enter(server.gameplay_addr, token_b, &catalog).await;

    // 1. The outfitter: wear recipes with the piece's bonuses; nothing to service yet.
    let view = alice.craft(0, 0, CraftAction::Inspect).await;
    assert_eq!(
        (view.station.as_str(), view.max_batch, view.max_upgrade),
        ("capital_outfitter", 1, 3)
    );
    assert!(view.services.is_empty() && view.gear_services.is_empty());
    assert!(view.wear_services.is_empty());
    assert!(
        view.recipes
            .iter()
            .all(|r| r.category == 7 && r.wear.is_some() && r.max_durability > 0)
    );
    let cat = view.catalog;

    // 2. One signed instance per craft, in the bag; a lost reply mints nothing.
    let mut spent = 0;
    let items = [
        "explorer_tunic",
        "explorer_trousers",
        "herbalist_coat",
        "explorer_backpack",
        "fiber_ring",
    ];
    for (revision, item) in (1..).zip(items) {
        let make = CraftAction::Craft {
            recipe: recipe(&view, item),
            batch: 1,
        };
        let made = alice.craft(revision, cat, make).await;
        assert_eq!(made.result, CraftResult::Applied, "{item}");
        let receipt = made.receipt.clone().unwrap();
        let card = receipt.wear.clone().unwrap();
        assert_eq!(
            (card.item_id.as_str(), card.place, card.origin, card.upgrade),
            (item, WEAR_IN_BAG, 3, 0)
        );
        assert_eq!(card.maker, format!("#{a}"));
        spent += receipt.coins;
        if revision == 1 {
            assert_eq!(
                (card.mods.hp, card.mods.defense, card.durability),
                (3, 2, 120)
            );
            let replay = alice.craft(1, cat, make).await;
            assert_eq!(replay.receipt, Some(receipt));
        }
    }
    let crafted = "SELECT count(*) FROM tbg_origins.item_instances
                   WHERE owner_character_id = $1 AND origin = 'crafted'";
    assert_eq!(
        fx.sql
            .query_one(crafted, &[&a])
            .await
            .unwrap()
            .get::<_, i64>(0),
        5
    );

    // 3. The equipment screen: nothing worn, the bag's wearables, the bare explorer.
    let base = capacity(&fx, a).await;
    let (_, shown) = alice.outfit(0, OutfitAction::Inspect).await;
    assert_eq!((shown.result, shown.revision), (OutfitResult::Ready, 1));
    assert!(shown.worn.is_empty());
    assert_eq!(shown.bag.len(), 5);
    assert_eq!(shown.base_hp, 120);
    assert_eq!(shown.step_cm, shown.base_step_cm);
    assert_eq!(shown.capacity, u16::try_from(base).unwrap());
    let tunic = bag(&shown, "explorer_tunic").instance;
    let trousers = bag(&shown, "explorer_trousers").instance;
    let coat = bag(&shown, "herbalist_coat").instance;
    let backpack = bag(&shown, "explorer_backpack").instance;
    let ring = bag(&shown, "fiber_ring").instance;

    // 4. Only on foot: the ridden explorer is refused before anything is read.
    let on = OutfitAction::Wear {
        item: tunic,
        slot: CHEST,
    };
    let mounted = alice.request(IntentKind::Outfit {
        revision: 1,
        action: on,
    });
    assert_eq!(mounted.await.0, ResultCode::RuleRejected);
    assert_eq!(
        alice.request(IntentKind::Dismount).await.0,
        ResultCode::Accepted
    );

    // 5. Refusals move nothing: a slot the kind does not fit, a stranger's or non-wearable
    // piece, a skipped revision.
    let misfit = OutfitAction::Wear {
        item: tunic,
        slot: LEGS,
    };
    assert_eq!(
        dress(&mut alice, 1, misfit).await.result,
        OutfitResult::Incompatible
    );
    let stranger = OutfitAction::Wear {
        item: [7; 16],
        slot: CHEST,
    };
    assert_eq!(
        alice.outfit(1, stranger).await.1.result,
        OutfitResult::NotOwned
    );
    // A carried weapon or any other individual item is never worn.
    let other = fx
        .sql
        .query_opt(
            "SELECT instance_id::text FROM tbg_origins.item_instances
             WHERE owner_character_id = $1 AND origin <> 'crafted' LIMIT 1",
            &[&a],
        )
        .await
        .unwrap();
    if let Some(row) = other {
        let weapon = OutfitAction::Wear {
            item: instance(row.get(0)),
            slot: CHEST,
        };
        assert_eq!(
            alice.outfit(1, weapon).await.1.result,
            OutfitResult::NotOwned
        );
    }
    assert_eq!(alice.outfit(5, on).await.1.result, OutfitResult::Stale);

    // 6. Wear, replay, conflict; a coat over the legs returns the tunic and the trousers.
    let (code, dressed) = alice.outfit(1, on).await;
    assert_eq!(
        (code, dressed.result),
        (ResultCode::Accepted, OutfitResult::Applied)
    );
    assert_eq!(dressed.revision, 2);
    assert_eq!(worn(&dressed, CHEST).instance, tunic);
    assert_eq!((dressed.totals.hp, dressed.totals.defense), (3, 2));
    assert_eq!(alice.outfit(1, on).await.1.result, OutfitResult::Applied);
    let off = OutfitAction::Remove { slot: CHEST };
    assert_eq!(alice.outfit(1, off).await.1.result, OutfitResult::Conflict);
    let legs = OutfitAction::Wear {
        item: trousers,
        slot: LEGS,
    };
    assert_eq!(alice.outfit(2, legs).await.1.result, OutfitResult::Applied);
    let robe = OutfitAction::Wear {
        item: coat,
        slot: CHEST,
    };
    let robed = alice.outfit(3, robe).await.1;
    assert_eq!(robed.result, OutfitResult::Applied);
    assert_eq!(robed.worn.len(), 1);
    assert_eq!(worn(&robed, CHEST).instance, coat);
    assert!(
        [tunic, trousers]
            .iter()
            .all(|p| robed.bag.iter().any(|c| c.instance == *p))
    );
    let replaced: i32 = fx
        .sql
        .query_one(
            "SELECT cardinality(replaced_ids) FROM tbg_origins.explorer_outfit_receipts
             WHERE character_id = $1 AND revision = 3",
            &[&a],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(replaced, 2);

    // 7. A piece reserved for a trade stays in the bag.
    let reserve = "UPDATE tbg_origins.inventory_slots SET reserved_qty = $2
                   WHERE character_id = $1 AND item_id = 'explorer_tunic'";
    fx.sql.execute(reserve, &[&a, &1i32]).await.unwrap();
    assert_eq!(alice.outfit(4, on).await.1.result, OutfitResult::Reserved);
    fx.sql.execute(reserve, &[&a, &0i32]).await.unwrap();

    // 8. Dyes: a dyeable piece takes one; a ring does not.
    let dye = OutfitAction::Dye {
        slot: CHEST,
        dye: 3,
    };
    let dyed = alice.outfit(4, dye).await.1;
    assert_eq!(
        (dyed.result, worn(&dyed, CHEST).dye),
        (OutfitResult::Applied, 3)
    );
    let finger = OutfitAction::Wear {
        item: ring,
        slot: RING_LEFT,
    };
    assert_eq!(
        alice.outfit(5, finger).await.1.result,
        OutfitResult::Applied
    );
    let ring_dye = OutfitAction::Dye {
        slot: RING_LEFT,
        dye: 2,
    };
    assert_eq!(
        alice.outfit(6, ring_dye).await.1.result,
        OutfitResult::NotDyeable
    );

    // 9. A backpack grows the bag; it cannot come off while its slots hold anything.
    let pack = OutfitAction::Wear {
        item: backpack,
        slot: BACKPACK,
    };
    let packed = alice.outfit(6, pack).await.1;
    assert_eq!(packed.result, OutfitResult::Applied);
    assert_eq!(packed.capacity, u16::try_from(base + 6).unwrap());
    assert_eq!(packed.totals.bag, 6);
    let cloth = "SELECT slot_index FROM tbg_origins.inventory_slots
                 WHERE character_id = $1 AND item_id = 'woven_cloth'";
    let home: i16 = fx.sql.query_one(cloth, &[&a]).await.unwrap().get(0);
    let shift = "UPDATE tbg_origins.inventory_slots SET slot_index = $2
                 WHERE character_id = $1 AND item_id = 'woven_cloth'";
    fx.sql.execute(shift, &[&a, &(base + 2)]).await.unwrap();
    let unpack = OutfitAction::Remove { slot: BACKPACK };
    let held = alice.outfit(7, unpack).await.1;
    assert_eq!(
        (held.result, held.capacity),
        (OutfitResult::BagInUse, u16::try_from(base + 6).unwrap())
    );
    fx.sql.execute(shift, &[&a, &home]).await.unwrap();
    let unpacked = alice.outfit(7, unpack).await.1;
    assert_eq!(
        (unpacked.result, unpacked.capacity),
        (OutfitResult::Applied, u16::try_from(base).unwrap())
    );
    let repacked = alice.outfit(8, pack).await.1;
    assert_eq!(repacked.result, OutfitResult::Applied);

    // 10. The outfit is the explorer's: life on foot and the walking step it gives.
    assert_eq!((repacked.totals.hp, repacked.totals.defense), (5 + 1, 2));
    assert_eq!(
        repacked.step_cm,
        u8::try_from(walking_step(
            i32::from(repacked.base_step_cm),
            repacked.totals.speed_bps
        ))
        .unwrap()
    );
    own_max_hp(&mut alice, 126).await;

    // 11. Another player receives the visible pieces, never in a snapshot: the coat in its
    // dye and the backpack, not the ring.
    let me = (
        alice.begin.self_entity_id,
        alice.begin.self_entity_generation,
    );
    let seen = timeout(Duration::from_secs(15), async {
        loop {
            if let Some(n) = bruno
                .attires
                .iter()
                .find(|n| (n.entity_id, n.entity_generation) == me && n.revision == 8)
            {
                return n.clone();
            }
            bruno.drain(Duration::from_millis(300)).await;
        }
    })
    .await
    .expect("the other player sees the attire");
    let mut pieces: Vec<_> = seen.pieces.iter().map(|p| (p.slot, p.dye)).collect();
    pieces.sort_unstable();
    assert_eq!(pieces, [(CHEST, 3), (BACKPACK, 0)]);

    // 12. The outfitter serves worn pieces by family: an upgrade, then a repair. A bone helmet
    // (the Ancestral Armoury's family) is not listed here at all.
    let helmet: String = fx
        .sql
        .query_one(
            "WITH made AS (
                 INSERT INTO tbg_origins.item_instances (instance_id, world_id, item_id,
                     owner_character_id, location_kind, location_ref, durability,
                     max_durability, origin)
                 VALUES (gen_random_uuid(), 1, 'bone_helmet', $1, 'Inventory',
                     'char:' || $1::bigint::text || ':slot:29', 100, 170, 'loot')
                 RETURNING instance_id)
             INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index,
                 item_id, quantity, instance_id)
             SELECT 1, $1, 29, 'bone_helmet', 1, instance_id FROM made
             RETURNING instance_id::text",
            &[&a],
        )
        .await
        .unwrap()
        .get(0);
    let desk = alice.craft(6, cat, CraftAction::Inspect).await;
    assert!(
        desk.wear_services
            .iter()
            .all(|o| o.card.instance != instance(&helmet)),
        "another counter's piece is not offered here"
    );
    let offer = desk
        .wear_services
        .iter()
        .find(|o| o.card.instance == coat)
        .unwrap()
        .clone();
    assert_eq!(offer.card.place, WEAR_WORN);
    assert!(offer.repair.is_none(), "an undamaged piece needs no repair");
    let upgraded = offer.upgraded.unwrap();
    let up = alice
        .craft(6, cat, CraftAction::Upgrade { instance: coat })
        .await;
    assert_eq!(up.result, CraftResult::Applied);
    let receipt = up.receipt.unwrap();
    let card = receipt.wear.unwrap();
    assert_eq!((card.upgrade, card.mods), (1, upgraded));
    spent += receipt.coins;
    let reworn = pushed(&mut alice, |v| {
        v.worn.iter().any(|c| c.instance == coat && c.upgrade == 1)
    })
    .await;
    assert_eq!(reworn.totals.hp, upgraded.hp + 1);
    own_max_hp(&mut alice, 120 + u16::try_from(upgraded.hp + 1).unwrap()).await;
    fx.sql
        .execute(
            "UPDATE tbg_origins.item_instances SET durability = 50
             WHERE owner_character_id = $1 AND item_id = 'herbalist_coat'",
            &[&a],
        )
        .await
        .unwrap();
    let fixed = alice
        .craft(7, cat, CraftAction::Repair { instance: coat })
        .await;
    assert_eq!(fixed.result, CraftResult::Applied);
    let receipt = fixed.receipt.unwrap();
    let card = receipt.wear.unwrap();
    assert_eq!((card.durability, card.repairs), (card.max_durability, 1));
    spent += receipt.coins;

    // 13. The outfit survives a restart: pieces, dye, level and the life they give.
    drop(alice);
    drop(bruno);
    server = restart(server, &fx, &[(a, outfitter)]).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let kept = pushed(&mut alice, |v| v.worn.len() == 3).await;
    assert_eq!(kept.revision, 9);
    let robe = worn(&kept, CHEST);
    assert_eq!((robe.instance, robe.dye, robe.upgrade), (coat, 3, 1));
    assert_eq!(kept.capacity, u16::try_from(base + 6).unwrap());
    // The explorer may come back riding; the outfit's life shows on foot.
    let _ = alice.request(IntentKind::Dismount).await;
    own_max_hp(&mut alice, 120 + u16::try_from(kept.totals.hp).unwrap()).await;
    drop(alice);
    assert!(server.shutdown().await.unwrap().clean);

    // Fees went to the system through the monetary core; nothing was minted.
    assert_eq!(reconcile(&fx.sql, 1).await.unwrap().minted, supply);
    assert_eq!(fx.wallet(a).await, 100 - i64::try_from(spent).unwrap());
}
