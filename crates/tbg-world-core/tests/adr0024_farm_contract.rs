//! ADR-0024: analog steering, edge-to-edge strike reach, the capybara herd,
//! experience and Evolution forms.

use std::{fs, path::Path};

use tbg_world_core::{
    AttackCandidate, AttackOutcome, CharacterId, CharacterRevision, ClientSeq, ControlLease,
    Direction, EntityHandle, EntityLife, Facing, MovePose, MoveProfile, Position, RegionActivation,
    RegionId, RegionRunId, Tick, WorldId, WorldState,
    content::{Catalog, ContentFile, DefinitionKind},
    step_movement_with,
};

fn catalog() -> Catalog {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let manifest = fs::read(root.join("catalog.json")).unwrap();
    let paths = Catalog::definition_paths(&manifest).unwrap();
    let bytes = paths
        .each_ref()
        .map(|path| fs::read(root.join(path)).unwrap());
    let files = paths
        .iter()
        .zip(&bytes)
        .map(|(path, bytes)| ContentFile { path, bytes })
        .collect::<Vec<_>>();
    Catalog::load(&manifest, &files).unwrap()
}

fn world(catalog: &Catalog) -> (WorldState, RegionId) {
    let forest = RegionId::new(2).unwrap();
    let world = WorldState::new(
        WorldId::FIRST,
        catalog,
        [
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
        ],
        7,
    )
    .unwrap();
    (world, forest)
}

fn capybaras(world: &WorldState, forest: RegionId, viewer: EntityHandle) -> Vec<EntityHandle> {
    let region = world.region(forest).unwrap();
    region
        .project_view(viewer, &[], &[])
        .unwrap()
        .into_iter()
        .filter(|view| {
            view.content.kind == DefinitionKind::Creature && view.content.key == "capybara"
        })
        .map(|view| view.handle)
        .collect()
}

#[test]
fn adr0024_steering_moves_one_full_step_at_any_heading_and_keeps_the_keypad_rule() {
    let profile = MoveProfile::new(15, 40).unwrap();
    let start = MovePose {
        position: Position::new(0, 0),
        facing: Facing::North,
    };
    let open = |_: Position, _: Position, _: i32| true;
    // Keypad vectors through the analog constructor match C004 exactly.
    for (x, z) in [(1, 0), (1, 1), (0, -1), (-1, 1)] {
        let keypad = step_movement_with(start, profile, Direction::new(x, z).unwrap(), open);
        let analog = step_movement_with(start, profile, Direction::steer(x, z).unwrap(), open);
        assert_eq!(keypad, analog);
    }
    // A shallow heading moves about one step along it, never more.
    let shallow = step_movement_with(start, profile, Direction::steer(127, 40).unwrap(), open);
    let (dx, dz) = (shallow.position.x_cm, shallow.position.z_cm);
    assert!(
        (13..=15).contains(&dx) && (3..=5).contains(&dz),
        "{dx} {dz}"
    );
    assert!(dx * dx + dz * dz <= 15 * 15);
    assert_eq!(Direction::steer(-128, 0), None);
    assert_eq!(
        Direction::toward(Position::new(0, 0), Position::new(300, -300)).components(),
        (127, -127)
    );
}

#[test]
fn adr0024_herd_strikes_grant_experience_and_corpses_respawn() {
    let catalog = catalog();
    let (mut world, forest) = world(&catalog);
    let meadow = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    let viewer = world
        .spawn_character(
            forest,
            CharacterId::new(2).unwrap(),
            CharacterRevision::FIRST,
            meadow,
        )
        .unwrap();
    world.step(forest, Tick::new(1)).unwrap();
    let herd = capybaras(&world, forest, viewer);
    assert_eq!(herd.len(), 6, "the whole herd spawns near its home");

    // Strike one member until it falls, standing beside it before each strike.
    let target = herd[0];
    let mut striker = None;
    let mut tick = 2;
    let mut applied = 0;
    while applied < 2 && tick < 100 {
        let at = world
            .region(forest)
            .unwrap()
            .entity_view(target)
            .unwrap()
            .pose
            .position;
        let (actor, lease) = beside(&mut world, forest, striker.take(), at);
        let candidate = AttackCandidate {
            lease,
            seq: ClientSeq::new(tick).unwrap(),
            target,
        };
        let step = world
            .step_with_attacks(forest, Tick::new(tick), &[candidate], &mut |_| false)
            .unwrap();
        if step.attack_results[0].outcome == AttackOutcome::Applied {
            applied += 1;
        }
        striker = Some((actor, lease));
        tick += 1;
    }
    let (actor, _) = striker.unwrap();
    let region = world.region(forest).unwrap();
    assert_eq!(
        region.character_experience(actor).unwrap(),
        20,
        "the defeat grants experience"
    );
    assert_eq!(
        region.entity_view(target).unwrap().life,
        EntityLife::Defeated,
        "the corpse stays visible"
    );

    // ADR-0025: species tuning and per-territory respawns.
    let (forest_definition, species) = catalog.species("capybara").unwrap();
    let corpse_ticks = species.tuning().corpse_ticks;
    let respawn_ticks = forest_definition.territories()[0].residents()[0].respawn_ticks();
    for _ in 0..corpse_ticks {
        world.step(forest, Tick::new(tick)).unwrap();
        tick += 1;
    }
    assert!(
        world.region(forest).unwrap().entity_view(target).is_err(),
        "the corpse is removed"
    );
    for _ in 0..=respawn_ticks {
        world.step(forest, Tick::new(tick)).unwrap();
        tick += 1;
    }
    assert_eq!(
        capybaras(&world, forest, viewer).len(),
        6,
        "the herd is whole again"
    );
}

/// Place the striking character within reach of a point, replacing the previous one.
fn beside(
    world: &mut WorldState,
    forest: RegionId,
    previous: Option<(EntityHandle, ControlLease)>,
    at: Position,
) -> (EntityHandle, ControlLease) {
    if let Some((actor, lease)) = previous {
        world.detach_control(lease).unwrap();
        world.despawn(actor).unwrap();
    }
    let region = world.region(forest).unwrap().definition().clone();
    let mut spot = Position::new(at.x_cm - 150, at.z_cm);
    while !region.is_walkable(spot, 40) {
        spot.x_cm += 20;
    }
    let actor = world
        .spawn_character(forest, CharacterId::FIRST, CharacterRevision::FIRST, spot)
        .unwrap();
    (actor, world.attach_control(actor).unwrap())
}

#[test]
fn adr0024_experience_reaches_larger_evolution_forms() {
    let catalog = catalog();
    let (mut world, forest) = world(&catalog);
    let home = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    let actor = world
        .spawn_experienced_character(
            forest,
            CharacterId::FIRST,
            CharacterRevision::FIRST,
            home,
            120,
        )
        .unwrap();
    let view = world.region(forest).unwrap().entity_view(actor).unwrap();
    assert_eq!(view.content.key, "starter-mount-adult");
    assert_eq!(view.max_hp, 130);
    assert_eq!(view.experience, 120);
    assert!(
        catalog.content_ref(view.content).is_some(),
        "each form is public"
    );
}
