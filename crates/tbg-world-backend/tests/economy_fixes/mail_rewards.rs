//! Mail escrow safety, expiry refunds, reward rehearsal, and admin replay/rights (`BE006`, `BE010`, `BE014`, `BE016`).

//! an effect, and reconciliation stays green throughout.

use tbg_world_backend::accounts::AccountRole;
use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::{SeededRng, Uuid128};
use tbg_world_backend::items::ItemLocation;
use tbg_world_backend::loot::{KillPosition, KillRewardKey};

use crate::support::{engine, fill_pending, fill_slots, grant, player};

#[test]
fn mail_with_a_bad_attachment_keeps_the_tokens() {
    let mut engine = engine();
    let (_, sender) = player(&mut engine, "mailer_a", 100, 1);
    let (_, recipient) = player(&mut engine, "mailer_b", 0, 2);
    let bogus = Uuid128::from_u128(0xdead);
    let sent = engine.send_mail(
        sender,
        recipient,
        "gift",
        "",
        100,
        Some(bogus),
        60_000,
        Uuid128::from_u128(3),
        2_000,
    );
    assert!(sent.is_err());
    assert_eq!(engine.ledger.balance(sender).available, 100);
    engine.reconcile_economy().unwrap();
}

#[test]
fn expired_mail_returns_tokens_and_item_to_the_sender_once() {
    let mut engine = engine();
    let (_, sender) = player(&mut engine, "refund_a", 80, 1);
    let (_, recipient) = player(&mut engine, "refund_b", 0, 2);
    let charm = grant(&mut engine, sender, "bone_amulet", 3);
    let mail = engine
        .send_mail(
            sender,
            recipient,
            "late",
            "",
            50,
            Some(charm),
            1_000,
            Uuid128::from_u128(4),
            2_000,
        )
        .unwrap();
    assert_eq!(engine.ledger.balance(sender).available, 30);
    assert!(
        engine
            .refund_expired_mail(mail, Uuid128::from_u128(5), 2_500)
            .is_err(),
        "not expired yet"
    );
    assert_eq!(engine.expired_unsettled_mail(3_000), vec![mail]);
    engine
        .refund_expired_mail(mail, Uuid128::from_u128(6), 3_000)
        .unwrap();
    engine
        .refund_expired_mail(mail, Uuid128::from_u128(6), 3_001)
        .unwrap();
    assert!(
        engine
            .refund_expired_mail(mail, Uuid128::from_u128(7), 3_002)
            .is_err()
    );
    assert_eq!(engine.ledger.balance(sender).available, 80);
    assert!(matches!(
        engine.items.get(charm).unwrap().location,
        ItemLocation::Inventory { character_id, .. } if character_id == sender
    ));
    assert!(
        engine
            .claim_mail_attachments(recipient, mail, Uuid128::from_u128(8), 3_003)
            .is_err()
    );
    engine.reconcile_economy().unwrap();
}

#[test]
fn an_event_claim_that_cannot_deliver_changes_nothing() {
    let mut engine = engine();
    let (_, hero) = player(&mut engine, "eventful", 0, 1);
    let cat = engine.catalog().clone();
    engine
        .world_events
        .schedule_or_start(&cat, "ancestral_hunt", 1, 2_000, 2_200)
        .unwrap();
    engine
        .world_events
        .record_participation("ancestral_hunt", 1, hero, 5, 2_210)
        .unwrap();
    fill_slots(&mut engine, hero, 100);
    fill_pending(&mut engine, hero, 500);
    let full =
        engine.claim_world_event_reward(hero, "ancestral_hunt", 1, Uuid128::from_u128(7), 2_220);
    assert!(matches!(full, Err(BackendError::PendingRewardsFull)));
    assert_eq!(
        engine.ledger.balance(hero).available,
        0,
        "no tokens before the items fit"
    );
    // Scheduling the occurrence again keeps it as it was.
    engine
        .world_events
        .schedule_or_start(&cat, "ancestral_hunt", 1, 2_000, 2_230)
        .unwrap();
    // Free one slot: the claim now succeeds, once.
    let first = engine.inventories[&hero]
        .slots
        .values()
        .find_map(|s| s.instance_id)
        .unwrap();
    engine
        .inventories
        .get_mut(&hero)
        .unwrap()
        .remove_instance(first)
        .unwrap();
    engine
        .items
        .move_instance(first, Some(hero), ItemLocation::Destroyed)
        .unwrap();
    engine
        .claim_world_event_reward(hero, "ancestral_hunt", 1, Uuid128::from_u128(8), 2_240)
        .unwrap();
    engine
        .world_events
        .schedule_or_start(&cat, "ancestral_hunt", 1, 2_000, 2_250)
        .unwrap();
    assert!(
        engine
            .claim_world_event_reward(hero, "ancestral_hunt", 1, Uuid128::from_u128(9), 2_260)
            .is_err(),
        "rescheduling never reopens a claimed reward"
    );
}

