//! Regression tests for all F2 `BackendEngine` façades (`BE003`, `BE005`, `BE014`, `BE015`, `BE017`, `C019`).

use std::path::PathBuf;

use tbg_world_backend::accounts::{AccountRole, AuthConfig};
use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::engine::{
    BackendEngine, TERRITORY_CONTEST_COOLDOWN_MS, TERRITORY_CONTEST_POINTS,
};
use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::{OperationId, Uuid128, sha256_bytes};
use tbg_world_backend::items::ItemLocation;
use tbg_world_backend::social::GuildRole;

fn test_engine() -> BackendEngine {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
    let catalog = BackendCatalog::load_from_dir(&root).unwrap();
    BackendEngine::new(1, catalog, AuthConfig::fast_test(), 1_000)
}

fn op(n: u128) -> OperationId {
    Uuid128::from_u128(0x0195_0000_0000_7000_8000_0000_0000_0000 | n)
}

#[test]
fn inventory_storage_and_pending_reward_facades_preserve_reconciliation() {
    let mut engine = test_engine();
    let acc = engine
        .accounts
        .register(
            "f2_bag_owner",
            None,
            "StrongPass!2026",
            AccountRole::Player,
            "ip1",
            1_000,
        )
        .unwrap();
    let ch = engine.create_character(acc, "BagHero", "capital").unwrap();
    let cat = engine.catalog().clone();

    engine
        .inventories
        .get_mut(&ch)
        .unwrap()
        .add_stack(&cat, "healing_herb", 10)
        .unwrap();
    engine.items.record_tx(
        op(1),
        Some(ch),
        "healing_herb",
        None,
        10,
        "test_seed",
        1_010,
    );

    // Split slot 0 (10) -> slot 5 (4), leaving 6 in slot 0.
    engine.inventory_split(ch, 0, 5, 4).unwrap();
    assert_eq!(engine.inventories[&ch].slots[&0].quantity, 6);
    assert_eq!(engine.inventories[&ch].slots[&5].quantity, 4);

    // Move slot 5 -> slot 6.
    engine.inventory_move(ch, 5, 6).unwrap();
    assert!(!engine.inventories[&ch].slots.contains_key(&5));
    assert_eq!(engine.inventories[&ch].slots[&6].quantity, 4);

    // Merge slot 6 back into slot 0.
    engine.inventory_merge(ch, 6, 0).unwrap();
    assert_eq!(engine.inventories[&ch].slots[&0].quantity, 10);
    assert!(!engine.inventories[&ch].slots.contains_key(&6));

    // Deposit and withdraw stack with idempotency replay.
    engine
        .storage_deposit_stack(ch, "healing_herb", 6, op(2), 1_020)
        .unwrap();
    engine
        .storage_deposit_stack(ch, "healing_herb", 6, op(2), 1_025)
        .unwrap();
    assert_eq!(engine.inventories[&ch].count_available("healing_herb"), 4);

    engine
        .storage_withdraw_stack(ch, "healing_herb", 2, op(3), 1_030)
        .unwrap();
    assert_eq!(engine.inventories[&ch].count_available("healing_herb"), 6);

    // Unique item instance deposit/withdraw + destroy with idempotency.
    let bow = engine
        .items
        .mint_instance(
            &cat,
            "besta_tupi",
            ch,
            ItemLocation::Inventory {
                character_id: ch,
                slot: 1,
            },
            op(4),
            "test_mint",
            1_040,
        )
        .unwrap();
    engine
        .inventories
        .get_mut(&ch)
        .unwrap()
        .add_instance(&mut engine.items, bow)
        .unwrap();
    let storage_slot = engine
        .storage_deposit_instance(ch, bow, op(5), 1_050)
        .unwrap();
    assert_eq!(
        engine
            .storage_deposit_instance(ch, bow, op(5), 1_055)
            .unwrap(),
        storage_slot
    );
    assert_eq!(
        engine.items.get(bow).unwrap().location,
        ItemLocation::Storage {
            character_id: ch,
            slot: storage_slot
        }
    );
    let inv_slot = engine
        .storage_withdraw_instance(ch, bow, op(6), 1_060)
        .unwrap();
    assert_eq!(
        engine.items.get(bow).unwrap().location,
        ItemLocation::Inventory {
            character_id: ch,
            slot: inv_slot
        }
    );

    // Fill remaining inventory slots to force a reward into pending_rewards, then free a slot & claim.
    engine
        .inventory_destroy(ch, inv_slot, op(7), 1_070)
        .unwrap();
    assert_eq!(
        engine.items.get(bow).unwrap().location,
        ItemLocation::Destroyed
    );

    // Spill an item into pending_rewards by temporarily capping capacity to current slots.
    engine.inventories.get_mut(&ch).unwrap().capacity = engine.inventories[&ch].slots.len();
    let spilled = engine
        .inventories
        .get_mut(&ch)
        .unwrap()
        .deliver_reward_item(
            &cat,
            &mut engine.items,
            "wood",
            3,
            op(8),
            "test_pending",
            1_080,
        )
        .unwrap();
    assert!(spilled);
    let reward_id = engine.inventories[&ch].pending_rewards[0].reward_id;
    engine.inventories.get_mut(&ch).unwrap().capacity = 30;
    engine
        .claim_pending_reward(ch, reward_id, op(9), 1_090)
        .unwrap();
    engine
        .claim_pending_reward(ch, reward_id, op(9), 1_095)
        .unwrap();
    assert!(engine.inventories[&ch].pending_rewards.is_empty());
    assert_eq!(engine.inventories[&ch].count_available("wood"), 3);

    engine.reconcile_economy().unwrap();
}

