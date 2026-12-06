//! ADR-0057 Lawless Frontier real PostgreSQL integration & integrity suite:
//! verifies risk-tiered PvP loot bags (Yellow/Red/Green, priority, third-party loot, expiry
//! policies, zero duplication, protected items), disputable world events (atomic single-claim,
//! finite vein stock, strict Tupi Coins budget caps, zero ledger divergence), mount caravans
//! & treasury-funded transport contracts, clans/alliances/parties/chat moderation, and hot SQL
//! `EXPLAIN ANALYZE` plans against a real isolated PostgreSQL instance.

use tbg_world_backend::{ids::Uuid128, pg_store::monetary};
use tbg_world_core::{RiskTier, content::Catalog};
use tbg_world_protocol::{
    CLAN_ROLE_OFFICER, CaravanAction, CaravanResult, ChatChannel, ClanAction, ClanResult,
    LootBagAction, LootBagResult, PartyAction, PartyResult, WorldEventKind, WorldEventResult,
};

use super::{
    Database, DatabaseConfig, DatabasePurpose,
    caravan::{self, CaravanRequest},
    clan::{self, ClanRequest},
    life::{
        self, Seizure,
        bags::{self, BagRequest},
    },
    social::{self, ChatModAction, ChatModRequest, PartyRequest},
    world_events::{self, ClaimRequest},
};

fn config(var: &str, role: DatabasePurpose) -> DatabaseConfig {
    let value = std::env::var(var).expect("start scripts/origins-db-fixture.sh");
    DatabaseConfig::parse_test(&value, role).expect("disposable test database required")
}

async fn seed_explorer(admin: &tokio_postgres::Client, name: &str, pid: &str) -> (i64, i64) {
    let acct: i64 = admin
        .query_one(
            "INSERT INTO tbg_origins.accounts (username, email, password_hash, status)
             VALUES ($1, $2, '$argon2id$test-placeholder', 'Active') RETURNING account_id",
            &[&pid, &format!("{pid}@example.invalid")],
        )
        .await
        .unwrap()
        .get(0);
    let cid: i64 = admin
        .query_one(
            "INSERT INTO tbg_origins.characters (world_id, mount_content_id)
             VALUES (1, 'starter-mount') RETURNING character_id",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    admin
        .execute(
            "INSERT INTO tbg_origins.account_characters (account_id, world_id, character_id, display_name)
             VALUES ($1, 1, $2, $3)",
            &[&acct, &cid, &name],
        )
        .await
        .unwrap();
    admin
        .execute(
            "INSERT INTO tbg_origins.player_identities (player_id, display_name, world_id, character_id)
             VALUES ($1, $2, 1, $3)",
            &[&pid, &name, &cid],
        )
        .await
        .unwrap();
    admin
        .execute(
            "INSERT INTO tbg_origins.character_locations (world_id, character_id, region_id, x_cm, z_cm, character_revision, experience)
             VALUES (1, $1, 1, 0, 0, 1, 0)",
            &[&cid],
        )
        .await
        .unwrap();
    admin
        .execute(
            "INSERT INTO tbg_origins.wallet_accounts (world_id, character_id, available, economy_revision)
             VALUES (1, $1, 0, 1) ON CONFLICT DO NOTHING",
            &[&cid],
        )
        .await
        .unwrap();
    let seed = [7u8; 32];
    let mount_id: i64 = admin
        .query_one(
            "INSERT INTO tbg_origins.mount_instances (
                 world_id, owner_character_id, mount_content_id, origin,
                 generation_version, vitality, strength, resistance, agility, seed
             )
             VALUES (1, $1, 'starter-mount', 'starter', 1, 50, 50, 50, 50, $2)
             RETURNING instance_id",
            &[&cid, &&seed[..]],
        )
        .await
        .unwrap()
        .get(0);
    (cid, mount_id)
}

