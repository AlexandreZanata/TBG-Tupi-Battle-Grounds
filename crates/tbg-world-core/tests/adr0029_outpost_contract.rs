//! ADR-0029 contract tests for the Starter Outpost MVP (`Explorer Outpost`).

#[path = "support/regions.rs"]
mod regions;

use std::collections::BTreeSet;

use tbg_world_core::content::{Catalog, DefinitionKind, StructureKind, Temperament};
use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, CharacterId, CharacterRevision, ClientSeq,
    CombatAction, EntityLife, Position, RegionId, Tick, WorldState,
};

const CAPITAL: RegionId = RegionId::FIRST;
const FOREST: RegionId = match RegionId::new(2) {
    Some(id) => id,
    None => unreachable!(),
};

fn catalog() -> Catalog {
    Catalog::shipped().expect("the authored catalog must be valid")
}

fn world(catalog: &Catalog) -> WorldState {
    regions::world(catalog, 1, 0x5442_4729)
}

#[test]
fn adr0029_outpost_layout_multi_spawn_and_declarative_structures() {
    let catalog = catalog();
    let capital = catalog.region("capital").unwrap();
    let extent = catalog.mount().footprint_half_extent_cm();

    // ADR-0065 expands Explorer City into a 180 m x 180 m square strictly containing the
    // historical Revision 13 interior and Grand Frontier Ranch.
    assert_eq!(capital.bounds().min(), Position::new(-8000, -10000));
    assert_eq!(capital.bounds().max(), Position::new(10000, 8000));

    // Plaza, declarative buildings/fences/props, and reserved expansion clearings.
    let plaza = capital.plaza().expect("outpost declares central plaza");
    assert_eq!(plaza.center(), Position::new(0, 0));
    assert!(plaza.radius_cm() >= 700);
    assert!(
        capital
            .structures()
            .iter()
            .any(|s| s.kind() == StructureKind::Building && s.asset_id() == "outpost_lodge_a")
    );
    assert!(
        capital
            .structures()
            .iter()
            .filter(|s| s.kind() == StructureKind::Fence)
            .count()
            >= 20
    );
    assert!(capital.expansion_plots().len() >= 2);

    // Multi-point safe player spawn across distinct plaza pads.
    let arrivals = capital.arrival_positions();
    assert!(arrivals.len() >= 6);
    let mut distinct = BTreeSet::new();
    for ordinal in 1..=6 {
        let pos = capital.spawn_position_for(CharacterId::new(ordinal).unwrap());
        assert!(capital.is_walkable(pos, extent));
        distinct.insert((pos.x_cm, pos.z_cm));
    }
    assert_eq!(distinct.len(), 6);
    assert_eq!(
        capital.spawn_position_for(CharacterId::FIRST),
        capital.default_spawn_position()
    );

    // Open farm entrances (North & East) admit players straight into the fenced paddock.
    assert!(capital.sweep_axis(
        Position::new(-1940, 600),
        Position::new(-1940, 1700),
        extent
    ));
    assert!(capital.sweep_axis(
        Position::new(-200, 2250),
        Position::new(-1200, 2250),
        extent
    ));
    // Fence walls block players and animals from crossing the perimeter.
    assert!(!capital.sweep_axis(
        Position::new(-2600, 600),
        Position::new(-2600, 1600),
        extent
    ));
}