#[test]
fn mount_quest_party_guild_territory_and_preview_claim_facades() {
    let mut engine = test_engine();
    let acc1 = engine
        .accounts
        .register(
            "f2_leader",
            None,
            "StrongPass!2026",
            AccountRole::Player,
            "ip1",
            2_000,
        )
        .unwrap();
    let acc2 = engine
        .accounts
        .register(
            "f2_member",
            None,
            "StrongPass!2026",
            AccountRole::Player,
            "ip2",
            2_001,
        )
        .unwrap();
    let c1 = engine
        .create_character(acc1, "Leader", "outer-forest")
        .unwrap();
    let c2 = engine
        .create_character(acc2, "Member", "outer-forest")
        .unwrap();
    let cat = engine.catalog().clone();

    // SwitchMount after unlocking a second mount at required level.
    {
        let p = engine.characters.get_mut(&c1).unwrap();
        p.grant_xp(5_000, &cat);
        p.unlock_mount("carnotaurus_forest", &cat).unwrap();
    }
    engine.switch_mount(c1, "carnotaurus_forest").unwrap();
    assert_eq!(engine.characters[&c1].active_mount_id, "carnotaurus_forest");
    assert!(matches!(
        engine.switch_mount(c1, "not_owned"),
        Err(BackendError::NotFound(_))
    ));

    // QuestAccept facade.
    let progress = engine.quest_accept(c1, "ch01_q01_welcome", 2_010).unwrap();
    assert_eq!(progress.quest_id, "ch01_q01_welcome");

    // Party create -> invite -> accept.
    let party_id = engine.party_create(c1).unwrap();
    engine.party_invite(party_id, c1, c2).unwrap();
    engine.party_accept_invite(party_id, c2).unwrap();
    assert_eq!(engine.social.parties[&party_id].members.len(), 2);

    // Guild create -> add member -> set role -> territory contest (server-scored) -> kick.
    let guild_id = engine
        .guild_create(c1, "Guardioes Tupi", op(20), 2_020)
        .unwrap();
    assert_eq!(
        engine
            .guild_create(c1, "Guardioes Tupi", op(20), 2_021)
            .unwrap(),
        guild_id
    );
    engine.guild_add_member(guild_id, c1, c2).unwrap();
    engine
        .guild_set_role(guild_id, c1, c2, GuildRole::Officer)
        .unwrap();

    engine
        .territories
        .open_contest_window("outer_forest_outpost", true, 50_000)
        .unwrap();
    let step = engine
        .territory_contest(c1, "outer_forest_outpost", 2_100)
        .unwrap();
    assert_eq!(step.points_awarded, TERRITORY_CONTEST_POINTS);
    assert_eq!(step.control_progress, TERRITORY_CONTEST_POINTS);
    assert!(!step.captured);

    // Per-character cooldown enforced on server clock.
    assert!(matches!(
        engine.territory_contest(
            c1,
            "outer_forest_outpost",
            2_100 + TERRITORY_CONTEST_COOLDOWN_MS - 1
        ),
        Err(BackendError::RateLimited(_))
    ));
    let step2 = engine
        .territory_contest(
            c1,
            "outer_forest_outpost",
            2_100 + TERRITORY_CONTEST_COOLDOWN_MS,
        )
        .unwrap();
    assert_eq!(step2.control_progress, 2 * TERRITORY_CONTEST_POINTS);

    // Wrong region refused.
    engine.characters.get_mut(&c2).unwrap().region_id = "capital".into();
    assert!(matches!(
        engine.territory_contest(c2, "outer_forest_outpost", 8_000),
        Err(BackendError::OutOfRange(_))
    ));

    engine.guild_kick_member(guild_id, c1, c2).unwrap();
    assert!(!engine.social.guilds[&guild_id].members.contains_key(&c2));

    // ClaimPreviewCharacter: single-use, audited, idempotent on replay, refused for another account.
    let dev_digest = sha256_bytes(b"preview-dev-token-42");
    let claimed = engine
        .claim_preview_character(
            acc1,
            42,
            dev_digest,
            "PreviewScout",
            "capital",
            op(25),
            9_000,
        )
        .unwrap();
    assert_eq!(claimed, 42);
    assert_eq!(
        engine
            .claim_preview_character(
                acc1,
                42,
                dev_digest,
                "PreviewScout",
                "capital",
                op(25),
                9_005
            )
            .unwrap(),
        42
    );
    assert!(matches!(
        engine.claim_preview_character(acc2, 42, dev_digest, "Stolen", "capital", op(26), 9_010),
        Err(BackendError::Expired(_))
    ));
    assert!(matches!(
        engine.claim_preview_character(
            acc2,
            42,
            sha256_bytes(b"other-token"),
            "Stolen",
            "capital",
            op(27),
            9_015
        ),
        Err(BackendError::AlreadyExists(_))
    ));
    assert!(
        engine
            .admin_audit_logs()
            .iter()
            .any(|a| a.action == "claim_preview_character" && a.target_ref == "char:42")
    );

    engine.reconcile_economy().unwrap();
}
