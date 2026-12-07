//! ADR-0067 Chronicles of the Frontier over the real server and wire client on disposable
//! PostgreSQL (`C020`, `C015`, `C016`):
//! - A pending explorer gets the campaign's first quest on admission (C-E01) and a full view.
//! - Hostile intents are refused at the boundary: stale and future revisions, unknown NPCs and
//!   quests, claims before the objectives, interface floods and NPCs out of reach (W-01).
//! - Talking to the NPC completes the step; the claim pays the coins durably before the view
//!   shows them (C-R01), and a second claim pays nothing.
//! - Reconnecting restores the journal: the quest done, the campaign started, the next offer.
//! - An existing explorer stays optional and is not re-onboarded (C-E01).
//!
//! The test runs over the shipped content: Aruan, the Master of Apprentices, stands in
//! Beginners' City and the new explorer is placed beside the lodge.
//!
//! Run with:
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test adr0067_chronicles_pg -- --ignored --test-threads=1`

mod city_support;

use city_support::*;
use tbg_world_core::Position;
use tbg_world_core::content::Catalog;
use tbg_world_protocol::{
    ChronicleAction, ChronicleCampaign, ChronicleResult, ChronicleStatus, ChronicleUiAction,
    ResultCode,
};
use tbg_world_server::{load_catalog, persistence::Database};

const ARUAN: &str = "resident-aruan";
const CITY: &str = "beginners-city";
const FIRST: &str = "ch01_q01_welcome";
const SECOND: &str = "ch01_q02_gear_and_map";

/// A map place of Beginners' City; the lodge marker stands 1.7 m from Aruan.
fn city_place(catalog: &Catalog, id: &str) -> Position {
    let city = catalog.region(CITY).unwrap();
    let p = city.map_places().iter().find(|p| p.id == id).unwrap();
    Position::new(p.x_cm, p.z_cm)
}

async fn set_campaign(fx: &Fixture, who: i64, campaign: &str) {
    fx.sql
        .execute(
            "INSERT INTO tbg_origins.chronicle_state (world_id, character_id, campaign)
             VALUES (1, $1, $2)
             ON CONFLICT (world_id, character_id) DO UPDATE SET campaign = excluded.campaign",
            &[&who, &campaign],
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn adr0067_first_quest_flow_hostile_intents_and_reconnect() {
    let catalog = load_catalog(content()).unwrap();
    let fx = Fixture::open(&catalog).await;
    let issuer = Database::open(&fx.runtime, &catalog).await.unwrap();
    let (tok, veteran_tok) = (token(), token());
    let who = number(
        issuer
            .issue_credential(&tok, LIFETIME)
            .await
            .unwrap()
            .character,
    );
    let veteran = number(
        issuer
            .issue_credential(&veteran_tok, LIFETIME)
            .await
            .unwrap()
            .character,
    );
    drop(issuer);
    // `who` plays as a brand-new explorer; `veteran` existed before the Chronicles.
    set_campaign(&fx, who, "pending").await;
    fx.place_in(who, CITY, city_place(&catalog, "beginners-aruan"))
        .await;
    let before = fx.wallet(who).await;

    let server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, tok, &catalog).await;
    // C-E01: the first quest is accepted on admission and shown in a full view.
    let first = alice
        .await_chronicles(|v| v.full && v.active.iter().any(|a| a.quest == FIRST))
        .await
        .expect("a full view with the first quest");
    assert_eq!(first.campaign, ChronicleCampaign::Pending);

    // W-01: revisions out of order are answered with the whole journal.
    let next = alice.chronicle_revision();
    let (_, stale) = alice
        .chronicle(
            next.saturating_sub(1),
            ChronicleAction::Accept {
                quest: SECOND.into(),
            },
        )
        .await;
    let stale = stale.expect("a stale answer");
    assert_eq!(stale.result, ChronicleResult::Stale);
    assert!(stale.full);
    let (_, future) = alice
        .chronicle(
            next + 5,
            ChronicleAction::Accept {
                quest: SECOND.into(),
            },
        )
        .await;
    assert_eq!(future.unwrap().result, ChronicleResult::Conflict);
    // Unknown quests and NPCs, a claim before the objective, an unoffered quest.
    let rev = alice.chronicle_revision();
    let (_, unknown) = alice
        .chronicle(
            rev,
            ChronicleAction::Claim {
                quest: "no_such_quest".into(),
            },
        )
        .await;
    assert_eq!(unknown.unwrap().result, ChronicleResult::UnknownTarget);
    let rev = alice.chronicle_revision();
    let (_, early) = alice
        .chronicle(
            rev,
            ChronicleAction::Claim {
                quest: FIRST.into(),
            },
        )
        .await;
    assert_eq!(early.unwrap().result, ChronicleResult::NotReady);
    let rev = alice.chronicle_revision();
    let (_, locked) = alice
        .chronicle(
            rev,
            ChronicleAction::Accept {
                quest: SECOND.into(),
            },
        )
        .await;
    assert_ne!(locked.unwrap().result, ChronicleResult::Applied);
    let (_, nobody) = alice
        .chronicle(
            0,
            ChronicleAction::Talk {
                npc: "resident-nobody".into(),
            },
        )
        .await;
    assert_eq!(nobody.unwrap().result, ChronicleResult::UnknownTarget);
    // Interface acknowledgements are rate limited.
    let mut refused = 0;
    for _ in 0..8 {
        let (code, _) = alice
            .chronicle(
                0,
                ChronicleAction::Ui {
                    action: ChronicleUiAction::JournalOpened,
                },
            )
            .await;
        refused += usize::from(code == ResultCode::RuleRejected);
    }
    assert!(refused >= 3, "a flood is refused, got {refused} refusals");

    // Talking to the NPC completes the step; the claim pays only after its commit.
    let (_, talked) = alice
        .chronicle(0, ChronicleAction::Talk { npc: ARUAN.into() })
        .await;
    let talked = talked.unwrap();
    assert_eq!(talked.result, ChronicleResult::Applied);
    let ready = alice
        .await_chronicles(|v| {
            v.active
                .iter()
                .any(|a| a.quest == FIRST && a.status == ChronicleStatus::Ready)
        })
        .await;
    assert!(ready.is_some(), "the quest turned ready");
    let rev = alice.chronicle_revision();
    let (code, paid) = alice
        .chronicle(
            rev,
            ChronicleAction::Claim {
                quest: FIRST.into(),
            },
        )
        .await;
    assert_eq!(code, ResultCode::Accepted);
    let paid = paid.expect("the claim answer");
    assert_eq!(paid.result, ChronicleResult::Applied);
    assert_eq!(
        paid.wallet_balance,
        Some(u64::try_from(before + 5).unwrap())
    );
    assert_eq!(fx.wallet(who).await, before + 5, "the coins are durable");
    assert!(paid.closed.iter().any(|q| q == FIRST) || paid.done.iter().any(|q| q == FIRST));
    let rev = alice.chronicle_revision();
    let (_, twice) = alice
        .chronicle(
            rev,
            ChronicleAction::Claim {
                quest: FIRST.into(),
            },
        )
        .await;
    assert_ne!(twice.unwrap().result, ChronicleResult::Applied);
    assert_eq!(
        fx.wallet(who).await,
        before + 5,
        "a second claim pays nothing"
    );
    drop(alice);

    // Reconnect far from the NPC: the journal survives and the NPC is out of reach.
    assert!(server.shutdown().await.unwrap().clean);
    fx.place_in(who, CITY, city_place(&catalog, "beginners-plaza"))
        .await;
    let server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, tok, &catalog).await;
    let back = alice
        .await_chronicles(|v| v.full)
        .await
        .expect("a full view after reconnecting");
    assert!(back.done.iter().any(|q| q == FIRST));
    assert_eq!(back.campaign, ChronicleCampaign::Started);
    assert!(back.offers.iter().any(|o| o.quest == SECOND));
    let (_, far) = alice
        .chronicle(0, ChronicleAction::Talk { npc: ARUAN.into() })
        .await;
    assert_eq!(far.unwrap().result, ChronicleResult::TooFar);

    // C-E01: the existing explorer is not re-onboarded.
    let mut bob = WireClient::enter(server.gameplay_addr, veteran_tok, &catalog).await;
    let journal = bob
        .await_chronicles(|v| v.full)
        .await
        .expect("a full view for the veteran");
    assert_eq!(journal.campaign, ChronicleCampaign::Optional);
    assert!(
        journal.active.is_empty(),
        "nothing was accepted for the veteran"
    );
    let stored: String = fx
        .sql
        .query_one(
            "SELECT campaign FROM tbg_origins.chronicle_state WHERE character_id = $1",
            &[&veteran],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored, "optional");
    drop((alice, bob));
    assert!(server.shutdown().await.unwrap().clean);
}

/// Two new explorers beside Aruan at once: journals, markers, coins and claims never mix, and
/// each claim pays exactly once (C-R01, P-06).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn adr0067_two_new_explorers_progress_and_claim_independently() {
    let catalog = load_catalog(content()).unwrap();
    let fx = Fixture::open(&catalog).await;
    let issuer = Database::open(&fx.runtime, &catalog).await.unwrap();
    let (tok_a, tok_b) = (token(), token());
    let a = number(
        issuer
            .issue_credential(&tok_a, LIFETIME)
            .await
            .unwrap()
            .character,
    );
    let b = number(
        issuer
            .issue_credential(&tok_b, LIFETIME)
            .await
            .unwrap()
            .character,
    );
    drop(issuer);
    for who in [a, b] {
        set_campaign(&fx, who, "pending").await;
        fx.place_in(who, CITY, city_place(&catalog, "beginners-aruan"))
            .await;
    }
    let (before_a, before_b) = (fx.wallet(a).await, fx.wallet(b).await);
    let server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, tok_a, &catalog).await;
    let mut bruno = WireClient::enter(server.gameplay_addr, tok_b, &catalog).await;
    for client in [&mut alice, &mut bruno] {
        let first = client
            .await_chronicles(|v| v.full && v.active.iter().any(|q| q.quest == FIRST))
            .await
            .expect("each new explorer gets the first quest");
        assert_eq!(first.campaign, ChronicleCampaign::Pending);
    }

    // Only Alice talks to Aruan: Bruno's journal stays where it was.
    let (_, talked) = alice
        .chronicle(0, ChronicleAction::Talk { npc: ARUAN.into() })
        .await;
    assert_eq!(talked.unwrap().result, ChronicleResult::Applied);
    assert!(
        alice
            .await_chronicles(|v| v
                .active
                .iter()
                .any(|q| q.quest == FIRST && q.status == ChronicleStatus::Ready))
            .await
            .is_some()
    );
    let (_, early) = bruno
        .chronicle(
            bruno.chronicle_revision(),
            ChronicleAction::Claim {
                quest: FIRST.into(),
            },
        )
        .await;
    assert_eq!(
        early.unwrap().result,
        ChronicleResult::NotReady,
        "Alice's progress is not Bruno's"
    );

    // Bruno talks later; both claim, each is paid once and only for their own quest.
    let (_, talked) = bruno
        .chronicle(0, ChronicleAction::Talk { npc: ARUAN.into() })
        .await;
    assert_eq!(talked.unwrap().result, ChronicleResult::Applied);
    assert!(
        bruno
            .await_chronicles(|v| v
                .active
                .iter()
                .any(|q| q.quest == FIRST && q.status == ChronicleStatus::Ready))
            .await
            .is_some()
    );
    let (ra, rb) = (alice.chronicle_revision(), bruno.chronicle_revision());
    let claim = || ChronicleAction::Claim {
        quest: FIRST.into(),
    };
    let ((_, paid_a), (_, paid_b)) =
        tokio::join!(alice.chronicle(ra, claim()), bruno.chronicle(rb, claim()));
    assert_eq!(paid_a.unwrap().result, ChronicleResult::Applied);
    assert_eq!(paid_b.unwrap().result, ChronicleResult::Applied);
    assert_eq!(fx.wallet(a).await, before_a + 5);
    assert_eq!(fx.wallet(b).await, before_b + 5);
    let claims: i64 = fx
        .sql
        .query_one(
            "SELECT count(*) FROM tbg_origins.chronicle_claims
             WHERE quest_id = $1 AND character_id = ANY($2)",
            &[&FIRST, &vec![a, b]],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(claims, 2, "one durable claim per explorer");
    drop((alice, bruno));
    assert!(server.shutdown().await.unwrap().clean);
}
