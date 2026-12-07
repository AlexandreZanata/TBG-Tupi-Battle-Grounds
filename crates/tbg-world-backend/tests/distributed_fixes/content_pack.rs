//! ADR-0028 `besta_tupi` alignment and Carnotaurus/Ankylosaurus/Terror Bird/firearms content pack checks (`BE001`, `ADR-0028`).

use std::path::PathBuf;

use tbg_world_backend::ids::Uuid128;

use crate::support::load_catalog;

#[test]
fn catalog_includes_adr0028_besta_tupi_and_all_new_animals_mounts_and_weapons() {
    use tbg_world_backend::accounts::{AccountRole, AuthConfig};
    use tbg_world_backend::content::BindPolicy;
    use tbg_world_backend::engine::BackendEngine;
    use tbg_world_backend::loot::{KillPosition, KillRewardKey};

    let catalog = load_catalog();

    // 1. Cross-validate EVERY visual_asset_id against assets/registry.json (rev 172+).
    let registry_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/registry.json");
    let registry_json = std::fs::read_to_string(&registry_path).expect("read assets/registry.json");
    let checked = catalog
        .validate_against_asset_registry(&registry_json)
        .expect("all new animals, mounts, saddles, and weapons resolve in assets/registry.json");
    assert!(checked >= 35, "expected >= 35 visual refs, got {checked}");

    let world_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let summary = catalog
        .validate_against_world_and_assets(&world_dir, Some(&registry_json))
        .unwrap();
    // ADR-0035 adds the Explorer's Bow as the seventh world weapon; ADR-0049 the two
    // apprentice weapons.
    assert_eq!(summary.world_weapons_verified, 9);

    // 2. Besta Tupi is aligned to ADR-0028.
    let besta = catalog.items.get("besta_tupi").expect("besta_tupi");
    assert_eq!(besta.attack_bonus, 8);
    assert_eq!(besta.range_cm, 1_200);
    assert_eq!(besta.cooldown_ticks, 28);
    assert_eq!(besta.reload_ticks, 18);
    assert_eq!(besta.max_durability, 1_200);
    assert_eq!(besta.visual_asset_id, "besta_tupi");
    assert!(!besta.placeholder_visual);

    // 3. Primitive frontier firearms & fitted saddles are real non-placeholder assets.
    for (id, expected_range, expected_bind) in [
        ("pistola_silex_dupla", 1_050, BindPolicy::BindOnEquip),
        ("arco_longo_ipe", 1_400, BindPolicy::BindOnEquip),
        ("mosquete_cacador_alfa", 1_950, BindPolicy::BindOnEquip),
        ("bacamarte_silex", 780, BindPolicy::BindOnEquip),
        ("carabina_explorador", 1_650, BindPolicy::BindOnEquip),
        ("carnotaurus_saddle", 0, BindPolicy::BindOnEquip),
        ("ankylosaurus_saddle", 0, BindPolicy::BindOnEquip),
        ("tyrannosaurus_saddle", 0, BindPolicy::BindOnEquip),
        ("brontosaurus_saddle", 0, BindPolicy::BindOnEquip),
    ] {
        let def = catalog.items.get(id).expect(id);
        assert_eq!(def.visual_asset_id, id);
        assert!(!def.placeholder_visual);
        assert_eq!(def.range_cm, expected_range);
        assert_eq!(def.bind_policy, expected_bind);
    }

    // 4. Terror Bird & Alpha Terror Bird creatures + all 6 Carnotaurus/Ankylosaurus mount palettes exist.
    assert!(catalog.creatures.contains_key("terror_bird"));
    assert!(
        catalog
            .creatures
            .get("terror_bird_alpha")
            .unwrap()
            .is_mini_boss
    );
    for mount_id in [
        "raptor_forest",
        "carnotaurus_forest",
        "carnotaurus_crimson",
        "carnotaurus_obsidian",
        "ankylosaurus_moss",
        "ankylosaurus_iron",
        "ankylosaurus_ember",
        "tyrannosaurus_mount",
        "brontosaurus_mount",
    ] {
        assert!(
            catalog
                .progression
                .mounts
                .iter()
                .any(|m| m.species_id == mount_id && m.visual_asset_id == mount_id),
            "missing mount species {mount_id}"
        );
    }

    // 5. End-to-end smoke: kill Terror Bird Alpha for loot and craft Bacamarte de Silex at capital_workbench.
    let mut engine = BackendEngine::new(1, catalog, AuthConfig::fast_test(), 1_000);
    let acc = engine
        .accounts
        .register(
            "pack_hunter",
            None,
            "StrongPass!2026",
            AccountRole::Player,
            "ip1",
            1_000,
        )
        .unwrap();
    let ch = engine
        .create_character(acc, "HunterPack", "outer-forest")
        .unwrap();
    {
        let cat = engine.catalog().clone();
        let profile = engine.characters.get_mut(&ch).unwrap();
        profile.grant_xp(800, &cat);
        assert!(profile.level >= 5);
        profile.unlock_mount("carnotaurus_forest", &cat).unwrap();
        profile.unlock_mount("ankylosaurus_moss", &cat).unwrap();
        profile.switch_mount("carnotaurus_forest").unwrap();
        profile.x_cm = 400;
        profile.z_cm = 400;
    }

    let kill_pos = KillPosition {
        region_id: "outer-forest".into(),
        x_cm: 600,
        z_cm: 400,
    };
    let mut rng = tbg_world_backend::ids::SeededRng::new(77);
    let kill = engine
        .settle_creature_kill_reward(
            ch,
            "terror_bird_alpha",
            &kill_pos,
            KillRewardKey {
                world_id: 1,
                region_run_id: Uuid128::from_u128(1),
                spawn_ordinal: 1,
            },
            &mut rng,
            Uuid128::from_u128(901),
            1_010,
        )
        .unwrap();
    assert_eq!(kill.tokens_granted, 38);
    assert!(
        kill.dropped_items
            .iter()
            .any(|item| item.item_id == "terror_bird_talon" && item.qty >= 1)
    );

    // Move to capital_workbench and craft bacamarte_silex.
    {
        let p = engine.characters.get_mut(&ch).unwrap();
        p.region_id = "capital".into();
        p.x_cm = 1_200;
        p.z_cm = 800;
    }
    engine
        .ledger
        .credit_from_mint(ch, 200, Uuid128::from_u128(902), "seed", 1_015)
        .unwrap();
    let cat = engine.catalog().clone();
    for (item_id, qty, seed) in [
        ("wood", 5u32, 903u128),
        ("animal_bone", 4, 904),
        ("toxodon_hide", 2, 905),
        ("capybara_pelt", 2, 906),
    ] {
        engine
            .inventories
            .get_mut(&ch)
            .unwrap()
            .add_stack(&cat, item_id, qty)
            .unwrap();
        engine.items.record_tx(
            Uuid128::from_u128(seed),
            Some(ch),
            item_id,
            None,
            qty as i32,
            "seed",
            1_016,
        );
    }
    let receipt = engine
        .craft_recipe(
            ch,
            "bacamarte_silex_recipe",
            None,
            Uuid128::from_u128(907),
            1_020,
        )
        .unwrap();
    assert_eq!(receipt.output_item_id, "bacamarte_silex");
    assert!(receipt.output_instance_id.is_some());
    engine.reconcile_economy().unwrap();
}