async fn count_bag_item(db: &tokio_postgres::Client, cid: i64, item: &str) -> i64 {
    db.query_one(
        "SELECT COALESCE(sum(quantity), 0)::bigint FROM tbg_origins.inventory_slots
         WHERE world_id = 1 AND character_id = $1 AND item_id = $2",
        &[&cid, &item],
    )
    .await
    .unwrap()
    .get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn adr0057_lawless_frontier_end_to_end_pg_integrity() {
    let migrator = config("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime = config("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    let catalog = Catalog::shipped().unwrap();
    let lawless = catalog.lawless_or_default().clone();

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    Database::migrate(&migrator, &catalog).await.unwrap();
    Database::prepare_hunting(&migrator, &root).await.unwrap();
    let admin = migrator
        .connect(DatabasePurpose::Migrate, None)
        .await
        .unwrap();
    let mut rt = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();

    let (alice, alice_mount) = seed_explorer(&admin, "Alice", "alice-001").await;
    let (bob, _bob_mount) = seed_explorer(&admin, "Bob", "bob-002").await;
    let (carol, _carol_mount) = seed_explorer(&admin, "Carol", "carol-003").await;

    // Seed Alice with 100 wood, 1 non-bound explorer_tunic (Common Equipment),
    // and 1 BindOnEquip frontier_armor (MUST NEVER DROP).
    admin
        .execute(
            "INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity)
             VALUES (1, $1, 0, 'wood', 100)",
            &[&alice],
        )
        .await
        .unwrap();
    let tunic_uuid = Uuid128::random_v4().unwrap().to_hyphenated();
    let bound_uuid = Uuid128::random_v4().unwrap().to_hyphenated();
    let alice_bag = format!("bag:{alice}");
    admin
        .execute(
            "INSERT INTO tbg_origins.item_instances (
                 instance_id, world_id, item_id, owner_character_id,
                 location_kind, location_ref, durability, max_durability, upgrade_level
             )
             VALUES
               ($1::text::uuid, 1, 'explorer_tunic', $3, 'Inventory', $4, 100, 100, 0),
               ($2::text::uuid, 1, 'frontier_armor', $3, 'Inventory', $4, 100, 100, 0)",
            &[&tunic_uuid, &bound_uuid, &alice, &alice_bag],
        )
        .await
        .unwrap();
    admin
        .execute(
            "INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity, instance_id)
             VALUES
               (1, $1, 1, 'explorer_tunic', 1, $2::text::uuid),
               (1, $1, 2, 'frontier_armor', 1, $3::text::uuid)",
            &[&alice, &tunic_uuid, &bound_uuid],
        )
        .await
        .unwrap();

    // -------------------------------------------------------------------------
    // 1. CARAVANS: combat-tag block, mount capacity, load/unload conservation,
    //    and treasury-funded regional transport contract!
    // -------------------------------------------------------------------------
    // Combat-tag MUST block LoadCargo.
    let combat_load = caravan::perform(
        &mut rt,
        &lawless.caravans,
        CaravanRequest {
            epoch: 1,
            revision: 1,
            who: alice,
            region_id: 2,
            risk_label: "yellow".into(),
            mount_instance: Some(alice_mount as u64),
            mount_family: "starter-mount".into(),
            in_combat: true,
            near_service: None,
            action: CaravanAction::LoadCargo {
                item_id: "wood".into(),
                qty: 10,
            },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(combat_load.view.result, CaravanResult::InCombat);
    assert_eq!(count_bag_item(&rt, alice, "wood").await, 100);

    // Raptor capacity is 20 -> loading 25 must fail with OverCapacity.
    let over = caravan::perform(
        &mut rt,
        &lawless.caravans,
        CaravanRequest {
            epoch: 1,
            revision: 1,
            who: alice,
            region_id: 2,
            risk_label: "yellow".into(),
            mount_instance: Some(alice_mount as u64),
            mount_family: "starter-mount".into(),
            in_combat: false,
            near_service: None,
            action: CaravanAction::LoadCargo {
                item_id: "wood".into(),
                qty: 25,
            },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(over.view.result, CaravanResult::OverCapacity);

    // Load 15 wood onto mount -> 85 in bag + 15 on mount = 100 conserved, cargo_tier == 3 (75%).
    let loaded = caravan::perform(
        &mut rt,
        &lawless.caravans,
        CaravanRequest {
            epoch: 1,
            revision: 1,
            who: alice,
            region_id: 2,
            risk_label: "yellow".into(),
            mount_instance: Some(alice_mount as u64),
            mount_family: "starter-mount".into(),
            in_combat: false,
            near_service: None,
            action: CaravanAction::LoadCargo {
                item_id: "wood".into(),
                qty: 15,
            },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(loaded.view.result, CaravanResult::Applied);
    assert_eq!(loaded.cargo_tier, 3);
    assert_eq!(count_bag_item(&rt, alice, "wood").await, 85);

    // Unload 15 back -> 100 in bag, 0 on mount!
    let unloaded = caravan::perform(
        &mut rt,
        &lawless.caravans,
        CaravanRequest {
            epoch: 1,
            revision: 2,
            who: alice,
            region_id: 2,
            risk_label: "yellow".into(),
            mount_instance: Some(alice_mount as u64),
            mount_family: "starter-mount".into(),
            in_combat: false,
            near_service: None,
            action: CaravanAction::UnloadCargo {
                item_id: "wood".into(),
                qty: 15,
            },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(unloaded.view.result, CaravanResult::Applied);
    assert_eq!(unloaded.cargo_tier, 0);
    assert_eq!(count_bag_item(&rt, alice, "wood").await, 100);

    // Accept & deliver regional transport contract (forest_sawmill -> resource_market, 16 wood, 35 TC).
    let treasury_before: i64 = rt
        .query_one(
            "SELECT treasury FROM tbg_origins.merchants WHERE world_id = 1 AND merchant_id = 'resource_trader'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let accepted = caravan::perform(
        &mut rt,
        &lawless.caravans,
        CaravanRequest {
            epoch: 1,
            revision: 3,
            who: alice,
            region_id: 2,
            risk_label: "yellow".into(),
            mount_instance: Some(alice_mount as u64),
            mount_family: "starter-mount".into(),
            in_combat: false,
            near_service: Some("forest_sawmill".into()),
            action: CaravanAction::AcceptContract { offer_index: 0 },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(accepted.view.result, CaravanResult::Applied);
    let contract_id = accepted.view.active_contract.unwrap().contract_id;

    let delivered = caravan::perform(
        &mut rt,
        &lawless.caravans,
        CaravanRequest {
            epoch: 1,
            revision: 4,
            who: alice,
            region_id: 1,
            risk_label: "green".into(),
            mount_instance: Some(alice_mount as u64),
            mount_family: "starter-mount".into(),
            in_combat: false,
            near_service: Some("resource_market".into()),
            action: CaravanAction::DeliverContract { contract_id },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(delivered.view.result, CaravanResult::Applied);
    assert_eq!(delivered.new_wallet.unwrap().0, 35);
    let treasury_after: i64 = rt
        .query_one(
            "SELECT treasury FROM tbg_origins.merchants WHERE world_id = 1 AND merchant_id = 'resource_trader'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        treasury_before - treasury_after,
        35,
        "caravan reward MUST come strictly from merchant treasury, zero minting"
    );

    // -------------------------------------------------------------------------
    // 2. RISK-TIERED PVP LOOT & PHYSICAL LOOT BAGS (Green=0, Red=100% + 1 common gear)
    // -------------------------------------------------------------------------
    // Green Zone death drops ZERO.
    let green_drop = life::seize(
        &mut rt,
        Seizure {
            victim: alice,
            winner: Some(bob),
            life: 1,
            region: 1,
            pos_x_cm: 0,
            pos_z_cm: 0,
            risk: RiskTier::Green,
            mount_instance: Some(alice_mount),
            policy: lawless.policy_for(RiskTier::Green),
            pvp_loot_enabled: true,
            cargo_looting_enabled: true,
        },
    )
    .await
    .unwrap();
    assert!(green_drop.is_empty());

    // Load 10 wood onto mount and take a second contract to verify stolen-contract marking in Red!
    let _ = caravan::perform(
        &mut rt,
        &lawless.caravans,
        CaravanRequest {
            epoch: 1,
            revision: 5,
            who: alice,
            region_id: 2,
            risk_label: "yellow".into(),
            mount_instance: Some(alice_mount as u64),
            mount_family: "starter-mount".into(),
            in_combat: false,
            near_service: Some("forest_sawmill".into()),
            action: CaravanAction::AcceptContract { offer_index: 0 },
            enabled: true,
        },
    )
    .await
    .unwrap();

    // Red Zone death: seizes 100% wood (100 bag + 16 contract cargo = 116 wood) + explorer_tunic,
    // NEVER touches BindOnEquip frontier_armor or Alice's 35 Tupi Coins!
    let red_drop = life::seize(
        &mut rt,
        Seizure {
            victim: alice,
            winner: Some(bob),
            life: 2,
            region: 4,
            pos_x_cm: 1200,
            pos_z_cm: 1200,
            risk: RiskTier::Red,
            mount_instance: Some(alice_mount),
            policy: lawless.policy_for(RiskTier::Red),
            pvp_loot_enabled: true,
            cargo_looting_enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(red_drop.len(), 1);
    assert_eq!(red_drop[0].item_id, "wood");
    assert_eq!(red_drop[0].qty, 116);
    assert_eq!(count_bag_item(&rt, alice, "wood").await, 0);
    assert_eq!(count_bag_item(&rt, alice, "frontier_armor").await, 1);
    assert_eq!(count_bag_item(&rt, alice, "explorer_tunic").await, 0);

    // Contract MUST be marked failed_stolen!
    let stolen_count: i64 = rt
        .query_one(
            "SELECT count(*) FROM tbg_origins.transport_contracts
             WHERE world_id = 1 AND carrier_character_id = $1 AND state = 'failed_stolen'",
            &[&alice],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(stolen_count, 1);

    // Physical bag appears in region 4 list!
    let active_bags = bags::list_active(&mut rt).await.unwrap();
    let reg4_bags = active_bags.get(&4).expect("bag must appear in region 4");
    assert_eq!(reg4_bags.len(), 1);
    let loot_id = reg4_bags[0].loot_id;

    // Carol (third party) is blocked during Bob's winner priority window!
    let carol_blocked = bags::perform(
        &mut rt,
        BagRequest {
            epoch: 1,
            who: carol,
            region_id: 4,
            pos_x_cm: 1250,
            pos_z_cm: 1200,
            action: LootBagAction::TakeAll { loot_id },
        },
    )
    .await
    .unwrap();
    assert_eq!(
        carol_blocked.detail.result,
        LootBagResult::ProtectedPriority
    );

    // Expire winner priority -> Carol can now loot the bag cleanly!
    admin
        .execute(
            "UPDATE tbg_origins.death_loot SET winner_priority_until = clock_timestamp() - interval '1 second'
             WHERE loot_id = $1",
            &[&(loot_id as i64)],
        )
        .await
        .unwrap();
    let carol_takes = bags::perform(
        &mut rt,
        BagRequest {
            epoch: 1,
            who: carol,
            region_id: 4,
            pos_x_cm: 1250,
            pos_z_cm: 1200,
            action: LootBagAction::TakeAll { loot_id },
        },
    )
    .await
    .unwrap();
    assert_eq!(carol_takes.detail.result, LootBagResult::Taken);
    assert_eq!(count_bag_item(&rt, carol, "wood").await, 116);
    assert_eq!(count_bag_item(&rt, carol, "explorer_tunic").await, 1);

    // Second take attempt by Bob produces ZERO duplication!
    let bob_dup = bags::perform(
        &mut rt,
        BagRequest {
            epoch: 1,
            who: bob,
            region_id: 4,
            pos_x_cm: 1250,
            pos_z_cm: 1200,
            action: LootBagAction::TakeAll { loot_id },
        },
    )
    .await
    .unwrap();
    assert_eq!(bob_dup.detail.result, LootBagResult::Expired);
    assert_eq!(count_bag_item(&rt, bob, "wood").await, 0);

    // -------------------------------------------------------------------------
    // 3. DISPUTABLE WORLD EVENTS: spawn, single atomic claim, budget cap, vein depletion!
    // -------------------------------------------------------------------------
    let events = world_events::sync_and_schedule(&mut rt, &lawless.world_events, 4, true, true)
        .await
        .unwrap();
    assert!(!events.is_empty());
    // Spawn a second event so both AncestralTreasure and AncestralVein exist.
    let events = world_events::sync_and_schedule(&mut rt, &lawless.world_events, 4, true, true)
        .await
        .unwrap();
    let treasure = events
        .iter()
        .find(|e| e.kind == WorldEventKind::AncestralTreasure)
        .copied()
        .expect("treasure event must spawn");
    let vein = events
        .iter()
        .find(|e| e.kind == WorldEventKind::AncestralVein)
        .copied()
        .expect("vein event must spawn");

    let win = world_events::complete_interaction(
        &mut rt,
        &lawless.world_events,
        ClaimRequest {
            who: bob,
            occurrence_id: treasure.occurrence_id,
            region_id: i64::from(treasure.region_id),
            pos_x_cm: treasure.x_cm,
            pos_z_cm: treasure.z_cm,
            content_revision: i64::from(catalog.revision()),
        },
    )
    .await
    .unwrap();
    assert_eq!(win.result, WorldEventResult::Claimed);
    assert!(win.new_wallet.unwrap().0 > 0);

    // Second claimer MUST be rejected (single atomic claim, no duplicate payout)!
    let second = world_events::complete_interaction(
        &mut rt,
        &lawless.world_events,
        ClaimRequest {
            who: carol,
            occurrence_id: treasure.occurrence_id,
            region_id: i64::from(treasure.region_id),
            pos_x_cm: treasure.x_cm,
            pos_z_cm: treasure.z_cm,
            content_revision: i64::from(catalog.revision()),
        },
    )
    .await
    .unwrap();
    assert!(matches!(
        second.result,
        WorldEventResult::AlreadyClaimed | WorldEventResult::Expired
    ));

    // Vein finite stock collection!
    let pull = world_events::complete_interaction(
        &mut rt,
        &lawless.world_events,
        ClaimRequest {
            who: carol,
            occurrence_id: vein.occurrence_id,
            region_id: i64::from(vein.region_id),
            pos_x_cm: vein.x_cm,
            pos_z_cm: vein.z_cm,
            content_revision: i64::from(catalog.revision()),
        },
    )
    .await
    .unwrap();
    assert_eq!(pull.result, WorldEventResult::Collected);

    // Double-entry ledger reconciliation MUST report ZERO divergences!
    let report = monetary::reconcile(&admin, 1).await.unwrap();
    assert!(
        report.divergences.is_empty(),
        "monetary ledger must have ZERO divergences: {:?}",
        report.divergences
    );

    // -------------------------------------------------------------------------
    // 4. CLANS, BILATERAL ALLIANCES, PARTIES & CHAT MODERATION
    // -------------------------------------------------------------------------
    let c1 = clan::perform(
        &mut rt,
        ClanRequest {
            epoch: 1,
            revision: 1,
            who: alice,
            action: ClanAction::Create {
                name: "Fronteira Livre".into(),
                tag: "FRL".into(),
                emblem: 2,
                description: "Caravanas e eventos".into(),
            },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(c1.view.result, ClanResult::Applied);
    let g1_id = c1.guild_numeric_id.unwrap();

    // Invite Bob -> Bob accepts -> Alice promotes Bob to Officer -> Carol creates second clan -> bilateral alliance!
    let inv = clan::perform(
        &mut rt,
        ClanRequest {
            epoch: 1,
            revision: 2,
            who: alice,
            action: ClanAction::Invite {
                target_name: "Bob".into(),
            },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(inv.view.result, ClanResult::Applied);

    let bob_join = clan::perform(
        &mut rt,
        ClanRequest {
            epoch: 1,
            revision: 1,
            who: bob,
            action: ClanAction::RespondInvite {
                guild_id: g1_id,
                accept: true,
            },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(bob_join.view.result, ClanResult::Applied);

    // Bob (Recruit) trying to kick Alice (Leader) MUST be denied!
    let denied = clan::perform(
        &mut rt,
        ClanRequest {
            epoch: 1,
            revision: 2,
            who: bob,
            action: ClanAction::Kick {
                member_character_id: alice as u64,
            },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(denied.view.result, ClanResult::PermissionDenied);

    let promo = clan::perform(
        &mut rt,
        ClanRequest {
            epoch: 1,
            revision: 3,
            who: alice,
            action: ClanAction::SetRole {
                member_character_id: bob as u64,
                role: CLAN_ROLE_OFFICER,
            },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(promo.view.result, ClanResult::Applied);

    let c2 = clan::perform(
        &mut rt,
        ClanRequest {
            epoch: 1,
            revision: 1,
            who: carol,
            action: ClanAction::Create {
                name: "Sentinelas".into(),
                tag: "SNT".into(),
                emblem: 4,
                description: "Aliados".into(),
            },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(c2.view.result, ClanResult::Applied);

    let prop = clan::perform(
        &mut rt,
        ClanRequest {
            epoch: 1,
            revision: 4,
            who: alice,
            action: ClanAction::ProposeAlliance {
                target_tag: "SNT".into(),
            },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(prop.view.result, ClanResult::Applied);

    let acc = clan::perform(
        &mut rt,
        ClanRequest {
            epoch: 1,
            revision: 2,
            who: carol,
            action: ClanAction::RespondAlliance {
                other_guild_id: g1_id,
                accept: true,
            },
            enabled: true,
        },
    )
    .await
    .unwrap();
    assert_eq!(acc.view.result, ClanResult::Applied);
    assert_eq!(acc.view.clan.unwrap().alliances[0].status, 3);

    // Party flow + chat block/report.
    let p1 = social::perform_party(
        &mut rt,
        PartyRequest {
            epoch: 1,
            who: alice,
            action: PartyAction::Invite {
                target_name: "Bob".into(),
            },
        },
    )
    .await
    .unwrap();
    assert_eq!(p1.view.result, PartyResult::Applied);
    let pid = p1.party_numeric_id.unwrap();
    let p2 = social::perform_party(
        &mut rt,
        PartyRequest {
            epoch: 1,
            who: bob,
            action: PartyAction::RespondInvite {
                party_id: pid,
                accept: true,
            },
        },
    )
    .await
    .unwrap();
    assert_eq!(p2.view.result, PartyResult::Applied);
    assert_eq!(p2.view.members.len(), 2);

    let blk = social::perform_chat_moderation(
        &mut rt,
        ChatModRequest {
            epoch: 1,
            who: alice,
            action: ChatModAction::Block {
                target_character_id: carol,
            },
        },
    )
    .await
    .unwrap();
    assert_eq!(blk.blocked_updated, Some((carol, true)));
    let rep = social::perform_chat_moderation(
        &mut rt,
        ChatModRequest {
            epoch: 1,
            who: alice,
            action: ChatModAction::Report {
                target_character_id: carol,
                channel: ChatChannel::Local,
                excerpt: "spam test".into(),
                reason: "spam".into(),
            },
        },
    )
    .await
    .unwrap();
    assert_eq!(rep.status, tbg_world_protocol::ChatStatus::Reported);

    let meta = social::load_social_meta(&mut rt, alice, Some(alice_mount as u64), 40)
        .await
        .unwrap();
    assert_eq!(meta.guild_tag, "FRL");
    assert_eq!(meta.party_id, Some(pid));
    assert!(meta.blocked_characters.contains(&carol));
    assert_eq!(meta.muted_seconds_left, 0);

    // -------------------------------------------------------------------------
    // 5. EXPLAIN ANALYZE on Lawless Frontier hot queries (zero planning errors)
    // -------------------------------------------------------------------------
    for sql in [
        "EXPLAIN (ANALYZE, BUFFERS) SELECT loot_id, region_id FROM tbg_origins.death_loot WHERE world_id = 1 AND state = 'escrow' AND region_id = 4",
        "EXPLAIN (ANALYZE, BUFFERS) SELECT occurrence_id, state FROM tbg_origins.world_event_occurrences WHERE world_id = 1 AND state IN ('Scheduled', 'Active')",
        "EXPLAIN (ANALYZE, BUFFERS) SELECT item_id, quantity FROM tbg_origins.mount_cargo_items WHERE world_id = 1 AND owner_character_id = 1",
        "EXPLAIN (ANALYZE, BUFFERS) SELECT invite_id FROM tbg_origins.guild_invites WHERE world_id = 1 AND target_character_id = 1 AND status = 'pending'",
    ] {
        let plan: Vec<String> = rt
            .query(sql, &[])
            .await
            .unwrap()
            .into_iter()
            .map(|r| r.get(0))
            .collect();
        assert!(!plan.is_empty());
        println!("PLAN ({sql}):\n{}", plan.join("\n"));
    }
}
