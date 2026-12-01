//! Combat consumables, quests, world events, social, mail, territories, storage, and wire bounds (`BE013`, `BE016`, `C007`, `C019`-`C021`).

use tbg_world_backend::accounts::AccountRole;
use tbg_world_backend::error::BackendError;
use tbg_world_backend::gateway::{decode_uds_frame, encode_uds_frame};
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::protocol::{
    DOMAIN_PROTOCOL_VERSION, DomainCommand, DomainEnvelope, decode_envelope, encode_envelope,
};
use tbg_world_backend::quests::QuestStatus;
use tbg_world_backend::social::{ChatChannel, GuildRole};
use tbg_world_backend::transactions::DomainEvent;

use crate::support::{new_test_engine, setup_player};

#[test]
fn scenario_14_combat_consumable_boundary_quests_events_social_mail_and_territories() {
    let mut engine = new_test_engine();
    let (acc_a, char_a) = setup_player(&mut engine, "hero_a", "HeroAlpha", 200, 1);
    let (acc_b, char_b) = setup_player(&mut engine, "hero_b", "HeroBeta", 50, 2);
    let cat = engine.catalog().clone();

    // 1. Two-phase consumable boundary: without healing_herb, ability fails & cooldown does NOT start!
    engine.characters.get_mut(&char_a).unwrap().current_hp = 60;
    assert!(
        engine
            .activate_ability(
                char_a,
                "field_herb_mend",
                None,
                Uuid128::from_u128(901),
                2_000
            )
            .is_err()
    );
    assert_eq!(engine.characters[&char_a].current_hp, 60);
    // Grant herb -> ability consumes 1 herb, heals +45 HP, and triggers cooldown.
    engine
        .inventories
        .get_mut(&char_a)
        .unwrap()
        .deliver_reward_item(
            &cat,
            &mut engine.items,
            "healing_herb",
            1,
            Uuid128::from_u128(901_5),
            "test_seed",
            2_000,
        )
        .unwrap();
    let act = engine
        .activate_ability(
            char_a,
            "field_herb_mend",
            None,
            Uuid128::from_u128(902),
            2_001,
        )
        .unwrap();
    assert_eq!(act.healed_hp, 45);
    assert_eq!(
        engine.inventories[&char_a].count_available("healing_herb"),
        0
    );

    // 2. Quest engine across events + idempotent reward claim.
    engine
        .quests
        .accept(&cat, char_a, 1, "quest_frontier_scout", 2_100)
        .unwrap();
    engine.emit_domain_event(
        Uuid128::from_u128(903),
        "world",
        DomainEvent::RegionVisited {
            character_id: char_a,
            region_id: "outer_forest".into(),
        },
        2_101,
    );
    engine.emit_domain_event(
        Uuid128::from_u128(904),
        "world",
        DomainEvent::NpcInteracted {
            character_id: char_a,
            npc_id: "frontier_trader".into(),
        },
        2_102,
    );
    engine.emit_domain_event(
        Uuid128::from_u128(905),
        "world",
        DomainEvent::ItemDelivered {
            character_id: char_a,
            item_id: "wood".into(),
            qty: 2,
        },
        2_103,
    );
    assert_eq!(
        engine
            .quests
            .get(char_a, "quest_frontier_scout")
            .unwrap()
            .status,
        QuestStatus::Completed
    );
    engine
        .claim_quest_reward(
            char_a,
            "quest_frontier_scout",
            Uuid128::from_u128(906),
            2_104,
        )
        .unwrap();
    assert!(
        engine
            .claim_quest_reward(
                char_a,
                "quest_frontier_scout",
                Uuid128::from_u128(907),
                2_105
            )
            .is_err()
    );

    // 3. Scheduled world event occurrence + one-time claim.
    engine
        .world_events
        .schedule_or_start(&cat, "ancestral_hunt", 1, 2_000, 2_200)
        .unwrap();
    engine
        .world_events
        .record_participation("ancestral_hunt", 1, char_a, 5, 2_210)
        .unwrap();
    engine
        .claim_world_event_reward(char_a, "ancestral_hunt", 1, Uuid128::from_u128(908), 2_220)
        .unwrap();
    assert!(
        engine
            .claim_world_event_reward(char_a, "ancestral_hunt", 1, Uuid128::from_u128(909), 2_221)
            .is_err()
    );

    // 4. Social: chat rate limit & mute, guild + experimental territory capture, escrow mail!
    engine
        .social
        .send_chat(acc_a, char_a, ChatChannel::Global, "Hello frontier!", 3_000)
        .unwrap();
    engine
        .admin_mute_account(
            "mod-1",
            AccountRole::Moderator,
            acc_b,
            9_000,
            "spam in global",
            Uuid128::from_u128(4_242),
            3_050,
        )
        .unwrap();
    assert!(
        engine
            .social
            .send_chat(acc_b, char_b, ChatChannel::Global, "Muted", 3_100)
            .is_err()
    );

    let guild_id = engine
        .social
        .create_guild(char_a, "Tupi Guardians", 3_200)
        .unwrap();
    engine
        .social
        .add_guild_member(guild_id, char_a, char_b)
        .unwrap();
    engine
        .social
        .set_guild_role(guild_id, char_a, char_b, GuildRole::Officer)
        .unwrap();
    engine
        .territories
        .open_contest_window("outer_forest_outpost", true, 10_000)
        .unwrap();
    let captured = engine
        .territories
        .contribute_capture(
            &cat,
            &engine.social,
            "outer_forest_outpost",
            guild_id,
            100,
            3_300,
        )
        .unwrap();
    assert!(captured);
    assert_eq!(
        engine.territories.territories["outer_forest_outpost"].owner_guild_id,
        Some(guild_id)
    );

    // Escrow mail with tokens + unique Besta Tupi obtained from quest!
    let quest_weapon = engine.inventories[&char_a]
        .slots
        .values()
        .find_map(|s| s.instance_id)
        .expect("quest rewarded besta_tupi");
    let mail_id = engine
        .send_mail(
            char_a,
            char_b,
            "Supply Drop",
            "Take this crossbow and coins.",
            40,
            Some(quest_weapon),
            86_400_000,
            Uuid128::from_u128(910),
            3_400,
        )
        .unwrap();
    // Reconcile while mail is in escrow!
    engine
        .reconcile_economy()
        .expect("reconciled while mail in escrow");
    engine
        .claim_mail_attachments(char_b, mail_id, Uuid128::from_u128(911), 3_500)
        .unwrap();
    assert_eq!(engine.ledger.balance(char_b).available, 90);
    assert_eq!(
        engine.items.get(quest_weapon).unwrap().owner_character_id,
        Some(char_b)
    );

    // 5. Personal storage round-trip + admin suspension & grant + Postcard & UDS wire framing!
    engine
        .inventories
        .get_mut(&char_b)
        .unwrap()
        .deliver_reward_item(
            &cat,
            &mut engine.items,
            "wood",
            12,
            Uuid128::from_u128(911_5),
            "test_seed",
            3_550,
        )
        .unwrap();
    engine
        .storages
        .get_mut(&char_b)
        .unwrap()
        .deposit_stack(
            &cat,
            engine.inventories.get_mut(&char_b).unwrap(),
            "wood",
            12,
        )
        .unwrap();
    engine
        .storages
        .get_mut(&char_b)
        .unwrap()
        .withdraw_stack(
            &cat,
            engine.inventories.get_mut(&char_b).unwrap(),
            "wood",
            12,
        )
        .unwrap();
    assert_eq!(engine.inventories[&char_b].count_available("wood"), 12);

    engine
        .admin_grant_tokens(
            "admin_alex",
            AccountRole::Admin,
            char_b,
            25,
            "compensation ticket #42",
            Uuid128::from_u128(912),
            3_600,
        )
        .unwrap();
    engine
        .admin_set_account_suspension(
            "mod_ana",
            AccountRole::Moderator,
            acc_b,
            true,
            "spam violation",
            Uuid128::from_u128(913),
            3_700,
        )
        .unwrap();
    assert!(matches!(
        engine.login("hero_b", "StrongPass!2026", "ip_b", 3_800),
        Err(BackendError::AccountSuspended(_))
    ));

    // Postcard domain envelope + UDS frame round-trip and trailing-byte rejection.
    let env = DomainEnvelope {
        protocol_version: DOMAIN_PROTOCOL_VERSION,
        session_generation: 2,
        operation_id: Uuid128::from_u128(999),
        command: DomainCommand::NpcShopBuy {
            shop_id: "frontier_trader".into(),
            item_id: "healing_herb".into(),
            qty: 2,
            price_revision: 1,
        },
    };
    let mut encoded = encode_envelope(&env).unwrap();
    assert_eq!(decode_envelope(&encoded).unwrap(), env);
    encoded.push(0xAA);
    assert!(decode_envelope(&encoded).is_err());

    let uds = tbg_world_backend::gateway::UdsWorkerFrame {
        region_id: "capital".into(),
        owner_generation: 1,
        account_id: acc_a,
        session_generation: 2,
        payload: encode_envelope(&env).unwrap(),
    };
    assert_eq!(
        decode_uds_frame(&encode_uds_frame(&uds).unwrap()).unwrap(),
        uds
    );

    // Metrics exposition renders cleanly.
    let prom = engine.metrics_snapshot().render_prometheus();
    assert!(prom.contains("tbg_backend_economic_tx_total"));
    engine
        .reconcile_economy()
        .expect("final economy reconciliation");
}