#[test]
fn a_kill_reward_lands_whole_or_not_at_all() {
    for seed in 0..20u64 {
        let mut engine = engine();
        let (_, hunter) = player(&mut engine, "hunter", 0, 1);
        engine.characters.get_mut(&hunter).unwrap().region_id = "outer-forest".into();
        let kill_pos = KillPosition::new("outer-forest", 1_200, 800);
        fill_slots(&mut engine, hunter, 100);
        // One slot free, the pending box full: multi-drop loot must not half-land.
        let first = engine.inventories[&hunter]
            .slots
            .values()
            .find_map(|s| s.instance_id)
            .unwrap();
        engine
            .inventories
            .get_mut(&hunter)
            .unwrap()
            .remove_instance(first)
            .unwrap();
        engine
            .items
            .move_instance(first, Some(hunter), ItemLocation::Destroyed)
            .unwrap();
        fill_pending(&mut engine, hunter, 500);
        let before = engine.inventories[&hunter].slots.len();
        let key = KillRewardKey {
            world_id: 1,
            region_run_id: Uuid128::from_u128(9),
            spawn_ordinal: seed + 1,
        };
        let mut rng = SeededRng::new(seed);
        let outcome = engine.settle_creature_kill_reward(
            hunter,
            "toxodon_ancestral",
            &kill_pos,
            key,
            &mut rng,
            Uuid128::from_u128(1_000 + u128::from(seed)),
            3_000,
        );
        if outcome.is_err() {
            assert_eq!(
                engine.inventories[&hunter].slots.len(),
                before,
                "seed {seed}: no partial drop"
            );
            assert_eq!(
                engine.ledger.balance(hunter).available,
                0,
                "seed {seed}: no partial tokens"
            );
        }
        engine.reconcile_economy().unwrap();
    }
}

#[test]
fn admin_replays_and_content_rights() {
    let mut engine = engine();
    let (account, _) = player(&mut engine, "suspect", 0, 1);
    let op = Uuid128::from_u128(77);
    let first = engine
        .admin_set_account_suspension(
            "op-1",
            AccountRole::Moderator,
            account,
            true,
            "spam reports",
            op,
            2_000,
        )
        .unwrap();
    let generation = engine
        .accounts
        .get_account(account)
        .unwrap()
        .session_generation;
    let again = engine
        .admin_set_account_suspension(
            "op-1",
            AccountRole::Moderator,
            account,
            true,
            "spam reports",
            op,
            2_001,
        )
        .unwrap();
    assert_eq!(first, again, "a replay returns the same audit entry");
    assert_eq!(
        engine
            .accounts
            .get_account(account)
            .unwrap()
            .session_generation,
        generation
    );
    let catalog = engine.catalog().clone();
    let publish = engine.admin_publish_content(
        "mod-1",
        AccountRole::Moderator,
        catalog,
        "refresh content",
        Uuid128::from_u128(78),
        2_002,
    );
    assert!(matches!(publish, Err(BackendError::PermissionDenied(_))));
}
