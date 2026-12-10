//! P06 fixtures for content identity, integrity and world geometry.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tbg_world_core::Position;
use tbg_world_core::climate::LunarTuning;
use tbg_world_core::content::{
    CLIMATE_REVISION, Catalog, CatalogError, CatalogErrorClass, ContentFile, ContentId,
    DefinitionKind, LUNAR_REVISION, MAX_DEFINITION_BYTES, MAX_MANIFEST_BYTES,
};

use tbg_world_core::content::{SHIPPED_DEFINITIONS, SHIPPED_MANIFEST as MANIFEST};

fn manifest() -> Value {
    serde_json::from_slice(MANIFEST).unwrap()
}

fn files<'a>() -> Vec<ContentFile<'a>> {
    SHIPPED_DEFINITIONS.to_vec()
}

fn load_changed(path: &str, edit: impl FnOnce(&mut Value)) -> Result<Catalog, CatalogError> {
    load_with_manifest(manifest(), path, edit)
}

fn load_with_manifest(
    mut catalog: Value,
    path: &str,
    edit: impl FnOnce(&mut Value),
) -> Result<Catalog, CatalogError> {
    let original = SHIPPED_DEFINITIONS
        .iter()
        .find(|file| file.path == path)
        .unwrap()
        .bytes;
    let mut definition: Value = serde_json::from_slice(original).unwrap();
    edit(&mut definition);
    let bytes = serde_json::to_vec(&definition).unwrap();
    let mut files = files();
    files
        .iter_mut()
        .find(|file| file.path == path)
        .unwrap()
        .bytes = &bytes;

    let entry = catalog["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["path"] == path)
        .unwrap();
    entry["sha256"] = json!(format!("{:x}", Sha256::digest(&bytes)));
    let manifest = serde_json::to_vec(&catalog).unwrap();
    Catalog::load(&manifest, &files)
}

#[test]
fn c007_c014_catalog_loads_with_exact_digest_and_public_ordinals() {
    let mut files = files();
    // The caller's file ordering is irrelevant to the manifest's ordering.
    files.reverse();
    let catalog = Catalog::load(MANIFEST, &files).unwrap();
    let expected_digest: [u8; 32] = Sha256::digest(MANIFEST).into();
    assert_eq!(catalog.digest(), expected_digest);
    // ADR-0024 adds Evolution forms and the capybara herd; ADR-0025
    // (revision 3) adds the toxodon and both species' elite forms; ADR-0027
    // (revision 4) adds the rider on foot; ADR-0028 (revision 5) adds the
    // Besta Tupi starter ranged weapon; ADR-0029 (revision 6) builds the
    // Explorer Outpost lobby and adds the juvenile capybara starter farm;
    // ADR-0030 (revision 7) adds the Hunter's Bag arsenal and Casa da Montaria
    // stable mounts (appended after ordinal 10 so earlier ordinals never move).
    // Revision 12 adds wildlife response profiles and the open, multi-lane Forest Gate.
    // Revision 13 appends the two colossal region residents at 26 and 27.
    // Revision 14 adds static city counters without changing public actor ordinals.
    // Revision 15 adds the genetics and onboarding catalogs and the starter bow (ADR-0035).
    // Revision 16 appends the ten Prehistoric Wildlife species and the Alpha Aucasaurus at
    // 28..=38 (ADR-0042).
    // Revision 17 adds the character creator's appearance catalog, never public (ADR-0047).
    // Revision 18 appends the Parasaurolophus and Triceratops starter lines and their forms
    // at 39..=44 and two apprentice weapons (ADR-0049).
    // Revision 19 adds the productive establishments and their counters (ADR-0050).
    // Revision 20 extends Explorer City with the Grand Frontier Ranch district (ADR-0051).
    // Revision 21 is the consolidation of the starter-line and Living Economy stacks.
    // Revision 22 adds the Living Skies climate definition with its authored Lunar Frontier
    // tuning, without changing any public ordinals (ADR-0053).
    // Revision 23 adds per-individual cosmetic mount customization families and skins (ADR-0055).
    // Revision 24 adds human equipment dyes and the Explorer's Outfitter & Ancestral Armoury
    // counters in Explorer City (ADR-0056).
    // Revision 25 adds Lawless Frontier universal risk zones, portal arrival sanctuaries,
    // dynamic feature flags, and activates the Clan Hall and World Event Center (ADR-0057).
    // Revision 26 adds running and stamina tuning without changing any public ordinal
    // (ADR-0062).
    // Revision 27 activates the Explorer Lodge survey charts capability without changing any
    // public ordinal (ADR-0064).
    // Revision 28 expands the world to 13 regions without shifting any public ordinal (ADR-0065).
    // Revision 29 adds Bandit City and mounted Bandit NPC packs at ordinals 45..=50 (ADR-0066).
    // Revision 30 adds Aruan's Apprentice Lodge in Beginners' City and the `quests` capability
    // on the quest-hosting residents, without changing any public ordinal (ADR-0067).
    // Revision 31 adds the Ancestral Arena region and its road, without changing any public
    // ordinal (ADR-0070).
    // Revision 32 adds the thirty Creature Lab expansion species at ordinals 53..=82 (ADR-0071).
    // Revision 33 appends six titan coats at ordinals 83..=88 (ADR-0073).
    // Revision 34 adds voice casting metadata without changing existing ordinals (ADR-0074).
    assert_eq!(
        catalog.revision(),
        tbg_world_core::content::NPC_VOICE_REVISION
    );
    assert!(
        catalog
            .region("capital")
            .unwrap()
            .settlement_services()
            .iter()
            .any(|s| s.id == "explorer_lodge" && s.offers("charts")),
        "ADR-0064: Explorer Lodge offers survey charts"
    );
    let running = catalog
        .mount()
        .running()
        .expect("C011-I09: running tuning ships");
    assert!(running.is_valid());
    assert_eq!(
        catalog
            .regions()
            .iter()
            .map(|region| region.key())
            .collect::<Vec<_>>(),
        [
            "capital",
            "outer-forest",
            "river-basin",
            "ancient-highlands",
            "beginners-city",
            "trail-forest-1",
            "trail-forest-2",
            "trail-forest-3",
            "trail-forest-4",
            "trail-forest-5",
            "scorched-lands",
            "sand-desert",
            "frozen-desert",
            "bandit-city",
            "ancestral-arena"
        ]
    );

    // C007 public rows reference the creature and the mount first, then
    // (ADR-0024/0025) Evolution forms and Outer Forest species, then
    // (ADR-0027) the rider on foot, then (ADR-0029) Explorer Outpost species,
    // then (ADR-0030) Casa da Montaria stable mounts so earlier ordinals never move;
    // ADR-0071 Creature Lab expansion forms append after the bandits at 53..=82
    // (adr0071_creature_expansion_contract pins their ordinals and the hold), then
    // ADR-0069 Frontier Fauna Library forms once their models are published
    // (adr0069_frontier_fauna_contract pins their ordinals and the hold).
    let expansion = tbg_world_core::content::CREATURE_EXPANSION_ORDER
        .into_iter()
        .filter(|key| {
            catalog
                .content_ref(ContentId {
                    kind: DefinitionKind::Creature,
                    key,
                })
                .is_some()
        })
        .count();
    let frontier = [
        "protoceratops",
        "oviraptor",
        "woolly-mammoth",
        "woolly-mammoth-alpha",
        "woolly-rhino",
        "dire-wolf",
        "megalania",
    ]
    .into_iter()
    .filter(|key| {
        catalog
            .content_ref(ContentId {
                kind: DefinitionKind::Creature,
                key,
            })
            .is_some()
    })
    .count();
    let public = 58 + u16::try_from(expansion + frontier).unwrap();
    assert_eq!(catalog.public_definition_count(), public);
    for (kind, key, ordinal) in [
        (DefinitionKind::Creature, "forest-creature", 1),
        (DefinitionKind::Mount, "starter-mount", 2),
        (DefinitionKind::Mount, "starter-mount-adult", 3),
        (DefinitionKind::Mount, "starter-mount-alpha", 4),
        (DefinitionKind::Creature, "capybara", 5),
        (DefinitionKind::Creature, "capybara-elder", 6),
        (DefinitionKind::Creature, "toxodon", 7),
        (DefinitionKind::Creature, "toxodon-ancestral", 8),
        (DefinitionKind::Rider, "rider", 9),
        (DefinitionKind::Creature, "capybara-juvenile", 10),
        (DefinitionKind::Mount, "carnotaurus-forest", 11),
        (DefinitionKind::Mount, "carnotaurus-crimson", 12),
        (DefinitionKind::Mount, "carnotaurus-obsidian", 13),
        (DefinitionKind::Mount, "ankylosaurus-moss", 14),
        (DefinitionKind::Mount, "ankylosaurus-iron", 15),
        (DefinitionKind::Mount, "ankylosaurus-ember", 16),
        (DefinitionKind::Creature, "terror-bird", 17),
        (DefinitionKind::Creature, "terror-bird-alpha", 18),
        (DefinitionKind::Farmer, "farmer-grower", 19),
        (DefinitionKind::Farmer, "farmer-storekeeper", 20),
        (DefinitionKind::Farmer, "farmer-carter", 21),
        (DefinitionKind::Creature, "irritator", 22),
        (DefinitionKind::Creature, "irritator-alpha", 23),
        (DefinitionKind::Creature, "megatherium", 24),
        (DefinitionKind::Creature, "megatherium-alpha", 25),
        (DefinitionKind::Creature, "ancestral-brontosaurus", 26),
        (DefinitionKind::Creature, "tyrannosaurus-rex", 27),
        (DefinitionKind::Creature, "gasparinisaura", 28),
        (DefinitionKind::Creature, "jakapil", 29),
        (DefinitionKind::Creature, "buitreraptor", 30),
        (DefinitionKind::Creature, "mussaurus", 31),
        (DefinitionKind::Creature, "bauruemys", 32),
        (DefinitionKind::Creature, "campinasuchus", 33),
        (DefinitionKind::Creature, "austroraptor", 34),
        (DefinitionKind::Creature, "stegouros", 35),
        (DefinitionKind::Creature, "secernosaurus", 36),
        (DefinitionKind::Creature, "aucasaurus", 37),
        (DefinitionKind::Creature, "aucasaurus-alpha", 38),
        (DefinitionKind::Mount, "parasaurolophus", 39),
        (DefinitionKind::Mount, "parasaurolophus-adult", 40),
        (DefinitionKind::Mount, "parasaurolophus-alpha", 41),
        (DefinitionKind::Mount, "triceratops", 42),
        (DefinitionKind::Mount, "triceratops-adult", 43),
        (DefinitionKind::Mount, "triceratops-alpha", 44),
        (DefinitionKind::Mount, "tyrannosaurus-mount", 45),
        (DefinitionKind::Mount, "brontosaurus-mount", 46),
        (DefinitionKind::Creature, "bandit-raider", 47),
        (DefinitionKind::Creature, "bandit-raider-alpha", 48),
        (DefinitionKind::Creature, "bandit-pillager", 49),
        (DefinitionKind::Creature, "bandit-pillager-alpha", 50),
        (DefinitionKind::Creature, "bandit-marauder", 51),
        (DefinitionKind::Creature, "bandit-marauder-alpha", 52),
        (DefinitionKind::Mount, "tyrannosaurus-forest", 83),
        (DefinitionKind::Mount, "tyrannosaurus-russet", 84),
        (DefinitionKind::Mount, "tyrannosaurus-obsidian", 85),
        (DefinitionKind::Mount, "brontosaurus-fern", 86),
        (DefinitionKind::Mount, "brontosaurus-clay", 87),
        (DefinitionKind::Mount, "brontosaurus-stoneback", 88),
    ] {
        let id = ContentId { kind, key };
        assert_eq!(catalog.content_ref(id), Some(ordinal));
        assert_eq!(catalog.definition_id(ordinal), Some(id));
    }
    for (kind, key) in [
        (DefinitionKind::Attack, "contact-strike"),
        (DefinitionKind::Climate, "world-climate"),
        (DefinitionKind::Region, "capital"),
        (DefinitionKind::Region, "outer-forest"),
        (DefinitionKind::Reward, "forest-encounter-reward"),
        (DefinitionKind::Mount, "forest-creature"),
    ] {
        assert_eq!(catalog.content_ref(ContentId { kind, key }), None);
    }
    assert_eq!(catalog.definition_id(0), None);
    assert_eq!(catalog.definition_id(public + 1), None);
    assert_eq!(catalog.definition_id(u16::MAX), None);
    assert_eq!(catalog.mount().step_cm(), 15);
    assert_eq!(catalog.attack().tuning().cooldown_ticks, 20);
    assert_eq!(catalog.creature().reward_key(), catalog.reward().key());
    assert_eq!(catalog.reward().delta(), 1);
}

#[test]
fn c014_climate_bundle_matches_region_keys_and_historical_catalogs_remain_readable() {
    let catalog = Catalog::shipped().unwrap();
    let climate = catalog.climate().unwrap();
    assert_eq!(climate.day_duration_ms(), 5_400_000);
    for region in catalog.regions() {
        assert!(climate.sample(3, region.key(), 0, 0).is_some());
    }

    let error = load_changed("climate/world.json", |world| {
        world["regions"][0]["region"] = json!("nonexistent");
    })
    .unwrap_err();
    assert_eq!(error.field, "climate.regions");

    let mut predecessor = manifest();
    predecessor["revision"] = json!(CLIMATE_REVISION - 1);
    predecessor["entries"]
        .as_array_mut()
        .unwrap()
        .retain(|entry| entry["kind"] != "climate");
    let bytes = serde_json::to_vec(&predecessor).unwrap();
    let definitions: Vec<_> = files()
        .into_iter()
        .filter(|file| file.path != "climate/world.json")
        .collect();
    assert!(
        Catalog::load_for_migration(&bytes, &definitions)
            .unwrap()
            .climate()
            .is_none()
    );
}

#[test]
fn c014_lunar_tuning_is_authored_and_bounded() {
    let climate = Catalog::shipped().unwrap();
    let climate = climate.climate().unwrap();
    assert_eq!(climate.lunar_cycle_days(), 8);
    assert_eq!(climate.lunar(), LunarTuning::default());

    let missing_lunar = |world: &mut Value| {
        world.as_object_mut().unwrap().remove("lunar");
    };
    let error = load_changed("climate/world.json", missing_lunar).unwrap_err();
    assert_eq!(error.field, "climate.lunar");

    for (key, value) in [
        ("orbit_inclination_millidegrees", 31_000),
        ("max_illuminance_lux", 3_001),
        ("shadow_min_illuminance_lux", 781),
    ] {
        let invalid = load_changed("climate/world.json", |world| {
            world["lunar"][key] = json!(value);
        })
        .unwrap_err();
        assert_eq!(invalid.field, "climate.lunar");
    }

    // Climate and lunar tuning share revision 22 on this base, so no earlier climate bundle
    // without the lunar block exists to stay readable.
    assert_eq!(CLIMATE_REVISION, LUNAR_REVISION);
}

#[test]
fn c005_i01_i02_i06_static_geometry_and_the_return_route_are_walkable() {
    let catalog = Catalog::load(MANIFEST, &files()).unwrap();
    let extent = catalog.mount().footprint_half_extent_cm();
    for region in catalog.regions() {
        let passage = &region.passages()[0];
        let trigger = passage.trigger();
        let a = trigger.min();
        let b = trigger.max();
        let portal = Position::new((a.x_cm + b.x_cm) / 2, (a.z_cm + b.z_cm) / 2);
        let arrival = region.default_spawn_position();
        // Arrival and first passage share one axis: a row (most regions) or, for the
        // Ancestral Arena's south road, a column (ADR-0070).
        assert!(arrival.z_cm == portal.z_cm || arrival.x_cm == portal.x_cm);
        assert!(region.sweep_axis(arrival, portal, extent));

        let destination = catalog.region(passage.destination_region()).unwrap();
        let spawn = destination
            .spawn_pad_position(passage.destination_pad())
            .unwrap();
        assert!(destination.is_walkable(spawn, extent));
        assert!(
            destination
                .passages()
                .iter()
                .any(|back| back.destination_region() == region.key())
        );
    }
    let capital = catalog.region("capital").unwrap();
    assert!(capital.is_walkable(Position::new(9960, 0), extent));
    assert!(!capital.is_walkable(Position::new(9961, 0), extent));
    assert!(capital.is_walkable(Position::new(-1721, -1620), extent));
    assert!(!capital.is_walkable(Position::new(-1720, -1620), extent));
    assert!(!capital.sweep_axis(
        Position::new(-1750, -1620),
        Position::new(-750, -1620),
        extent
    ));
    assert!(!capital.sweep_axis(Position::new(0, 0), Position::new(15, 15), extent));
    assert!(!capital.is_walkable(Position::new(i32::MIN, i32::MAX), extent));
}

#[test]
fn c011_i04_sweep_rejects_a_thin_obstacle_between_walkable_endpoints() {
    let catalog = load_changed("regions/capital.json", |region| {
        region["obstacles"].as_array_mut().unwrap().push(json!({
            "min_x_cm": 1000, "min_z_cm": 300, "max_x_cm": 1001, "max_z_cm": 500
        }));
    })
    .unwrap();
    let capital = catalog.region("capital").unwrap();
    let extent = catalog.mount().footprint_half_extent_cm();
    let start = Position::new(950, 400);
    let end = Position::new(1050, 400);
    assert!(capital.is_walkable(start, extent));
    assert!(capital.is_walkable(end, extent));
    assert!(!capital.sweep_axis(start, end, extent));
}

#[test]
fn c014_i01_i02_manifest_rejects_duplicate_keys_paths_and_traversal() {
    for (field, replacement, expected) in [
        (
            "id",
            json!("capital"),
            CatalogErrorClass::DuplicateDefinition,
        ),
        (
            "path",
            json!("regions/capital.json"),
            CatalogErrorClass::DuplicatePath,
        ),
        (
            "path",
            json!("regions/../outer-forest.json"),
            CatalogErrorClass::UnsafePath,
        ),
        (
            "path",
            json!("/outer-forest.json"),
            CatalogErrorClass::UnsafePath,
        ),
    ] {
        let mut bad = manifest();
        bad["entries"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|entry| entry["id"] == "outer-forest")
            .unwrap()[field] = replacement;
        let bytes = serde_json::to_vec(&bad).unwrap();
        assert_eq!(Catalog::load(&bytes, &files()).unwrap_err().class, expected);
    }

    let mut bad = manifest();
    bad["entries"].as_array_mut().unwrap().swap(3, 4);
    let bytes = serde_json::to_vec(&bad).unwrap();
    assert_eq!(
        Catalog::load(&bytes, &files()).unwrap_err().class,
        CatalogErrorClass::InvalidManifestOrder
    );
}

#[test]
fn c014_i02_sizes_versions_and_raw_bytes_are_checked_before_publish() {
    let mut bad = manifest();
    bad["schema_version"] = json!(2);
    let bytes = serde_json::to_vec(&bad).unwrap();
    assert_eq!(
        Catalog::load(&bytes, &files()).unwrap_err().class,
        CatalogErrorClass::UnsupportedSchema
    );
    assert_eq!(
        Catalog::load(&vec![b' '; MAX_MANIFEST_BYTES + 1], &files())
            .unwrap_err()
            .class,
        CatalogErrorClass::SizeLimit
    );

    let oversized = vec![b' '; MAX_DEFINITION_BYTES + 1];
    let mut unhashed = files();
    // ADR-0047: the appearance catalog sorts first and has the region files' larger limit.
    assert_eq!(unhashed[0].path, "appearance/catalog.json");
    unhashed.rotate_left(1);
    unhashed[0].bytes = &oversized;
    assert_eq!(
        Catalog::load(MANIFEST, &unhashed).unwrap_err().class,
        CatalogErrorClass::SizeLimit
    );
    unhashed[0].bytes = b"not JSON";
    assert_eq!(
        Catalog::load(MANIFEST, &unhashed).unwrap_err().class,
        CatalogErrorClass::HashMismatch
    );
    assert_eq!(
        Catalog::load(MANIFEST, &unhashed[1..]).unwrap_err().class,
        CatalogErrorClass::MissingFile
    );
}

#[test]
fn c014_i03_c013_i01_reject_invalid_references_blocked_pads_and_habitat() {
    let invalid_destination = load_changed("regions/capital.json", |region| {
        region["passages"][0]["destination_pad"] = json!("missing-pad");
    });
    assert_eq!(
        invalid_destination.unwrap_err().class,
        CatalogErrorClass::InvalidReference
    );

    let blocked_pad = load_changed("regions/capital.json", |region| {
        region["obstacles"].as_array_mut().unwrap().push(json!({
            "min_x_cm": -10, "min_z_cm": -10, "max_x_cm": 10, "max_z_cm": 10,
        }));
    });
    assert_eq!(
        blocked_pad.unwrap_err().class,
        CatalogErrorClass::InvalidGeometry
    );

    let blocked_habitat = load_changed("regions/outer-forest.json", |region| {
        region["obstacles"].as_array_mut().unwrap().push(json!({
            "min_x_cm": 1500, "min_z_cm": 500, "max_x_cm": 1540, "max_z_cm": 540,
        }));
    });
    assert_eq!(
        blocked_habitat.unwrap_err().class,
        CatalogErrorClass::InvalidGeometry
    );

    let oversized_collection = load_changed("regions/capital.json", |region| {
        region["obstacles"] = Value::Array(vec![
            json!({
                "min_x_cm": -10, "min_z_cm": 300, "max_x_cm": 10, "max_z_cm": 310,
            });
            193
        ]);
    });
    assert_eq!(
        oversized_collection.unwrap_err().class,
        CatalogErrorClass::InvalidJson
    );

    let wrong_attack = load_changed("creatures/forest-creature.json", |creature| {
        creature["attack"] = json!("starter-mount");
    });
    assert_eq!(
        wrong_attack.unwrap_err().class,
        CatalogErrorClass::InvalidReference
    );
}

#[test]
fn c011_i07_c012_i03_c016_i04_reject_invalid_tuning() {
    let mount = load_changed("mounts/starter-mount.json", |def| {
        def["step_cm"] = json!(101)
    });
    let attack = load_changed("attacks/contact-strike.json", |def| {
        def["tuning"]["combat_lock_ticks"] = json!(19);
    });
    let reward = load_changed("rewards/forest-encounter-reward.json", |def| {
        def["delta"] = json!(0)
    });

    for bad in [mount, attack, reward] {
        assert_eq!(bad.unwrap_err().class, CatalogErrorClass::InvalidTuning);
    }
}
