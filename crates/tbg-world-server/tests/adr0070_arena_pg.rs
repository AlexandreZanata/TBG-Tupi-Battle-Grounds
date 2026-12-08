//! ADR-0070 Ancestral Arena through the real server, wire client and disposable PostgreSQL
//! (`ARENA-I06`, `ARENA-I08`, `C007`, `C015`):
//! - The arena answers every request with a fresh view; requests outside the arena region are
//!   refused without a view.
//! - A duel runs challenge -> accept -> countdown -> live; a fighter who steps off forfeits.
//! - The finished bout is written once to `arena_bouts`, credits `arena_records`, and the
//!   record survives a restart; nothing else of either explorer changes (no coins, no items).
//! Run with:
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test adr0070_arena_pg -- --ignored --test-threads=1`

mod city_support;

use city_support::*;
use tbg_world_core::Position;
use tbg_world_protocol::{ArenaAction, ArenaResult, ResultCode};
use tbg_world_server::{load_catalog, persistence::Database};

const ARENA: &str = "ancestral-arena";

async fn record(fx: &Fixture, who: i64) -> Option<(i32, i32, i32)> {
    fx.sql
        .query_opt(
            "SELECT wins, losses, draws FROM tbg_origins.arena_records
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .unwrap()
        .map(|row| (row.get(0), row.get(1), row.get(2)))
}

async fn bouts(fx: &Fixture) -> i64 {
    fx.sql
        .query_one("SELECT count(*) FROM tbg_origins.arena_bouts", &[])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn adr0070_duel_forfeit_is_recorded_once_and_costs_nothing() {
    let catalog = load_catalog(content()).unwrap();
    let mut fx = Fixture::open(&catalog).await;
    let issuer = Database::open(&fx.runtime, &catalog).await.unwrap();
    let (tok_a, tok_b) = (token(), token());
    let alice_id = number(
        issuer
            .issue_credential(&tok_a, LIFETIME)
            .await
            .unwrap()
            .character,
    );
    let bruno_id = number(
        issuer
            .issue_credential(&tok_b, LIFETIME)
            .await
            .unwrap()
            .character,
    );
    drop(issuer);
    let arena = catalog.region(ARENA).unwrap().arena().unwrap().clone();
    fx.place_in(alice_id, ARENA, arena.preparation(0)).await;
    fx.place_in(bruno_id, ARENA, arena.preparation(1)).await;
    fx.reward(alice_id, 40, "adr0070-wallet-a").await;
    fx.reward(bruno_id, 40, "adr0070-wallet-b").await;
    let wallets = (fx.wallet(alice_id).await, fx.wallet(bruno_id).await);

    let server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, tok_a, &catalog).await;
    let mut bruno = WireClient::enter(server.gameplay_addr, tok_b, &catalog).await;

    // Every request answers with a view; the preparation hall is too far to enter from.
    let (code, view) = alice.arena_intent(ArenaAction::Inspect).await;
    assert_eq!(
        (code, view.result),
        (ResultCode::Accepted, ArenaResult::Ready)
    );
    assert_eq!(view.region_id, 15);
    assert!(!view.entrant && view.bouts.is_empty());
    let (code, view) = alice.arena_intent(ArenaAction::Enter).await;
    assert_eq!(
        (code, view.result),
        (ResultCode::RuleRejected, ArenaResult::NotHere)
    );

    // Challenge -> accept: both fighters are placed on a lane and the countdown runs.
    let (code, _) = alice
        .arena_intent(ArenaAction::Invite {
            character_id: u64::try_from(bruno_id).unwrap(),
            group: false,
        })
        .await;
    assert_eq!(code, ResultCode::Accepted);
    let incoming = bruno.await_arena(|v| !v.incoming.is_empty()).await;
    let invite = incoming.incoming[0].invite;
    assert_eq!(
        incoming.incoming[0].character_id,
        u64::try_from(alice_id).unwrap()
    );
    let (code, view) = bruno.arena_intent(ArenaAction::Accept { invite }).await;
    assert_eq!(
        (code, view.result),
        (ResultCode::Accepted, ArenaResult::Applied)
    );
    assert!(view.entrant);
    let (bout, side) = view.bout.expect("bruno fights in the new bout");
    assert_eq!(side, 1);
    let live = alice
        .await_arena(|v| v.bouts.iter().any(|b| b.bout == bout && b.live))
        .await;
    assert_eq!(live.bout, Some((bout, 0)));

    // Bruno steps off: the bout ends at once in Alice's favour and both are released.
    let (code, _) = bruno.arena_intent(ArenaAction::Leave).await;
    assert_eq!(code, ResultCode::Accepted);
    let after = alice
        .await_arena(|v| v.bouts.is_empty() && !v.entrant && v.record.wins == 1)
        .await;
    assert_eq!(after.record.losses, 0);
    let bruno_view = bruno.await_arena(|v| v.record.losses == 1).await;
    assert!(
        bruno_view.cooldown_seconds > 0,
        "a forfeit starts the rejoin wait"
    );

    assert_eq!(bouts(&fx).await, 1);
    assert_eq!(record(&fx, alice_id).await, Some((1, 0, 0)));
    assert_eq!(record(&fx, bruno_id).await, Some((0, 1, 0)));
    // The arena never pays or charges: wallets are exactly as before.
    assert_eq!(
        (fx.wallet(alice_id).await, fx.wallet(bruno_id).await),
        wallets
    );

    // The record is durable and comes back with the next login.
    drop((alice, bruno));
    let server = restart(server, &fx, &[]).await;
    let mut alice = WireClient::enter(server.gameplay_addr, tok_a, &catalog).await;
    // The record loads asynchronously after login; the authority pushes the arena view to an
    // explorer in the arena region on its own and again when the record lands.
    let view = alice.await_arena(|v| v.record.wins == 1).await;
    assert_eq!(view.record.losses, 0);
    assert_eq!(bouts(&fx).await, 1, "a bout is written exactly once");
    assert!(server.shutdown().await.unwrap().clean);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires scripts/origins-db-fixture.sh"]
async fn adr0070_requests_outside_the_arena_region_are_refused() {
    let catalog = load_catalog(content()).unwrap();
    let fx = Fixture::open(&catalog).await;
    let issuer = Database::open(&fx.runtime, &catalog).await.unwrap();
    let tok = token();
    let who = number(
        issuer
            .issue_credential(&tok, LIFETIME)
            .await
            .unwrap()
            .character,
    );
    drop(issuer);
    fx.place(who, Position::new(0, 0)).await;
    let server = serve(&fx).await;
    let mut alice = WireClient::enter(server.gameplay_addr, tok, &catalog).await;
    // No arena in this region: refused, and no arena view is pushed to a non-arena region.
    let (code, view) = alice.arena_answer(ArenaAction::Enter).await;
    assert_eq!(code, ResultCode::RuleRejected);
    assert!(view.is_none());
    let (code, view) = alice.arena_answer(ArenaAction::Inspect).await;
    assert_eq!(code, ResultCode::RuleRejected);
    assert!(view.is_none());
    assert!(server.shutdown().await.unwrap().clean);
}