#[test]
fn frontier_species_settle_unique_lifetimes_and_deliver_alpha_trophies_once() {
    use tbg_world_backend::accounts::{AccountRole, AuthConfig};
    use tbg_world_backend::engine::BackendEngine;
    use tbg_world_backend::ids::SeededRng;
    use tbg_world_backend::loot::{KillPosition, KillRewardKey};

    let mut engine = BackendEngine::new(1, load_catalog(), AuthConfig::fast_test(), 1_000);
    let account = engine
        .accounts
        .register(
            "oxbow_ranger",
            None,
            "RangerFixture2026!",
            AccountRole::Player,
            "local",
            1_000,
        )
        .unwrap();
    let hunter = engine
        .create_character(account, "Oxbow Ranger", "river-basin")
        .unwrap();
    let cases = [
        ("irritator", "river-basin", 80, 14, None),
        (
            "irritator_alpha",
            "river-basin",
            218,
            44,
            Some("oxbow_alpha_tooth"),
        ),
        ("megatherium", "ancient-highlands", 110, 21, None),
        (
            "megatherium_alpha",
            "ancient-highlands",
            306,
            59,
            Some("highland_alpha_claw"),
        ),
    ];
    for (index, (species, region, xp, tokens, trophy)) in cases.into_iter().enumerate() {
        let profile = engine.characters.get_mut(&hunter).unwrap();
        profile.region_id = region.to_owned();
        let xp_before = profile.xp;
        let location = KillPosition::new(region, profile.x_cm, profile.z_cm);
        let lifetime = KillRewardKey {
            world_id: 1,
            region_run_id: Uuid128::from_u128(1),
            spawn_ordinal: index as u64 + 1,
        };
        let mut rng = SeededRng::new(42);
        let wallet_before = engine.ledger.balance(hunter).available;
        let mut settle = |op| {
            engine
                .settle_creature_kill_reward(
                    hunter,
                    species,
                    &location,
                    lifetime,
                    &mut rng,
                    Uuid128::from_u128(op),
                    2000,
                )
                .unwrap()
        };
        let outcome = settle(100 + index as u128);
        // C016/BE009: retrying a server-observed death under a second
        // operation ID must return its original drops without minting again.
        assert_eq!(outcome, settle(300 + index as u128));
        assert_eq!((outcome.xp_granted, outcome.tokens_granted), (xp, tokens));
        assert_eq!(engine.characters[&hunter].xp, xp_before + xp);
        assert_eq!(
            engine.ledger.balance(hunter).available,
            wallet_before + tokens
        );
        assert!(!outcome.dropped_items.is_empty());
        if let Some(item) = trophy {
            assert!(
                outcome
                    .dropped_items
                    .iter()
                    .any(|drop| drop.item_id == item && drop.qty == 1)
            );
            assert_eq!(engine.inventories[&hunter].count_available(item), 1);
        }
    }
    engine.reconcile_economy().expect("frontier hunts balance");
}
