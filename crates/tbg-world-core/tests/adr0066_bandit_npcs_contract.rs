//! ADR-0066 Mounted Aggressive Bandit NPCs, 3 Organizations, Alphas, Multi-Level Tiers, and Bandit City
//! (`C005`, `C007`, `C012`, `C021`).

#[path = "support/regions.rs"]
mod regions;

use std::collections::BTreeSet;
use tbg_world_core::{
    CharacterId, CharacterRevision, Position, RiskTier, Tick,
    content::{BANDIT_NPCS_REVISION, BanditOrg, Catalog, ContentId, DefinitionKind, Temperament},
};

#[test]
fn adr0066_c005_c007_bandit_organizations_alphas_levels_and_bandit_city() {
    let catalog = Catalog::shipped().expect("shipped catalog");
    // Later revisions (ADR-0067 and on) keep this content; only the floor is pinned here.
    assert!(catalog.revision() >= BANDIT_NPCS_REVISION);
    // ADR-0070 adds the Ancestral Arena as region 15.
    assert_eq!(catalog.regions().len(), 15);

    // Verify stable wire ordinals 47..=52 for all 6 mounted bandit forms
    // (following colossal mounts tyrannosaurus-mount=45 and brontosaurus-mount=46).
    for (key, ordinal) in [
        ("bandit-raider", 47),
        ("bandit-raider-alpha", 48),
        ("bandit-pillager", 49),
        ("bandit-pillager-alpha", 50),
        ("bandit-marauder", 51),
        ("bandit-marauder-alpha", 52),
    ] {
        let id = ContentId {
            kind: DefinitionKind::Creature,
            key,
        };
        assert_eq!(catalog.content_ref(id), Some(ordinal));
        assert_eq!(catalog.definition_id(ordinal), Some(id));
    }

    // Bandit City: Lawless Red stronghold with portals to scorched-lands & ancient-highlands,
    // fortified structures, and all 3 bandit organizations + Alpha bosses.
    let bc = catalog.region("bandit-city").expect("bandit-city");
    assert_eq!(bc.default_risk(), RiskTier::Red);
    assert!(bc.structures().len() >= 10);
    assert!(
        bc.passages()
            .iter()
            .any(|p| p.destination_region() == "scorched-lands")
    );
    assert!(
        bc.passages()
            .iter()
            .any(|p| p.destination_region() == "ancient-highlands")
    );

    let mut orgs = BTreeSet::new();
    let mut min_levels = Vec::new();
    // ADR-0069 adds non-bandit outskirt wildlife (megalania) to Bandit City.
    for sp in bc.species().iter().filter(|sp| sp.bandit().is_some()) {
        let profile = sp
            .bandit()
            .expect("bandit-city species have bandit profile");
        orgs.insert(format!("{:?}", profile.org));
        assert_eq!(sp.temperament(), Temperament::Territorial);
        let alpha = sp
            .elite()
            .expect("every bandit organization has an Alpha boss");
        assert!(alpha.bandit().is_some());
        assert_eq!(alpha.temperament(), Temperament::Territorial);
        assert!(alpha.max_hp() > sp.max_hp());
        let lv = catalog
            .genetics()
            .unwrap()
            .wildlife(sp.key())
            .unwrap()
            .levels()
            .bounds()
            .unwrap()
            .0;
        min_levels.push(lv);
    }
    assert_eq!(
        orgs.len(),
        3,
        "all 3 bandit organizations inhabit Bandit City"
    );
    assert!(orgs.contains(&format!("{:?}", BanditOrg::AshClaw)));
    assert!(orgs.contains(&format!("{:?}", BanditOrg::IronFang)));
    assert!(orgs.contains(&format!("{:?}", BanditOrg::FrostCrown)));
    assert!(
        min_levels.windows(2).all(|w| w[0] < w[1]),
        "bandit tiers rise across organizations: {min_levels:?}"
    );
}

#[test]
fn adr0066_c012_mounted_bandit_pack_spawns_alphas_and_engages_aggressively() {
    let catalog = Catalog::shipped().unwrap();
    let bc_id = catalog.region_id("bandit-city").unwrap();
    let mut world = regions::world(&catalog, 7, 0xBAD1_7001);

    // Spawn explorer inside Ashclaw Gate Patrol (-2900, -2500) outside arrival sanctuary.
    let explorer = world
        .spawn_character(
            bc_id,
            CharacterId::FIRST,
            CharacterRevision::FIRST,
            Position::new(-2900, -2200),
        )
        .unwrap();
    let _lease = world.attach_control(explorer).unwrap();
    let initial_hp = world
        .region(bc_id)
        .unwrap()
        .entity_view(explorer)
        .unwrap()
        .hp;

    // Step enough ticks for pack + Alpha leader to spawn, detect proximity, and attack!
    let mut saw_bandit = false;
    let mut saw_alpha = false;
    let mut took_damage = false;
    for tick in 1..=360 {
        world.step(bc_id, Tick::new(tick)).unwrap();
        let region = world.region(bc_id).unwrap();
        let view = region.project_view(explorer, &[], &[]).unwrap();
        for e in &view {
            if e.content.key == "bandit-raider" {
                saw_bandit = true;
            }
            if e.content.key == "bandit-raider-alpha" {
                saw_alpha = true;
            }
        }
        if region.entity_view(explorer).unwrap().hp < initial_hp {
            took_damage = true;
            break;
        }
    }
    assert!(saw_bandit, "mounted bandit pack must spawn");
    assert!(saw_alpha, "mounted bandit pack must spawn an Alpha leader");
    assert!(
        took_damage,
        "territorial mounted bandit pack must aggressively engage player"
    );
}