#[test]
fn adr0029_starter_farm_juvenile_capybaras_stay_contained_and_pve_only() {
    let catalog = catalog();
    // ADR-0065 moved the young capybara pen from Explorer City to Beginners' City.
    let beginners_id = catalog.region_id("beginners-city").unwrap();
    let beginners_def = catalog.region("beginners-city").unwrap();
    let forest_def = catalog.region("outer-forest").unwrap();

    // Wild outer-forest capybara stats remain strictly unaltered.
    let wild = forest_def.species_named("capybara").unwrap();
    assert_eq!(wild.max_hp(), 20);
    assert_eq!(wild.experience(), 20);
    assert_eq!(wild.footprint_half_extent_cm(), 40);
    assert!(wild.elite().is_some());

    // Juvenile starter-farm capybara: passive, reduced HP/XP, smaller scale, no mini-boss.
    let juvenile = beginners_def.species_named("capybara-juvenile").unwrap();
    assert_eq!(juvenile.temperament(), Temperament::Passive);
    assert_eq!(juvenile.max_hp(), 12);
    assert_eq!(juvenile.experience(), 8);
    assert_eq!(juvenile.footprint_half_extent_cm(), 28);
    assert!(juvenile.elite().is_none());

    let mut world = world(&catalog);
    let p1 = world
        .spawn_character(
            beginners_id,
            CharacterId::FIRST,
            CharacterRevision::FIRST,
            Position::new(-550, 1700),
        )
        .unwrap();
    let p2 = world
        .spawn_character(
            beginners_id,
            CharacterId::new(2).unwrap(),
            CharacterRevision::FIRST,
            Position::new(-450, 1700),
        )
        .unwrap();
    let lease1 = world.attach_control(p1).unwrap();

    // Step until all 6 juvenile capybaras have spawned (6 * 40 ticks + margin).
    for tick in 1..=260 {
        world.step(beginners_id, Tick::new(tick)).unwrap();
    }

    let view = world
        .region(beginners_id)
        .unwrap()
        .project_view(p1, &[], &[])
        .unwrap();
    let capybaras: Vec<_> = view
        .iter()
        .filter(|e| {
            e.content.kind == DefinitionKind::Creature && e.content.key == "capybara-juvenile"
        })
        .collect();
    assert_eq!(capybaras.len(), 6, "all 6 juvenile capybaras spawn");

    // Verify zero escape outside the Beginners' City pen habitat (x in [-1600..500], z in [1300..3300]).
    for capy in &capybaras {
        assert!(
            (-1600..=500).contains(&capy.pose.position.x_cm)
                && (1300..=3300).contains(&capy.pose.position.z_cm),
            "juvenile capybara escaped fenced paddock: {:?}",
            capy.pose.position
        );
    }

    let target = capybaras[0].handle;
    // ADR-0035: the juvenile's experience follows its own level.
    let genetics = catalog.genetics().unwrap();
    let juvenile = genetics.wildlife("capybara-juvenile").unwrap();
    let level = world
        .region(beginners_id)
        .unwrap()
        .entity_view(target)
        .unwrap()
        .level;
    let expected = genetics
        .rewards()
        .experience(8, level, juvenile.reference_level());

    // PvP is strictly forbidden inside Beginners' City.
    let pvp = world
        .step_with_combat(
            beginners_id,
            Tick::new(261),
            &[CombatAction {
                candidate: AttackCandidate {
                    lease: lease1,
                    seq: ClientSeq::new(1).unwrap(),
                    target: p2,
                },
                kind: AttackKind::Ranged,
            }],
            &mut |_| false,
        )
        .unwrap();
    assert_eq!(pvp.attack_results[0].outcome, AttackOutcome::RuleRejected);

    // PvE ranged attack works inside the hunting pen and awards reduced XP (8) on defeat.
    let mut seq = 2_u64;
    let mut defeated = false;
    for tick in 262..=420 {
        let actions = if tick % 30 == 0 {
            let s = seq;
            seq += 1;
            vec![CombatAction {
                candidate: AttackCandidate {
                    lease: lease1,
                    seq: ClientSeq::new(s).unwrap(),
                    target,
                },
                kind: AttackKind::Ranged,
            }]
        } else {
            Vec::new()
        };
        let step = world
            .step_with_combat(beginners_id, Tick::new(tick), &actions, &mut |_| false)
            .unwrap();
        if !step.attack_results.is_empty()
            && step.attack_results[0].outcome == AttackOutcome::Applied
        {
            let region = world.region(beginners_id).unwrap();
            let gone = match region.entity_view(target) {
                Ok(e) => e.life == EntityLife::Defeated,
                Err(_) => true,
            };
            if gone {
                defeated = true;
                assert_eq!(region.character_experience(p1), Ok(expected));
                break;
            }
        }
        // Keep checking that frightened capybaras never flee outside their pen habitat.
        let view = world
            .region(beginners_id)
            .unwrap()
            .project_view(p1, &[], &[])
            .unwrap();
        for e in &view {
            if e.content.kind == DefinitionKind::Creature {
                assert!(
                    (-1600..=500).contains(&e.pose.position.x_cm)
                        && (1300..=3300).contains(&e.pose.position.z_cm),
                    "fleeing capybara crossed fence boundary: {:?}",
                    e.pose.position
                );
            }
        }
    }
    assert!(defeated, "ranged PvE shot defeated juvenile capybara");
}
