//! ECO04 Weaponsmith Workshop on disposable PostgreSQL through the real authority and two wire
//! clients: legacy entitlements converted to bound instances, a crafted weapon minted once
//! (replay, conflict, delivery to the vault when the belt is full), upgrades that keep the
//! instance, real shots with the upgraded damage that wear it, wear that survives a restart
//! and a reconnect, the bank round trip, paid and free repairs, ownership and reach refusals,
//! and an unchanged money supply. Run with
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test weaponsmith_pg -- --ignored`.

mod city_support;

use city_support::*;
use tbg_world_backend::pg_store::monetary::reconcile;
use tbg_world_core::{Position, content::Catalog, upgraded_damage};
use tbg_world_protocol::{
    CraftAction, CraftResult, CraftView, EntityLife, IntentKind, ResultCode, ServerMsg, Snapshot,
    VaultAction, VaultResult, WEAPON_IN_BAG, WEAPON_IN_VAULT, WeaponCard,
};
use tbg_world_server::{load_catalog, persistence::Database};
use tokio::time::timeout;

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

fn carried<'a>(view: &'a CraftView, item: &str) -> &'a WeaponCard {
    &view
        .services
        .iter()
        .find(|o| o.weapon.item_id == item)
        .unwrap()
        .weapon
}

fn meadow(catalog: &Catalog) -> Position {
    let pad = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    // Outside melee reach, inside the crossbow's range (the ADR-0028 geometry).
    Position::new(pad.x_cm - 600, pad.z_cm)
}

/// Replace the second carried weapon with a starter bow worn down to nothing.
async fn break_a_starter_bow(fx: &Fixture, who: i64) {
    fx.sql
        .batch_execute(&format!(
            "WITH gone AS (DELETE FROM tbg_origins.inventory_slots
                 WHERE world_id = 1 AND character_id = {who} AND item_id = 'bacamarte_silex'
                 RETURNING slot_index, instance_id),
             bow AS (INSERT INTO tbg_origins.item_instances (instance_id, world_id, item_id,
                 owner_character_id, location_kind, location_ref, durability, max_durability,
                 bound, origin)
                 SELECT gen_random_uuid(), 1, 'arco_explorador', {who}, 'Inventory',
                     'char:{who}:slot:' || slot_index, 0, 1200, true, 'starter' FROM gone
                 RETURNING instance_id)
             INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index,
                 item_id, quantity, instance_id)
             SELECT 1, {who}, gone.slot_index, 'arco_explorador', 1, bow.instance_id
             FROM gone, bow"
        ))
        .await
        .unwrap();
}

/// Fire `shots` applied crossbow shots at capybaras, returning the first shot's damage.
async fn hunt(client: &mut WireClient, catalog: &Catalog, shots: usize) -> u16 {
    let capybara = (1..=catalog.public_definition_count())
        .find(|r| {
            catalog
                .definition_id(*r)
                .is_some_and(|id| id.key == "capybara")
        })
        .unwrap();
    let mut first = None;
    let mut applied = 0;
    timeout(std::time::Duration::from_secs(40), async {
        while applied < shots {
            let view = loop {
                if let ServerMsg::Snapshot(s) = receive(&mut client.socket).await
                    && s.server_tick >= s.self_attack_ready_tick
                    && s.last_resolved_client_seq >= client.seq
                {
                    break s;
                }
            };
            let Some(target) = nearest(&view, client, capybara) else {
                continue;
            };
            let (code, _) = client
                .request(IntentKind::ShootTarget {
                    entity_id: target.0,
                    entity_generation: target.1,
                })
                .await;
            if code != ResultCode::Accepted {
                continue;
            }
            applied += 1;
            if first.is_none() {
                // The target's next confirmed health shows this shot's damage.
                let (id, generation, before) = target;
                let after = loop {
                    if let ServerMsg::Snapshot(s) = receive(&mut client.socket).await
                        && let Some(row) = s
                            .rows
                            .iter()
                            .find(|r| (r.entity_id, r.entity_generation) == (id, generation))
                    {
                        break row.hp;
                    }
                };
                first = Some(before - after);
            }
        }
    })
    .await
    .expect("shots at the meadow");
    first.unwrap()
}

fn nearest(view: &Snapshot, client: &WireClient, capybara: u16) -> Option<(u64, u64, u16)> {
    let me = view.rows.iter().find(|r| {
        (r.entity_id, r.entity_generation)
            == (
                client.begin.self_entity_id,
                client.begin.self_entity_generation,
            )
    })?;
    view.rows
        .iter()
        .filter(|r| r.content_ref == capybara && r.life == EntityLife::Live && r.hp > 20)
        .min_by_key(|r| {
            let dx = i64::from(r.x_cm - me.x_cm);
            let dz = i64::from(r.z_cm - me.z_cm);
            dx * dx + dz * dz
        })
        .map(|r| (r.entity_id, r.entity_generation, r.hp))
}

async fn durability(fx: &Fixture, instance: [u8; 16]) -> (i32, i32, i16) {
    let row = fx
        .sql
        .query_one(
            "SELECT durability, maintenance, upgrade_level FROM tbg_origins.item_instances
             WHERE instance_id = $1::text::uuid",
            &[&uuid(instance)],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1), row.get(2))
}

fn uuid(instance: [u8; 16]) -> String {
    let h = u128::from_be_bytes(instance);
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        h >> 96,
        h >> 80 & 0xffff,
        h >> 64 & 0xffff,
        h >> 48 & 0xffff,
        h & 0xffff_ffff_ffff
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn eco04_weapons_are_individual_crafted_upgraded_worn_repaired_and_stored() {
    let catalog = load_catalog(content()).unwrap();
    let mut fx = Fixture::open(&catalog).await;
    let armory = place(&catalog, "city-weapon-workshop");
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
    // The historical default became seven bound instances: two carried, five in the vault.
    let legacy: i64 = fx
        .sql
        .query_one(
            "SELECT count(*) FROM tbg_origins.item_instances
             WHERE owner_character_id = $1 AND origin = 'legacy' AND bound",
            &[&a],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(legacy, 7);
    fx.place(a, armory).await;
    fx.place(b, armory).await;
    break_a_starter_bow(&fx, b).await;
    fx.give(
        a,
        &[
            ("treated_wood", 12),
            ("fiber_rope", 8),
            ("bone_plate", 8),
            ("terror_bird_feather", 3),
        ],
    )
    .await;
    fx.reward(a, 100, "eco04:a").await;
    let supply = reconcile(&fx.sql, 1).await.unwrap().minted;
    let mut server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let mut bruno = WireClient::enter(server.gameplay_addr, token_b, &catalog).await;

    // 1. The armoury: its station, weapon recipes with their profile, and the carried belt.
    let view = alice.craft(0, 0, CraftAction::Inspect).await;
    assert_eq!(
        (view.station.as_str(), view.max_batch, view.max_upgrade),
        ("capital_armory", 1, 3)
    );
    // ADR-0042 adds the theropod-fletched Ipê Warbow next to the six weapon recipes; ADR-0050
    // adds the hardwood Ipê Warbow and opens the firearms with mined iron.
    assert_eq!(view.recipes.len(), 8);
    assert!(
        view.recipes
            .iter()
            .all(|r| r.category == 3 && r.stats.is_some())
    );
    let available: Vec<_> = view
        .recipes
        .iter()
        .filter(|r| r.status == 0)
        .map(|r| r.output.item_id.as_str())
        .collect();
    assert_eq!(
        available,
        [
            "arco_longo_ipe",
            "arco_longo_ipe",
            "arco_longo_ipe",
            "bacamarte_silex",
            "besta_tupi",
            "carabina_explorador",
            "mosquete_cacador_alfa",
            "pistola_silex_dupla"
        ]
    );
    let besta = carried(&view, "besta_tupi").clone();
    assert_eq!(
        (
            besta.origin,
            besta.bound,
            besta.stats.damage,
            besta.durability
        ),
        (1, true, 8, 1200)
    );
    let cat = view.catalog;

    // 2. Refusals consume nothing: one weapon per operation, metallurgy, a stale catalog.
    let bow = recipe(&view, "arco_longo_ipe");
    let twice = CraftAction::Craft {
        recipe: recipe(&view, "besta_tupi"),
        batch: 2,
    };
    assert_eq!(
        alice.craft(1, cat, twice).await.result,
        CraftResult::BatchTooLarge
    );
    let musket = CraftAction::Craft {
        recipe: recipe(&view, "bacamarte_silex"),
        batch: 1,
    };
    // Open since ADR-0050, but this bag holds no fittings or flint.
    assert_eq!(
        alice.craft(1, cat, musket).await.result,
        CraftResult::MissingItems
    );
    let make_bow = CraftAction::Craft {
        recipe: bow,
        batch: 1,
    };
    assert_eq!(
        alice.craft(1, cat + 1, make_bow).await.result,
        CraftResult::RecipeChanged
    );

    // 3. A crafted warbow: one signed instance, delivered to the vault because the belt is full.
    let made = alice.craft(1, cat, make_bow).await;
    assert_eq!(made.result, CraftResult::Applied);
    let receipt = made.receipt.clone().unwrap();
    let warbow = receipt.weapon.clone().unwrap();
    assert_eq!(
        (
            warbow.item_id.as_str(),
            warbow.place,
            warbow.origin,
            warbow.bound,
            warbow.upgrade,
            warbow.durability,
            warbow.stats.damage
        ),
        ("arco_longo_ipe", WEAPON_IN_VAULT, 3, false, 0, 1600, 10)
    );
    assert_eq!(warbow.maker, format!("#{a}"));
    assert_eq!(
        (
            have(&made, "treated_wood"),
            have(&made, "fiber_rope"),
            made.wallet
        ),
        (8, 6, 90)
    );
    // A lost reply replays the receipt and mints nothing; other terms conflict.
    let replay = alice.craft(1, cat, make_bow).await;
    assert_eq!(
        (replay.result, replay.receipt),
        (CraftResult::Applied, Some(receipt))
    );
    let crafted: i64 = fx
        .sql
        .query_one(
            "SELECT count(*) FROM tbg_origins.item_instances
             WHERE owner_character_id = $1 AND origin = 'crafted'",
            &[&a],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(crafted, 1);
    let other = CraftAction::Craft {
        recipe: recipe(&view, "besta_tupi"),
        batch: 1,
    };
    assert_eq!(
        alice.craft(1, cat, other).await.result,
        CraftResult::Conflict
    );

    // 4. Two upgrades keep the instance and raise only its damage; each level costs more.
    let up = CraftAction::Upgrade {
        instance: besta.instance,
    };
    let first = alice.craft(2, cat, up).await;
    assert_eq!(first.result, CraftResult::Applied);
    let second = alice.craft(3, cat, up).await;
    assert_eq!(second.result, CraftResult::Applied);
    let upgraded = carried(&second, "besta_tupi");
    assert_eq!(
        (upgraded.instance, upgraded.upgrade, upgraded.stats.damage),
        (besta.instance, 2, upgraded_damage(8, 2))
    );
    assert_eq!(
        (
            have(&second, "bone_plate"),
            have(&second, "fiber_rope"),
            second.wallet
        ),
        (2, 3, 75)
    );
    let quote = second.services[0].upgrade.clone().unwrap();
    assert_eq!((quote.cost, quote.result), (15, upgraded_damage(8, 3)));
    // Nobody services another player's weapon; a full weapon needs no repair.
    let theirs = bruno.craft(0, 0, CraftAction::Inspect).await;
    assert_eq!(
        bruno.craft(theirs.revision, cat, up).await.result,
        CraftResult::NotOwned
    );
    let mend = CraftAction::Repair {
        instance: besta.instance,
    };
    assert_eq!(
        alice.craft(4, cat, mend).await.result,
        CraftResult::NotDamaged
    );

    // 5. A broken starter bow is repaired for free, with no materials.
    let broken = carried(&theirs, "arco_explorador").clone();
    assert_eq!((broken.durability, broken.origin), (0, 2));
    let offer = theirs
        .services
        .iter()
        .find(|o| o.weapon.instance == broken.instance)
        .unwrap();
    let free = offer.repair.clone().unwrap();
    assert_eq!((free.cost, free.inputs.len(), free.result), (0, 0, 1200));
    let fixed = bruno
        .craft(
            theirs.revision,
            cat,
            CraftAction::Repair {
                instance: broken.instance,
            },
        )
        .await;
    assert_eq!(fixed.result, CraftResult::Applied);
    let bow = carried(&fixed, "arco_explorador");
    assert_eq!((bow.durability, bow.repairs, fixed.wallet), (1200, 1, 0));

    // 6. Real shots with the +2 crossbow, on foot: upgraded damage, one point of wear per shot.
    drop((alice, bruno));
    assert!(server.shutdown().await.unwrap().clean);
    fx.place_in(a, "outer-forest", meadow(&catalog)).await;
    server = serve(&fx).await;
    alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let (code, _) = alice.request(IntentKind::Dismount).await;
    assert_eq!(code, ResultCode::Accepted);
    // Arm the crossbow by its belt position, whatever the model of the other weapon.
    let (code, _) = alice.request(IntentKind::ArmWeapon { slot: 0 }).await;
    assert_eq!(code, ResultCode::Accepted);
    let damage = hunt(&mut alice, &catalog, 3).await;
    assert_eq!(damage, upgraded_damage(8, 2));
    // The authority pushes the live wear to the owner.
    let belt = timeout(DEADLINE, async {
        loop {
            if let ServerMsg::Arsenal(belt) = receive(&mut alice.socket).await
                && belt
                    .weapons
                    .iter()
                    .any(|w| w.instance == besta.instance && w.durability == 1197)
            {
                break belt;
            }
        }
    })
    .await
    .expect("the worn belt is pushed");
    assert_eq!((belt.armed, belt.weapons[0].upgrade), (0, 2));

    // 7. Wear survives the restart and the reconnect; the bank round trip keeps the instance.
    drop(alice);
    server = restart(server, &fx, &[(a, bank)]).await;
    assert_eq!(durability(&fx, besta.instance).await, (1197, 0, 2));
    alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let at_bank = alice.vault(0, VaultAction::Inspect).await;
    let slot = |view: &tbg_world_protocol::VaultView, instance| {
        view.weapons
            .iter()
            .find(|w| w.instance == instance)
            .map(|w| (w.place, w.slot, w.durability, w.upgrade))
            .unwrap()
    };
    let (place, from, ..) = slot(&at_bank, besta.instance);
    assert_eq!(place, WEAPON_IN_BAG);
    let stored = alice
        .vault(at_bank.revision, VaultAction::DepositItem(from))
        .await;
    assert_eq!(stored.result, VaultResult::Applied);
    let (place, kept, wear, level) = slot(&stored, besta.instance);
    assert_eq!((place, wear, level), (WEAPON_IN_VAULT, 1197, 2));
    // A stored weapon cannot be serviced or fired: away from the armoury nothing settles.
    assert_eq!(
        alice
            .request(IntentKind::Craft {
                revision: 5,
                catalog: cat,
                action: up
            })
            .await
            .0,
        ResultCode::RuleRejected
    );
    let back = alice
        .vault(stored.revision, VaultAction::WithdrawItem(kept))
        .await;
    assert_eq!(back.result, VaultResult::Applied);
    assert_eq!(slot(&back, besta.instance).2, 1197);

    // 8. A paid repair at the armoury restores durability and bumps the repair generation.
    drop(alice);
    server = restart(server, &fx, &[(a, armory)]).await;
    alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let worn = alice.craft(0, 0, CraftAction::Inspect).await;
    let quote = worn
        .services
        .iter()
        .find(|o| o.weapon.instance == besta.instance)
        .and_then(|o| o.repair.clone())
        .unwrap();
    assert_eq!((quote.cost, quote.result, quote.inputs.len()), (1, 1200, 2));
    let repaired = alice.craft(worn.revision, cat, mend).await;
    assert_eq!(repaired.result, CraftResult::Applied);
    assert_eq!(durability(&fx, besta.instance).await, (1200, 1, 2));
    assert_eq!(repaired.wallet, 74);

    // 9. Nothing created coins: fees left wallets, the supply is unchanged, the ledger is clean.
    let report = reconcile(&fx.sql, 1).await.unwrap();
    assert!(report.clean(), "{report:?}");
    assert_eq!(report.minted, supply);
    let events: i64 = fx
        .sql
        .query_one(
            "SELECT count(*) FROM tbg_origins.outbox_events
             WHERE topic = 'crafting.completed' AND payload_json->>'character' = $1::bigint::text",
            &[&a],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(events, 4, "one craft, two upgrades and one repair");
    drop(alice);
    assert!(server.shutdown().await.unwrap().clean);
}
