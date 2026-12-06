//! ECO03 Frontier Forge on disposable PostgreSQL through the real authority and two wire
//! clients: refine in quantity, replay and conflicts, missing goods, batch and source limits,
//! a full bag and the slots a craft frees, two crafts racing for one stack, a receipt read
//! away from the forge, the bank and the market with the product, and an unchanged money
//! supply. Run with
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test frontier_forge_pg -- --ignored`.

mod city_support;

use city_support::*;
use tbg_world_backend::pg_store::monetary::reconcile;
use tbg_world_protocol::{
    ClientMsg, CraftAction, CraftResult, CraftView, Intent, IntentKind, MarketAction, MarketResult,
    MarketView, ResultCode, ServerMsg, VaultAction, VaultResult,
};
use tbg_world_server::{load_catalog, persistence::Database};

fn recipe(view: &CraftView, output: &str) -> u8 {
    view.recipes
        .iter()
        .position(|r| r.output.item_id == output)
        .unwrap() as u8
}

fn have(view: &CraftView, item: &str) -> u16 {
    view.stock
        .iter()
        .find(|g| g.item_id == item)
        .map_or(0, |g| g.quantity)
}

fn offer(view: &MarketView, item: &str) -> u8 {
    view.offers.iter().position(|o| o.item_id == item).unwrap() as u8
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn eco03_forge_refines_once_conserves_goods_and_mints_nothing() {
    let catalog = load_catalog(content()).unwrap();
    let mut fx = Fixture::open(&catalog).await;
    let forge = place(&catalog, "city-frontier-forge");
    let market = place(&catalog, "city-resource-market");
    let bank = place(&catalog, "outpost-vault");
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
    fx.place(a, forge).await;
    fx.place(b, forge).await;
    // What hunting left in the bags; the second explorer's bag is otherwise full.
    fx.give(a, &[("animal_bone", 22), ("plant_fiber", 9)]).await;
    fx.give(b, &[("plant_fiber", 6)]).await;
    fx.reward(a, 30, "eco03:a").await;
    let supply = reconcile(&fx.sql, 1).await.unwrap().minted;
    let mut server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let mut bruno = WireClient::enter(server.gameplay_addr, token_b, &catalog).await;

    // The forge counter, its bound station and recipe list, the bag and the wallet.
    let view = alice.craft(0, 0, CraftAction::Inspect).await;
    assert_eq!(
        (view.station.as_str(), view.revision, view.max_batch),
        ("capital_forge", 1, 20)
    );
    // ADR-0042 adds the dinosaur hide, osteoderm, shell and tooth alternatives to the nine forge
    // recipes; ADR-0050 adds copper fittings; ADR-0056 adds woven cloth for explorer wear.
    assert_eq!(view.recipes.len(), 15);
    let cat = view.catalog;
    let plate = recipe(&view, "bone_plate");
    let rope = recipe(&view, "fiber_rope");
    let ingot = recipe(&view, "iron_ingot");
    // ADR-0050: the Highland Mine is the ore source, so smelting is open.
    assert_eq!(view.recipes[usize::from(ingot)].status, 0);
    assert_eq!((have(&view, "animal_bone"), view.wallet), (22, 30));

    // Refine five plates in one operation: 15 bones out, 5 plates in, no coins.
    let five = CraftAction::Craft {
        recipe: plate,
        batch: 5,
    };
    let view = alice.craft(1, cat, five).await;
    assert_eq!(view.result, CraftResult::Applied);
    assert_eq!(
        (have(&view, "animal_bone"), have(&view, "bone_plate")),
        (7, 5)
    );
    let receipt = view.receipt.clone().unwrap();
    assert_eq!((receipt.revision, receipt.batch, receipt.coins), (1, 5, 0));
    assert_eq!(receipt.output.quantity, 5);
    assert_eq!(receipt.consumed[0].quantity, 15);
    assert_eq!((view.wallet, view.revision), (30, 2));

    // A lost reply repeats the revision: the same receipt, nothing consumed again.
    let view = alice.craft(1, cat, five).await;
    assert_eq!(
        (view.result, have(&view, "animal_bone")),
        (CraftResult::Applied, 7)
    );
    assert_eq!(view.receipt.as_ref().map(|r| r.revision), Some(1));
    let other = CraftAction::Craft {
        recipe: plate,
        batch: 4,
    };
    assert_eq!(
        alice.craft(1, cat, other).await.result,
        CraftResult::Conflict
    );

    // Refusals consume nothing.
    let three = CraftAction::Craft {
        recipe: plate,
        batch: 3,
    };
    let view = alice.craft(2, cat, three).await;
    assert_eq!(
        (view.result, have(&view, "animal_bone")),
        (CraftResult::MissingItems, 7)
    );
    let huge = CraftAction::Craft {
        recipe: plate,
        batch: 21,
    };
    assert_eq!(
        alice.craft(2, cat, huge).await.result,
        CraftResult::BatchTooLarge
    );
    let smelt = CraftAction::Craft {
        recipe: ingot,
        batch: 1,
    };
    // Open, but this bag holds no ore.
    assert_eq!(
        alice.craft(2, cat, smelt).await.result,
        CraftResult::MissingItems
    );
    let one = CraftAction::Craft {
        recipe: plate,
        batch: 1,
    };
    assert_eq!(
        alice.craft(2, cat + 1, one).await.result,
        CraftResult::RecipeChanged
    );

    // Two crafts racing for one stack of six fibers: one rope, never two.
    let rope_once = CraftAction::Craft {
        recipe: rope,
        batch: 1,
    };
    let views = race(&mut bruno, [(1, cat, rope_once), (2, cat, rope_once)]).await;
    let mut results: Vec<_> = views.iter().map(|v| v.result).collect();
    results.sort_by_key(|r| *r == CraftResult::Applied);
    assert_eq!(results, [CraftResult::MissingItems, CraftResult::Applied]);
    let view = bruno.craft(2, cat, rope_once).await;
    assert_eq!(view.result, CraftResult::MissingItems);
    assert_eq!(
        (have(&view, "plant_fiber"), have(&view, "fiber_rope")),
        (2, 1)
    );

    // A full bag refuses a product that does not fit; consuming a whole stack frees its slot.
    for slot in 0..30 {
        fx.sql
            .execute(
                "INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity)
                 VALUES (1, $1, $2, 'healing_herb', 30) ON CONFLICT DO NOTHING",
                &[&a, &(slot as i16)],
            )
            .await
            .unwrap();
    }
    let view = alice.craft(2, cat, rope_once).await;
    assert_eq!(
        (view.result, have(&view, "plant_fiber")),
        (CraftResult::InventoryFull, 9)
    );
    fx.sql
        .execute(
            "UPDATE tbg_origins.inventory_slots SET quantity = 8
             WHERE world_id = 1 AND character_id = $1 AND item_id = 'plant_fiber'",
            &[&a],
        )
        .await
        .unwrap();
    let two = CraftAction::Craft {
        recipe: rope,
        batch: 2,
    };
    let view = alice.craft(2, cat, two).await;
    assert_eq!(view.result, CraftResult::Applied);
    assert_eq!(
        (have(&view, "plant_fiber"), have(&view, "fiber_rope")),
        (0, 2)
    );
    fx.sql
        .execute(
            "DELETE FROM tbg_origins.inventory_slots
             WHERE world_id = 1 AND character_id = $1 AND item_id = 'healing_herb'",
            &[&a],
        )
        .await
        .unwrap();

    // Away from the forge nothing is crafted, but a committed receipt is still readable.
    drop((alice, bruno));
    server = restart(server, &fx, &[(a, bank)]).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let refused = alice
        .request(IntentKind::Craft {
            revision: 3,
            catalog: cat,
            action: one,
        })
        .await;
    assert_eq!(refused.0, ResultCode::RuleRejected);
    let view = alice
        .craft(0, 0, CraftAction::Receipt { revision: 1 })
        .await;
    assert!(view.station.is_empty() && view.recipes.is_empty());
    assert_eq!(
        view.receipt.map(|r| (r.revision, r.output.quantity)),
        Some((1, 5))
    );
    let view = alice.craft(0, 0, CraftAction::History { page: 0 }).await;
    let kinds: Vec<_> = view
        .history
        .iter()
        .map(|r| (r.revision, r.output.item_id.as_str()))
        .collect();
    assert_eq!(kinds, [(2, "fiber_rope"), (1, "bone_plate")]);

    // The plates are ordinary bag goods: into the bank, back out, and sold at the market.
    let vault = alice.vault(0, VaultAction::Inspect).await;
    let slot = vault
        .bag
        .iter()
        .find(|s| s.item_id == "bone_plate")
        .unwrap()
        .slot;
    let vault = alice
        .vault(vault.revision, VaultAction::DepositItem(slot))
        .await;
    assert_eq!(vault.result, VaultResult::Applied);
    let stored = vault
        .storage
        .iter()
        .find(|s| s.item_id == "bone_plate")
        .unwrap()
        .slot;
    let vault = alice
        .vault(vault.revision, VaultAction::WithdrawItem(stored))
        .await;
    assert_eq!(vault.result, VaultResult::Applied);
    drop(alice);
    server = restart(server, &fx, &[(a, market)]).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let shop = alice.market(0, 0, MarketAction::Inspect).await;
    let sale = MarketAction::Sell {
        offer: offer(&shop, "bone_plate"),
        quantity: 5,
        unit_price: 12,
    };
    let shop = alice.market(shop.revision, shop.prices, sale).await;
    assert_eq!((shop.result, shop.wallet), (MarketResult::Applied, 90));

    // Crafting created goods, never coins; one event per committed craft, none for replays.
    let ledger = reconcile(&fx.sql, 1).await.unwrap();
    assert!(ledger.clean(), "{ledger:?}");
    assert_eq!(ledger.minted, supply);
    let events: i64 = fx
        .sql
        .query_one(
            "SELECT count(*) FROM tbg_origins.outbox_events WHERE topic = 'crafting.completed'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(events, 3);
    drop(alice);
    assert!(server.shutdown().await.unwrap().clean);
}

/// Send two crafts back to back on one connection, before either reply, and collect both views.
async fn race(client: &mut WireClient, crafts: [(u64, u32, CraftAction); 2]) -> Vec<CraftView> {
    let first = client.seq + 1;
    for (revision, catalog, action) in crafts {
        client.seq += 1;
        let intent = Intent {
            client_seq: client.seq,
            region_epoch: client.begin.region_epoch,
            kind: IntentKind::Craft {
                revision,
                catalog,
                action,
            },
        };
        send(&mut client.socket, &ClientMsg::Intent(intent)).await;
    }
    let mut views = Vec::new();
    let mut resolved = 0;
    while resolved < 2 {
        match receive(&mut client.socket).await {
            ServerMsg::Workshop(view) => views.push(view),
            ServerMsg::IntentResult(r) if r.client_seq >= first => resolved += 1,
            _ => {}
        }
    }
    views
}
