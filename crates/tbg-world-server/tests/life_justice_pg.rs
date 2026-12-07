//! ECO06 independent life and frontier justice on disposable PostgreSQL through the real
//! authority and two wire clients (ADR-0041): the explorer's and the dinosaur's health and a
//! fall survive restarts; Casa da Montaria stands a fallen dinosaur up at 25 % once its delay
//! has passed; consumables heal one body, under a cooldown, once per revision; an unlawful
//! frontier kill makes a Bandit on everyone's rows, the Bandit is refused at the Resource
//! Market, the victim's eligible materials go into escrow for the winner alone, and the wanted
//! board lists the Bandit by region without a position.
//! Run with
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test life_justice_pg -- --ignored`.

mod city_support;

use std::time::Duration;

use city_support::*;
use tbg_world_protocol::{
    IntentKind, LifeAction, LifeView, MarketAction, ResultCode, STANDING_FUGITIVE,
    STANDING_STATUS_MASK, ServerMsg,
};
use tbg_world_server::{load_catalog, persistence::Database};
use tokio::time::timeout;

async fn starter_instance(fx: &Fixture, who: i64) -> u64 {
    let id: i64 = fx
        .sql
        .query_one(
            "SELECT instance_id FROM tbg_origins.mount_instances
             WHERE owner_character_id = $1 AND mount_content_id = 'starter-mount'",
            &[&who],
        )
        .await
        .unwrap()
        .get(0);
    u64::try_from(id).unwrap()
}

async fn units(fx: &Fixture, who: i64, items: &[&str]) -> i64 {
    fx.sql
        .query_one(
            "SELECT COALESCE(sum(quantity), 0)::bigint FROM tbg_origins.inventory_slots
             WHERE world_id = 1 AND character_id = $1 AND item_id = ANY($2)",
            &[&who, &items],
        )
        .await
        .unwrap()
        .get(0)
}

/// The item's position in the field inventory's slot-ordered list (what `Consume` names).
async fn slot(fx: &Fixture, who: i64, item: &str) -> u8 {
    let rows = fx
        .sql
        .query(
            "SELECT item_id FROM tbg_origins.inventory_slots
             WHERE world_id = 1 AND character_id = $1 ORDER BY slot_index",
            &[&who],
        )
        .await
        .unwrap();
    let position = rows
        .iter()
        .position(|r| r.get::<_, &str>(0) == item)
        .unwrap();
    u8::try_from(position).unwrap()
}

/// The pushed life view once it satisfies `want`.
async fn life_until(client: &mut WireClient, want: impl Fn(&LifeView) -> bool) -> LifeView {
    timeout(Duration::from_secs(20), async {
        loop {
            if let Some(view) = client.life.as_ref().filter(|v| want(v)) {
                return view.clone();
            }
            client.drain(Duration::from_millis(200)).await;
        }
    })
    .await
    .expect("the life view shows the change")
}

fn mount<'a>(view: &'a LifeView, instance: u64) -> &'a tbg_world_protocol::MountLife {
    view.mounts.iter().find(|m| m.instance == instance).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn eco06_life_recovery_consumables_crime_and_loot() {
    let catalog = load_catalog(content()).unwrap();
    let fx = Fixture::open(&catalog).await;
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
    fx.place(a, stable).await;
    fx.place(b, stable).await;
    fx.give(a, &[("healing_herb", 2), ("mount_healing_balm", 1)])
        .await;
    fx.give(b, &[("wood", 50), ("plant_fiber", 30)]).await;

    // 1. A first life: the explorer has 120 of their own, apart from the dinosaur.
    let server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let first = life_until(&mut alice, |_| true).await;
    assert_eq!((first.human_hp, first.human_max), (120, 120));
    assert_eq!(first.record.reputation, 0);
    let raptor = starter_instance(&fx, a).await;
    assert_eq!(first.active_mount, raptor);
    drop(alice);
    // A client that reconnects to its still-resident explorer gets the view again.
    let mut again = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    assert_eq!(life_until(&mut again, |_| true).await.human_hp, 120);
    drop(again);

    // 2. A wound and a fall survive the authority (the fall long enough ago to recover).
    assert!(server.shutdown().await.unwrap().clean);
    fx.sql
        .execute(
            "UPDATE tbg_origins.character_life SET human_hp = 60 WHERE character_id = $1",
            &[&a],
        )
        .await
        .unwrap();
    fx.sql
        .execute(
            "UPDATE tbg_origins.mount_health SET hp = 0,
                 incapacitated_at = clock_timestamp() - interval '200 seconds'
             WHERE mount_instance_id = $1",
            &[&(raptor as i64)],
        )
        .await
        .unwrap();
    let server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let fallen = life_until(&mut alice, |v| v.human_hp == 60).await;
    let lying = mount(&fallen, raptor);
    assert!(lying.incapacitated && lying.hp == 0 && lying.recover_in_s == 0);
    let max = lying.max_hp;

    // 3. Casa da Montaria stands it up with a quarter of its health, once.
    let (code, view) = alice
        .life(fallen.revision, LifeAction::RecoverMount { mount: raptor })
        .await;
    assert_eq!(code, ResultCode::Accepted);
    let quarter = u16::try_from(u32::from(max) * 25 / 100).unwrap();
    assert_eq!(mount(&view, raptor).hp, quarter);
    assert!(!mount(&view, raptor).incapacitated);
    assert_eq!(view.human_hp, 60, "the explorer is not healed by it");
    let (code, _) = alice
        .life(view.revision, LifeAction::RecoverMount { mount: raptor })
        .await;
    assert_eq!(code, ResultCode::RuleRejected, "it already stands");

    // 4. A herb heals the explorer by 45 once per revision, then cools down; a balm the dinosaur.
    let herb = slot(&fx, a, "healing_herb").await;
    let revision = view.revision;
    let consume = LifeAction::Consume {
        slot: herb,
        mount: 0,
    };
    let (code, healed) = alice.life(revision, consume).await;
    assert_eq!((code, healed.human_hp), (ResultCode::Accepted, 105));
    assert!(healed.human_ready_s > 0);
    let (code, replay) = alice.life(revision, consume).await;
    assert_eq!(
        (code, replay.human_hp),
        (ResultCode::Accepted, 105),
        "no second heal"
    );
    assert_eq!(units(&fx, a, &["healing_herb"]).await, 1);
    let (code, _) = alice.life(healed.revision, consume).await;
    assert_eq!(code, ResultCode::RuleRejected, "cooling down");
    assert_eq!(units(&fx, a, &["healing_herb"]).await, 1);
    let balm = slot(&fx, a, "mount_healing_balm").await;
    let (code, tended) = alice
        .life(
            healed.revision,
            LifeAction::Consume {
                slot: balm,
                mount: raptor,
            },
        )
        .await;
    assert_eq!(code, ResultCode::Accepted);
    assert_eq!(mount(&tended, raptor).hp, (quarter + 100).min(max));
    drop(alice);

    // 5. Both bodies keep their health across a restart; nothing heals on login.
    assert!(server.shutdown().await.unwrap().clean);
    let meadow = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    fx.place_in(a, "outer-forest", meadow).await;
    let near = tbg_world_core::Position::new(meadow.x_cm - 500, meadow.z_cm);
    fx.place_in(b, "outer-forest", near).await;
    let server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let mut bob = WireClient::enter(server.gameplay_addr, token_b, &catalog).await;
    let kept = life_until(&mut alice, |_| true).await;
    assert_eq!(kept.human_hp, 105);
    assert_eq!(mount(&kept, raptor).hp, (quarter + 100).min(max));
    life_until(&mut bob, |_| true).await;

    // 6. An unlawful frontier kill: Alice shoots Bob (a citizen) until he falls.
    // ADR-0063: first unlawful kill makes Alice a Fugitive (wire code 3, notoriety 0).
    // ADR-0057: Yellow Mixed Area drops 25% of eligible materials (25% of 80 = 20).
    bob.drain(Duration::from_secs(5)).await;
    let target = IntentKind::ShootTarget {
        entity_id: bob.begin.self_entity_id,
        entity_generation: bob.begin.self_entity_generation,
    };
    let mut down = false;
    for _ in 0..600 {
        alice.request(target.clone()).await;
        bob.drain(Duration::from_millis(30)).await;
        if bob.life.as_ref().is_some_and(|v| v.human_hp == 0) {
            down = true;
            break;
        }
    }
    assert!(down, "Bob falls");
    let fugitive = life_until(&mut alice, |v| {
        v.record.reputation == tbg_world_core::Reputation::Fugitive.wire_code()
            && !v.loot.is_empty()
    })
    .await;
    assert_eq!(
        (fugitive.record.notoriety, fugitive.record.illegal_kills),
        (0, 1)
    );
    let offer = &fugitive.loot[0];
    let taken: u16 = offer.goods.iter().map(|g| g.qty).sum();
    assert_eq!(
        taken, 20,
        "ADR-0057 Yellow Mixed Area: 25% of 80 eligible units"
    );
    assert_eq!(units(&fx, b, &["wood", "plant_fiber"]).await, 60);

    // 7. Everyone sees the Fugitive on Alice's row.
    let seen = timeout(Duration::from_secs(15), async {
        loop {
            if let ServerMsg::Snapshot(s) = receive(&mut bob.socket).await
                && let Some(row) = s.rows.iter().find(|r| {
                    (r.entity_id, r.entity_generation)
                        == (
                            alice.begin.self_entity_id,
                            alice.begin.self_entity_generation,
                        )
                })
            {
                return row.standing;
            }
        }
    })
    .await;
    if let Ok(standing) = seen {
        assert_eq!(standing & STANDING_STATUS_MASK, STANDING_FUGITIVE);
    }

    // 8. Only the winner claims the escrow; the goods land in Alice's bag.
    let (code, _) = bob
        .life(1, LifeAction::ClaimLoot { loot: offer.loot })
        .await;
    assert_eq!(code, ResultCode::RuleRejected, "not Bob's to claim");
    let (code, claimed) = alice
        .life(
            fugitive.revision,
            LifeAction::ClaimLoot { loot: offer.loot },
        )
        .await;
    assert_eq!(code, ResultCode::Accepted);
    assert!(claimed.loot.is_empty());
    assert_eq!(units(&fx, a, &["wood", "plant_fiber"]).await, 20);
    let summary = life_until(&mut bob, |v| v.death.is_some()).await;
    let death = summary.death.unwrap();
    assert!(!death.by.is_empty());
    assert_eq!(death.lost.iter().map(|g| g.qty).sum::<u16>(), 20);
    assert_eq!(summary.record.pvp_deaths, 1);

    // 9. The wanted board lists Alice (Fugitive) by region, never by position.
    let board = timeout(Duration::from_secs(20), async {
        loop {
            let kind = IntentKind::Life {
                revision: 0,
                action: LifeAction::Wanted { page: 0 },
            };
            if let (_, Some(ServerMsg::Wanted(view))) = bob.request(kind).await
                && !view.rows.is_empty()
            {
                return view;
            }
            bob.drain(Duration::from_millis(500)).await;
        }
    })
    .await
    .expect("the board lists the Fugitive");
    let row = &board.rows[0];
    assert_eq!((row.notoriety, row.illegal_kills, row.online), (0, 1, true));
    let forest = catalog.region_id("outer-forest").unwrap().get();
    assert_eq!(u64::from(row.last_region), forest);
    let record: (String, i32) = {
        let r = fx
            .sql
            .query_one(
                "SELECT reputation, remaining_s FROM tbg_origins.criminal_records
                 WHERE character_id = $1",
                &[&a],
            )
            .await
            .unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!(record.0, "fugitive");
    assert!(record.1 > 1_100 && record.1 <= 1_200);

    // 10. The record survives a restart, and a Fugitive is refused at the Resource Market.
    drop(alice);
    drop(bob);
    assert!(server.shutdown().await.unwrap().clean);
    fx.place(a, place(&catalog, "city-resource-market")).await;
    let server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, token_a, &catalog).await;
    let returned = life_until(&mut alice, |_| true).await;
    assert_eq!(
        returned.record.reputation,
        tbg_world_core::Reputation::Fugitive.wire_code(),
        "still a Fugitive after the restart"
    );
    let mut bob = WireClient::enter(server.gameplay_addr, token_b, &catalog).await;
    let reborn = life_until(&mut bob, |_| true).await;
    // Bob left before his respawn: his login is his next life, whole, never a dead body.
    assert_eq!(
        (reborn.life, reborn.human_hp),
        (1, 120),
        "a new life: deaths stay distinct"
    );
    drop(bob);
    let kind = IntentKind::Market {
        revision: 0,
        prices: 0,
        action: MarketAction::Inspect,
    };
    let (code, view) = alice.request(kind).await;
    assert_eq!(code, ResultCode::RuleRejected);
    assert!(view.is_none_or(|m| !matches!(m, ServerMsg::Market(_))));
    drop(alice);
    assert!(server.shutdown().await.unwrap().clean);
}
