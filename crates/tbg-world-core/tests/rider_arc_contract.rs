//! Proposed ORIGIN-RIDER-ARC: sector is deterministic, mounted-only and checked before damage.

use std::{fs, path::Path};
use tbg_world_core::{
    content::{Catalog, ContentFile},
    *,
};

fn catalog() -> Catalog {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let manifest = fs::read(root.join("catalog.json")).unwrap();
    let paths = Catalog::definition_paths(&manifest).unwrap();
    let bytes = paths.each_ref().map(|p| fs::read(root.join(p)).unwrap());
    let files: Vec<_> = paths
        .iter()
        .zip(&bytes)
        .map(|(path, bytes)| ContentFile { path, bytes })
        .collect();
    Catalog::load(&manifest, &files).unwrap()
}

#[test]
fn lateral_and_boundary_targets_are_in_arc_while_rear_targets_are_refused() {
    let catalog = catalog();
    let rule = catalog.mount().rider();
    assert_eq!(rule.mounted_aim_rear_permille(), 364);
    for (facing, fx, fz) in [
        (Facing::North, 0, 1),
        (Facing::NorthEast, 1, 1),
        (Facing::East, 1, 0),
        (Facing::SouthEast, 1, -1),
        (Facing::South, 0, -1),
        (Facing::SouthWest, -1, -1),
        (Facing::West, -1, 0),
        (Facing::NorthWest, -1, 1),
    ] {
        let origin = Position::new(-732, 1220);
        let pose = MovePose {
            position: origin,
            facing,
        };
        for side in [-1, 1] {
            for (rear, inside) in [(0, true), (364, true), (365, false), (1_000, false)] {
                let to = Position::new(
                    origin.x_cm + side * 1_000 * fz - rear * fx,
                    origin.z_cm - side * 1_000 * fx - rear * fz,
                );
                assert_eq!(rule.mounted_shot_in_arc(pose, to), inside);
            }
        }
    }
}

#[test]
fn mounted_rear_shot_does_not_spend_cooldown_or_damage_prey_and_on_foot_can_turn() {
    let catalog = catalog();
    let forest = RegionId::new(2).unwrap();
    let activations = [
        RegionActivation {
            region: RegionId::FIRST,
            catalog_key: "capital",
            run: RegionRunId::new(1).unwrap(),
        },
        RegionActivation {
            region: forest,
            catalog_key: "outer-forest",
            run: RegionRunId::new(2).unwrap(),
        },
    ];
    let mut world = WorldState::new(WorldId::FIRST, &catalog, activations, 19).unwrap();
    world.step(forest, Tick::new(1)).unwrap();
    let meadow = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    let start = Position::new(meadow.x_cm, meadow.z_cm + 640);
    let actor = world
        .spawn_character(
            forest,
            CharacterId::new(11).unwrap(),
            CharacterRevision::FIRST,
            start,
        )
        .unwrap();
    let lease = world.attach_control(actor).unwrap();
    let region = world.region(forest).unwrap();
    let prey = region
        .project_view(actor, &[], &[])
        .unwrap()
        .into_iter()
        .filter(|v| {
            v.content.key == "capybara"
                && !catalog
                    .mount()
                    .rider()
                    .mounted_shot_in_arc(region.entity_view(actor).unwrap().pose, v.pose.position)
        })
        .min_by_key(|v| {
            (v.pose.position.x_cm - start.x_cm).pow(2) + (v.pose.position.z_cm - start.z_cm).pow(2)
        })
        .unwrap();
    let (target, initial_hp) = (prey.handle, prey.hp);
    let shot = |world: &mut WorldState, at: u64| {
        world
            .step_with_combat(
                forest,
                Tick::new(at),
                &[CombatAction {
                    candidate: AttackCandidate {
                        lease,
                        seq: ClientSeq::new(at).unwrap(),
                        target,
                    },
                    kind: AttackKind::Ranged,
                }],
                &mut |_| true,
            )
            .unwrap()
            .attack_results[0]
            .outcome
    };
    assert_eq!(shot(&mut world, 2), AttackOutcome::RuleRejected);
    assert_eq!(
        world
            .region(forest)
            .unwrap()
            .entity_view(target)
            .unwrap()
            .hp,
        initial_hp
    );
    assert_eq!(
        world
            .region(forest)
            .unwrap()
            .attack_ready_tick(actor)
            .unwrap(),
        Tick::ZERO
    );
    world
        .enqueue_ride(lease, ClientSeq::new(3).unwrap(), RideCommand::Dismount)
        .unwrap();
    for at in 3..=3 + u64::from(catalog.mount().rider().dismount_ticks()) {
        world.step(forest, Tick::new(at)).unwrap();
    }
    assert_eq!(
        shot(
            &mut world,
            4 + u64::from(catalog.mount().rider().dismount_ticks())
        ),
        AttackOutcome::Applied
    );
    assert!(
        world
            .region(forest)
            .unwrap()
            .entity_view(target)
            .unwrap()
            .hp
            < initial_hp
    );
    assert_eq!(
        world
            .region(forest)
            .unwrap()
            .entity_view(actor)
            .unwrap()
            .aim_target,
        Some(target)
    );
}
