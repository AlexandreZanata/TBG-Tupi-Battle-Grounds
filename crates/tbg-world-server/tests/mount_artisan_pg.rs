//! ECO05 Mount Artisan and mount gear on disposable PostgreSQL through the real authority and
//! two wire clients: saddles and armor crafted once as signed instances (replay, refusals),
//! installed at Casa da Montaria only on foot and only where the anatomy fits, stats composed
//! once over the genes, public visuals another player sees, a broken piece without bonuses,
//! repairs and upgrades of an installed piece, gear that survives a restart, the idempotent
//! conversion of ADR-0035 virtual saddles, untouched genetics and an unchanged money supply.
//! Run with
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test mount_artisan_pg -- --ignored`.

mod city_support;

use std::time::Duration;

use city_support::*;
use tbg_world_backend::pg_store::monetary::reconcile;
use tbg_world_core::{
    GearModifiers,
    content::{Catalog, ContentId, DefinitionKind},
    genetics::EffectiveStats,
    with_gear,
};
use tbg_world_protocol::{
    CraftAction, CraftResult, CraftView, GEAR_ARMOR_SHIFT, GEAR_IN_BAG, GEAR_INSTALLED,
    GEAR_SADDLE_SHIFT, GearAction, GearCard, GearResult, GearView, IntentKind, MountInstanceRow,
    MountLoadout, ResultCode, ServerMsg,
};
use tbg_world_server::{load_catalog, persistence::Database};
use tokio::time::{sleep, timeout};

const LEGACY_SADDLES: &str = include_str!("../src/persistence/mount_gear/legacy.sql");

fn recipe(view: &CraftView, output: &str) -> u8 {
    view.recipes
        .iter()
        .position(|r| r.output.item_id == output)
        .unwrap() as u8
}

fn starter(catalog: &Catalog) -> u16 {
    catalog
        .content_ref(ContentId {
            kind: DefinitionKind::Mount,
            key: "starter-mount",
        })
        .unwrap()
}

fn bag<'a>(view: &'a GearView, item: &str) -> &'a GearCard {
    view.bag.iter().find(|c| c.item_id == item).unwrap()
}

fn raptor(view: &GearView, starter: u16) -> (usize, &MountLoadout) {
    view.mounts
        .iter()
        .enumerate()
        .find(|(_, m)| m.mount_ref == starter)
        .unwrap()
}

/// A gear request once the rider stands still or sits still: climbing on or off is refused
/// without a view, so it is asked again.
async fn gear(client: &mut WireClient, revision: u64, action: GearAction) -> GearView {
    timeout(Duration::from_secs(15), async {
        loop {
            let kind = IntentKind::MountGear { revision, action };
            if let (_, Some(ServerMsg::Gear(view))) = client.request(kind).await {
                return view;
            }
            sleep(Duration::from_millis(150)).await;
        }
    })
    .await
    .expect("the stable answers")
}

/// The stable ledger's row for one dinosaur once it satisfies `want`.
async fn stable_row(
    client: &mut WireClient,
    instance: u64,
    want: impl Fn(&MountInstanceRow) -> bool,
) -> MountInstanceRow {
    let find = |client: &WireClient| {
        client
            .stable
            .as_ref()
            .and_then(|s| s.individuals.iter().find(|r| r.instance_id == instance))
            .copied()
            .filter(|r| want(r))
    };
    if let Some(row) = find(client) {
        return row;
    }
    timeout(Duration::from_secs(15), async {
        loop {
            if let ServerMsg::Stable(view) = receive(&mut client.socket).await {
                client.stable = Some(view);
                if let Some(row) = find(client) {
                    return row;
                }
            }
        }
    })
    .await
    .expect("the stable ledger shows the change")
}

/// The flags another player's snapshot shows on `who`'s own row.
async fn seen_flags(observer: &mut WireClient, who: (u64, u64), want: u8) {
    timeout(Duration::from_secs(15), async {
        loop {
            if let ServerMsg::Snapshot(s) = receive(&mut observer.socket).await
                && s.rows.iter().any(|r| {
                    (r.entity_id, r.entity_generation) == who && r.pvp_flags & !0b11 == want
                })
            {
                return;
            }
        }
    })
    .await
    .expect("the other player sees the gear visuals");
}

fn expected(natural: tbg_world_protocol::NaturalStats, pieces: &[GearCard]) -> EffectiveStats {
    let total =
        pieces
            .iter()
            .filter(|p| p.durability > 0)
            .fold(GearModifiers::default(), |sum, p| GearModifiers {
                hp: sum.hp + p.mods.hp,
                damage: sum.damage + p.mods.damage,
                defense: sum.defense + p.mods.defense,
                speed_bps: sum.speed_bps + p.mods.speed_bps,
            });
    let step = i32::from(natural.step_cm);
    with_gear(
        EffectiveStats {
            max_hp: natural.max_hp,
            damage: natural.damage,
            defense: natural.defense,
            step_cm: step,
            run_step_cm: step,
        },
        total,
    )
}

async fn genes(fx: &Fixture, who: i64) -> Vec<(i64, i16, i16, i16, i16, Vec<u8>, String)> {
    fx.sql
        .query(
            "SELECT instance_id, vitality, strength, resistance, agility, seed, mount_content_id
             FROM tbg_origins.mount_instances WHERE owner_character_id = $1 ORDER BY instance_id",
            &[&who],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| {
            (
                r.get(0),
                r.get(1),
                r.get(2),
                r.get(3),
                r.get(4),
                r.get(5),
                r.get(6),
            )
        })
        .collect()
}

async fn count(fx: &Fixture, sql: &str, who: i64) -> i64 {
    fx.sql.query_one(sql, &[&who]).await.unwrap().get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn eco05_mount_gear_is_crafted_installed_seen_serviced_and_kept() {
    let catalog = load_catalog(content()).unwrap();
    let starter = starter(&catalog);
    let mut fx = Fixture::open(&catalog).await;
    let artisan = place(&catalog, "city-mount-artisan");
    let stable = place(&catalog, "mount-stable");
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
    fx.place(a, artisan).await;
    fx.place(b, stable).await;
    fx.give(
        a,
        &[
            ("treated_leather", 2),
            ("fiber_rope", 5),
            ("treated_wood", 4),
            ("reinforced_leather", 5),
            ("reinforced_bone_plate", 4),
            ("bone_plate", 1),
        ],
    )
    .await;
    fx.reward(a, 100, "eco05:a").await;
    let supply = reconcile(&fx.sql, 1).await.unwrap().minted;
    let mut server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let born = genes(&fx, a).await;
    assert!(!born.is_empty(), "the login materialized the dinosaurs");

    // 1. The mount artisan: saddle and armor recipes with their piece and the coats it fits.
    let view = alice.craft(0, 0, CraftAction::Inspect).await;
    assert_eq!(
        (view.station.as_str(), view.max_batch, view.max_upgrade),
        ("capital_saddlery", 1, 3)
    );
    assert!(view.services.is_empty() && view.gear_services.is_empty());
    assert!(view.recipes.iter().all(|r| r.gear.is_some()));
    let mut available: Vec<_> = view
        .recipes
        .iter()
        .filter(|r| r.status == 0)
        .map(|r| r.output.item_id.as_str())
        .collect();
    available.sort_unstable();
    // ADR-0049 adds the Parasaurolophus and Triceratops saddles to the same saddlery.
    assert_eq!(
        available,
        // ADR-0050 opens the ankylosaurus saddle and adds a fine raptor saddle.
        [
            "ankylosaurus_saddle",
            "carnotaurus_saddle",
            "parasaurolophus_saddle",
            "raptor_bone_barding",
            "raptor_saddle",
            "raptor_saddle",
            "reinforced_saddle",
            "triceratops_saddle"
        ]
    );
    let piece = |item: &str| {
        view.recipes[usize::from(recipe(&view, item))]
            .gear
            .clone()
            .unwrap()
    };
    assert!(piece("raptor_bone_barding").fits.contains(&starter));
    assert!(!piece("carnotaurus_saddle").fits.contains(&starter));
    assert_eq!(piece("raptor_bone_barding").slot, 2);
    let cat = view.catalog;

    // 2. Refusals consume nothing: one piece per operation, a disabled placeholder piece.
    let barding = recipe(&view, "raptor_bone_barding");
    let twice = CraftAction::Craft {
        recipe: barding,
        batch: 2,
    };
    assert_eq!(
        alice.craft(1, cat, twice).await.result,
        CraftResult::BatchTooLarge
    );
    let guard = CraftAction::Craft {
        recipe: recipe(&view, "raptor_head_guard"),
        batch: 1,
    };
    assert_eq!(
        alice.craft(1, cat, guard).await.result,
        CraftResult::Unavailable
    );

    // 3. Crafted pieces: one signed instance each, in the bag; a lost reply mints nothing.
    let make = CraftAction::Craft {
        recipe: barding,
        batch: 1,
    };
    let made = alice.craft(1, cat, make).await;
    assert_eq!(made.result, CraftResult::Applied);
    let receipt = made.receipt.clone().unwrap();
    let card = receipt.gear.clone().unwrap();
    assert_eq!(
        (
            card.item_id.as_str(),
            card.place,
            card.origin,
            card.slot,
            card.durability,
            card.mods.hp,
            card.mods.defense,
            card.mods.speed_bps
        ),
        ("raptor_bone_barding", GEAR_IN_BAG, 3, 2, 200, 15, 12, -300)
    );
    assert_eq!(card.maker, format!("#{a}"));
    assert_eq!(made.wallet, 90);
    let replay = alice.craft(1, cat, make).await;
    assert_eq!(
        (replay.result, replay.receipt),
        (CraftResult::Applied, Some(receipt))
    );
    for (revision, item) in [(2, "raptor_saddle"), (3, "carnotaurus_saddle")] {
        let action = CraftAction::Craft {
            recipe: recipe(&view, item),
            batch: 1,
        };
        assert_eq!(
            alice.craft(revision, cat, action).await.result,
            CraftResult::Applied
        );
    }
    let crafted = "SELECT count(*) FROM tbg_origins.item_instances
                   WHERE owner_character_id = $1 AND origin = 'crafted'";
    assert_eq!(count(&fx, crafted, a).await, 3);

    // 4. Casa da Montaria: every dinosaur with its loadout, the bag's pieces and their fit.
    drop(alice);
    server = restart(server, &fx, &[(a, stable)]).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let mut bruno = WireClient::enter(server.gameplay_addr, token_b, &catalog).await;
    let shown = gear(&mut alice, 0, GearAction::Inspect).await;
    assert_eq!((shown.result, shown.revision), (GearResult::Ready, 1));
    let (at, mount) = raptor(&shown, starter);
    let (mount, natural) = (mount.instance, mount.natural);
    assert!(shown.mounts.iter().all(|m| m.pieces.is_empty()));
    let barding = bag(&shown, "raptor_bone_barding").clone();
    let saddle = bag(&shown, "raptor_saddle").clone();
    let carno = bag(&shown, "carnotaurus_saddle").clone();
    assert_ne!(barding.fits & (1 << at), 0);
    assert_eq!(carno.fits & (1 << at), 0);

    // 5. The ridden dinosaur changes gear only on foot; a piece must fit its anatomy.
    let wear_barding = GearAction::Equip {
        mount,
        item: barding.instance,
    };
    assert_eq!(
        gear(&mut alice, 1, wear_barding).await.result,
        GearResult::Riding
    );
    assert_eq!(
        alice.request(IntentKind::Dismount).await.0,
        ResultCode::Accepted
    );
    let misfit = GearAction::Equip {
        mount,
        item: carno.instance,
    };
    assert_eq!(
        gear(&mut alice, 1, misfit).await.result,
        GearResult::Incompatible
    );
    let worn = gear(&mut alice, 1, wear_barding).await;
    assert_eq!((worn.result, worn.revision), (GearResult::Applied, 2));
    let pieces = &raptor(&worn, starter).1.pieces;
    assert_eq!(
        (pieces.len(), pieces[0].place, pieces[0].mount),
        (1, GEAR_INSTALLED, mount)
    );
    // A retry of the same revision changes nothing; other terms conflict; a skip is stale.
    assert_eq!(
        gear(&mut alice, 1, wear_barding).await.result,
        GearResult::Applied
    );
    let other = GearAction::Unequip { mount, slot: 2 };
    assert_eq!(
        gear(&mut alice, 1, other).await.result,
        GearResult::Conflict
    );
    assert_eq!(gear(&mut alice, 9, other).await.result, GearResult::Stale);
    // Stats compose once over the genes: the ledger and the shared function agree.
    let want = expected(natural, std::slice::from_ref(&barding));
    let row = stable_row(&mut alice, mount, |r| r.max_hp == want.max_hp).await;
    assert_eq!(
        (row.max_hp, row.defense, i32::from(row.step_cm)),
        (want.max_hp, want.defense, want.step_cm)
    );
    assert!(want.step_cm < i32::from(natural.step_cm), "barding slows");
    let saddled = gear(
        &mut alice,
        2,
        GearAction::Equip {
            mount,
            item: saddle.instance,
        },
    )
    .await;
    assert_eq!(saddled.result, GearResult::Applied);
    stable_row(&mut alice, mount, |r| {
        r.flags & tbg_world_protocol::INSTANCE_SADDLED != 0
    })
    .await;

    // 6. Another player sees the saddle and the barding on the ridden dinosaur.
    assert_eq!(
        alice.request(IntentKind::Mount).await.0,
        ResultCode::Accepted
    );
    let me = (
        alice.begin.self_entity_id,
        alice.begin.self_entity_generation,
    );
    let both = (1 << GEAR_SADDLE_SHIFT) | (1 << GEAR_ARMOR_SHIFT);
    seen_flags(&mut bruno, me, both).await;
    let off = GearAction::Unequip { mount, slot: 0 };
    assert_eq!(gear(&mut alice, 3, off).await.result, GearResult::Riding);
    assert_eq!(
        alice.request(IntentKind::Dismount).await.0,
        ResultCode::Accepted
    );
    let unsaddled = gear(&mut alice, 3, off).await;
    assert_eq!(unsaddled.result, GearResult::Applied);
    assert!(unsaddled.bag.iter().any(|c| c.instance == saddle.instance));
    assert_eq!(
        alice.request(IntentKind::Mount).await.0,
        ResultCode::Accepted
    );
    seen_flags(&mut bruno, me, 1 << GEAR_ARMOR_SHIFT).await;

    // 7. A broken piece gives nothing; the artisan repairs and upgrades it where it is worn.
    drop(alice);
    drop(bruno);
    assert!(server.shutdown().await.unwrap().clean);
    fx.sql
        .execute(
            "UPDATE tbg_origins.item_instances SET durability = 0
             WHERE instance_id = $1::text::uuid",
            &[&uuid(barding.instance)],
        )
        .await
        .unwrap();
    fx.place(a, artisan).await;
    server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let view = alice.craft(0, 0, CraftAction::Inspect).await;
    let natural_row = stable_row(&mut alice, mount, |r| r.max_hp == natural.max_hp).await;
    assert_eq!(natural_row.defense, natural.defense, "broken: no bonus");
    let offer = view
        .gear_services
        .iter()
        .find(|o| o.card.instance == barding.instance)
        .unwrap()
        .clone();
    assert_eq!(
        (offer.card.place, offer.card.durability),
        (GEAR_INSTALLED, 0)
    );
    let repair = offer.repair.clone().unwrap();
    assert_eq!((repair.cost, repair.result), (20, 200));
    let next = view.revision;
    let repaired = alice
        .craft(
            next,
            view.catalog,
            CraftAction::Repair {
                instance: barding.instance,
            },
        )
        .await;
    assert_eq!(repaired.result, CraftResult::Applied);
    let after = repaired.receipt.unwrap().gear.unwrap();
    assert_eq!((after.durability, after.repairs), (200, 1));
    stable_row(&mut alice, mount, |r| r.max_hp == want.max_hp).await;
    let upgraded = alice
        .craft(
            next + 1,
            view.catalog,
            CraftAction::Upgrade {
                instance: barding.instance,
            },
        )
        .await;
    assert_eq!(upgraded.result, CraftResult::Applied);
    let level = upgraded.receipt.unwrap().gear.unwrap();
    let raised = GearModifiers {
        hp: 15,
        damage: 0,
        defense: 12,
        speed_bps: -300,
    }
    .upgraded(1);
    assert_eq!(
        (level.upgrade, level.mods.hp, level.mods.defense),
        (1, raised.hp, raised.defense)
    );
    stable_row(&mut alice, mount, |r| {
        r.max_hp == natural.max_hp + raised.hp as u16
    })
    .await;

    // 8. A restart keeps every piece where it was, once; genes and identity never change.
    drop(alice);
    server = restart(server, &fx, &[(a, stable)]).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let kept = gear(&mut alice, 0, GearAction::Inspect).await;
    let worn = &raptor(&kept, starter).1.pieces;
    assert_eq!(
        (worn.len(), worn[0].instance, worn[0].upgrade),
        (1, barding.instance, 1)
    );
    assert_eq!(
        kept.bag.len(),
        2,
        "the saddle and the misfit wait in the bag"
    );
    assert_eq!(count(&fx, crafted, a).await, 3, "nothing was duplicated");
    let installed = "SELECT count(*) FROM tbg_origins.mount_equipment e
                     JOIN tbg_origins.mount_instances m ON m.instance_id = e.mount_instance_id
                     WHERE m.owner_character_id = $1";
    assert_eq!(count(&fx, installed, a).await, 1);
    assert_eq!(
        genes(&fx, a).await,
        born,
        "gear never touches genes or seeds"
    );

    // 9. ADR-0035 virtual saddles convert once into one bound installed instance.
    fx.sql
        .execute(
            "UPDATE tbg_origins.mount_instances SET saddle_item_id = 'raptor_saddle'
             WHERE owner_character_id = $1 AND mount_content_id = 'starter-mount'",
            &[&b],
        )
        .await
        .unwrap();
    drop(alice);
    assert!(server.shutdown().await.unwrap().clean);
    fx.sql.batch_execute(LEGACY_SADDLES).await.unwrap();
    fx.sql.batch_execute(LEGACY_SADDLES).await.unwrap();
    let converted = fx
        .sql
        .query(
            "SELECT i.origin, i.bound, i.location_kind, m.saddle_item_id IS NULL
             FROM tbg_origins.mount_equipment e
             JOIN tbg_origins.item_instances i USING (instance_id)
             JOIN tbg_origins.mount_instances m ON m.instance_id = e.mount_instance_id
             WHERE m.owner_character_id = $1",
            &[&b],
        )
        .await
        .unwrap();
    assert_eq!(
        converted.len(),
        1,
        "one saddle, never both a right and an item"
    );
    assert_eq!(
        (
            converted[0].get::<_, &str>(0),
            converted[0].get::<_, bool>(1),
            converted[0].get::<_, &str>(2),
            converted[0].get::<_, bool>(3)
        ),
        ("legacy", true, "Equipment", true)
    );

    // Fees went to the system through the monetary core; nothing was minted.
    assert_eq!(reconcile(&fx.sql, 1).await.unwrap().minted, supply);
    assert_eq!(fx.wallet(a).await, 100 - 10 - 15 - 20 - 6);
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
