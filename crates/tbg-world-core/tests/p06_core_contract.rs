//! P06 integration fixtures for the authoritative movement and AOI contracts.

use tbg_world_core::content::{Catalog, ContentFile, DefinitionKind, FARMER_IDS};
use tbg_world_core::{
    CELL_SIDE_CM, Cell, CharacterId, CharacterRevision, ClientSeq, Direction, ENTER_RADIUS_CM,
    EXIT_RADIUS_CM, Facing, MovePose, MoveProfile, Position, RegionActivation, RegionId,
    RegionRunId, SimulationRng, TICK_DURATION_MS, TICKS_PER_SECOND, Tick, WorldError, WorldId,
    WorldState, step_movement,
};

const BUNDLE: &[(&str, &[u8])] = &[
    (
        "attacks/contact-strike.json",
        include_bytes!("../../../content/attacks/contact-strike.json"),
    ),
    (
        "creatures/forest-creature.json",
        include_bytes!("../../../content/creatures/forest-creature.json"),
    ),
    (
        "mounts/starter-mount.json",
        include_bytes!("../../../content/mounts/starter-mount.json"),
    ),
    (
        "regions/capital.json",
        include_bytes!("../../../content/regions/capital.json"),
    ),
    (
        "regions/outer-forest.json",
        include_bytes!("../../../content/regions/outer-forest.json"),
    ),
    (
        "rewards/forest-encounter-reward.json",
        include_bytes!("../../../content/rewards/forest-encounter-reward.json"),
    ),
];

fn catalog() -> Catalog {
    let files: Vec<_> = BUNDLE
        .iter()
        .map(|(path, bytes)| ContentFile { path, bytes })
        .collect();
    Catalog::load(include_bytes!("../../../content/catalog.json"), &files)
        .expect("the authored preview catalog must be valid")
}

const CAPITAL: RegionId = RegionId::FIRST;
fn forest() -> RegionId {
    RegionId::new(2).unwrap()
}

fn world() -> WorldState {
    let catalog = catalog();
    let activations = [
        RegionActivation {
            region: CAPITAL,
            catalog_key: "capital",
            run: RegionRunId::new(11).unwrap(),
        },
        RegionActivation {
            region: forest(),
            catalog_key: "outer-forest",
            run: RegionRunId::new(12).unwrap(),
        },
    ];
    WorldState::new(WorldId::FIRST, &catalog, activations, 14).expect("both regions activate")
}

// These Outpost viewpoints see all three residents inside the AOI entry radius.
fn visible_mounted_players(
    view: Vec<tbg_world_core::EntityView<'_>>,
) -> Vec<tbg_world_core::EntityHandle> {
    let (farmers, players): (Vec<_>, Vec<_>) = view
        .into_iter()
        .partition(|row| row.content.kind == DefinitionKind::Farmer);
    assert_eq!(
        farmers
            .iter()
            .map(|row| row.content.key)
            .collect::<Vec<_>>(),
        FARMER_IDS
    );
    assert!(
        players
            .iter()
            .all(|row| row.content.kind == DefinitionKind::Mount)
    );
    players.into_iter().map(|row| row.handle).collect()
}

fn direction(x: i8, z: i8) -> Direction {
    Direction::new(x, z).unwrap()
}

#[test]
fn c003_handles_and_lifetime_fences_survive_entity_reuse() {
    let mut world = world();
    let old_handle = world
        .spawn_character(
            CAPITAL,
            CharacterId::FIRST,
            CharacterRevision::FIRST,
            Position::new(0, 0),
        )
        .unwrap();
    assert_eq!(
        world.spawn_character(
            forest(),
            CharacterId::FIRST,
            CharacterRevision::FIRST,
            Position::new(-3000, 0)
        ),
        Err(WorldError::DuplicateCharacter),
    );
    let lease = world.attach_control(old_handle).unwrap();
    world
        .enqueue_movement(lease, ClientSeq::FIRST, direction(1, 0))
        .unwrap();
    world.despawn(old_handle).unwrap();
    let fresh = world
        .spawn_character(
            CAPITAL,
            CharacterId::FIRST,
            CharacterRevision::FIRST,
            Position::new(0, 0),
        )
        .unwrap();
    assert_eq!(fresh.id, old_handle.id);
    assert_eq!(Some(fresh.generation), old_handle.generation.checked_next());
    let new_lease = world.attach_control(fresh).unwrap();
    assert!(new_lease.generation() > lease.generation());
    assert_eq!(world.detach_control(lease), Err(WorldError::StaleEntity));
    assert_eq!(
        world.step(CAPITAL, Tick::new(1)).unwrap().movement_results[0].resolution,
        Err(WorldError::StaleEntity)
    );
    let region = world.region(CAPITAL).unwrap();
    assert_eq!(
        region.entity_view(fresh).unwrap().pose.position,
        Position::new(0, 0)
    );
    assert_eq!(region.entity_view(old_handle), Err(WorldError::StaleEntity));
    assert_eq!(WorldId::new(0), None);
    assert_eq!(
        CharacterRevision::new(u64::MAX).unwrap().checked_next(),
        None
    );
}

#[test]
fn c004_and_c011_apply_ordered_settings_then_move_once_per_tick() {
    let mut world = world();
    let actor = world
        .spawn_character(
            CAPITAL,
            CharacterId::FIRST,
            CharacterRevision::FIRST,
            Position::new(0, 0),
        )
        .unwrap();
    let old = world.attach_control(actor).unwrap();
    let a = world
        .enqueue_movement(old, ClientSeq::FIRST, direction(-1, 0))
        .unwrap();
    let new = world.attach_control(actor).unwrap();
    assert_eq!(world.detach_control(old), Err(WorldError::StaleLease));
    let b = world
        .enqueue_movement(new, ClientSeq::FIRST, direction(0, 1))
        .unwrap();
    let c = world
        .enqueue_movement(new, ClientSeq::new(2).unwrap(), direction(1, 1))
        .unwrap();
    let d = world
        .enqueue_movement(new, ClientSeq::new(3).unwrap(), direction(-1, 0))
        .unwrap();
    assert_eq!(
        world.enqueue_movement(new, ClientSeq::new(2).unwrap(), direction(0, 0)),
        Err(WorldError::StaleSequence)
    );
    assert_eq!(
        world.step(CAPITAL, Tick::new(2)),
        Err(WorldError::UnexpectedTick)
    );

    let step = world.step(CAPITAL, Tick::new(1)).unwrap();
    let results: Vec<_> = step
        .movement_results
        .iter()
        .map(|event| (event.ingress, event.resolution))
        .collect();
    assert_eq!(
        results,
        [(a, Err(WorldError::StaleLease)), (b, Ok(())), (c, Ok(()))]
    );
    assert_eq!(
        world
            .region(CAPITAL)
            .unwrap()
            .entity_view(actor)
            .unwrap()
            .pose,
        MovePose {
            position: Position::new(10, 10),
            facing: Facing::NorthEast
        }
    );
    assert_eq!(world.region(forest()).unwrap().tick(), Tick::ZERO);

    let next = world.step(CAPITAL, Tick::new(2)).unwrap();
    assert_eq!(next.movement_results[0].ingress, d);
    assert_eq!(
        world
            .region(CAPITAL)
            .unwrap()
            .entity_view(actor)
            .unwrap()
            .pose
            .position,
        Position::new(-5, 10)
    );
    world.detach_control(new).unwrap();
    let detached = world.step(CAPITAL, Tick::new(3)).unwrap();
    assert!(detached.movement_results.is_empty());
    assert_eq!(
        world
            .region(CAPITAL)
            .unwrap()
            .entity_view(actor)
            .unwrap()
            .pose,
        MovePose {
            position: Position::new(-5, 10),
            facing: Facing::West,
        }
    );
    assert_eq!(Direction::new(2, 0), None);
    assert_eq!(TICKS_PER_SECOND * TICK_DURATION_MS, 1_000);
}

#[test]
fn c005_and_c011_sweep_closed_obstacles_and_enforce_region_bounds() {
    let catalog = catalog();
    let capital = catalog.region("capital").unwrap();
    let mount = catalog.mount();
    let profile = MoveProfile::new(mount.step_cm(), mount.footprint_half_extent_cm()).unwrap();
    let extreme = MovePose {
        position: Position::new(i32::MAX, i32::MIN),
        facing: Facing::SouthWest,
    };
    assert_eq!(
        step_movement(capital, extreme, profile, direction(1, -1)),
        extreme
    );
    let obstacle = capital.obstacles()[2];
    let min = obstacle.min();
    let max = obstacle.max();
    let z = (min.z_cm + max.z_cm) / 2;
    let start = Position::new(min.x_cm - profile.half_extent_cm() - 1, z);
    let clear_other_side = Position::new(max.x_cm + profile.half_extent_cm() + 1, z);
    assert!(capital.is_walkable(start, profile.half_extent_cm()));
    assert!(capital.is_walkable(clear_other_side, profile.half_extent_cm()));
    assert!(!capital.sweep_axis(start, clear_other_side, profile.half_extent_cm()));
    let pose = step_movement(
        capital,
        MovePose {
            position: start,
            facing: Facing::West,
        },
        profile,
        direction(1, 1),
    );
    assert_eq!(
        pose,
        MovePose {
            position: Position::new(start.x_cm, start.z_cm + 10),
            facing: Facing::North
        }
    );
    assert_eq!(
        world().spawn_character(
            CAPITAL,
            CharacterId::FIRST,
            CharacterRevision::FIRST,
            capital.bounds().max()
        ),
        Err(WorldError::InvalidPosition),
    );
}

#[test]
fn c006_grid_moves_entities_across_negative_cells() {
    let mut world = world();
    let start = Position::new(-CELL_SIDE_CM - 1, 0);
    let handle = world
        .spawn_character(CAPITAL, CharacterId::FIRST, CharacterRevision::FIRST, start)
        .unwrap();
    let old_cell = Cell::at(start);
    assert_eq!(old_cell, Cell { x: -2, z: 0 });
    assert_eq!(
        world
            .region(CAPITAL)
            .unwrap()
            .occupants(old_cell)
            .collect::<Vec<_>>(),
        [handle]
    );
    let lease = world.attach_control(handle).unwrap();
    world
        .enqueue_movement(lease, ClientSeq::FIRST, direction(1, 0))
        .unwrap();
    world.step(CAPITAL, Tick::new(1)).unwrap();
    let region = world.region(CAPITAL).unwrap();
    let new_cell = Cell::at(region.entity_view(handle).unwrap().pose.position);
    assert_eq!(new_cell, Cell { x: -1, z: 0 });
    assert_eq!(region.occupants(old_cell).next(), None);
    // ADR-0029 starter farm fauna live in SW cell (-1, 0); verify the character
    // itself enters and leaves the cell cleanly.
    assert!(region.occupants(new_cell).any(|entity| entity == handle));
    world.despawn(handle).unwrap();
    assert!(
        !world
            .region(CAPITAL)
            .unwrap()
            .occupants(new_cell)
            .any(|entity| entity == handle)
    );
}

#[test]
fn c006_aoi_is_complete_and_generation_aware_with_hysteresis() {
    let mut world = world();
    let mut spawn = |ordinal, from_center| {
        world
            .spawn_character(
                CAPITAL,
                CharacterId::new(ordinal).unwrap(),
                CharacterRevision::FIRST,
                Position::new(-3_000 + from_center, 0),
            )
            .unwrap()
    };
    let viewer = spawn(1, 0);
    let enter = spawn(2, ENTER_RADIUS_CM);
    let retained = spawn(3, EXIT_RADIUS_CM);
    let expired = spawn(4, EXIT_RADIUS_CM + 1);
    let unretained = spawn(5, ENTER_RADIUS_CM + 1);
    let distant_relevant = spawn(6, EXIT_RADIUS_CM + 50);

    let previous = [retained, expired];
    let required = [distant_relevant];
    let region = world.region(CAPITAL).unwrap();
    assert_eq!(
        visible_mounted_players(region.project_view(viewer, &previous, &required).unwrap()),
        [viewer, enter, retained, distant_relevant]
    );
    assert!(
        !visible_mounted_players(region.project_view(viewer, &[], &[]).unwrap())
            .contains(&unretained)
    );
    world.despawn(retained).unwrap();
    assert_eq!(
        visible_mounted_players(
            world
                .region(CAPITAL)
                .unwrap()
                .project_view(viewer, &previous, &[])
                .unwrap()
        ),
        [viewer, enter]
    );
}

#[test]
fn c006_admission_does_not_truncate_a_concentrated_view() {
    let mut world = world();
    let mut occupants = Vec::new();
    for ordinal in 1..=64 {
        occupants.push(
            world
                .spawn_character(
                    CAPITAL,
                    CharacterId::new(ordinal).unwrap(),
                    CharacterRevision::FIRST,
                    Position::new(0, 0),
                )
                .unwrap(),
        );
    }
    assert_eq!(
        world.spawn_character(
            CAPITAL,
            CharacterId::new(65).unwrap(),
            CharacterRevision::FIRST,
            Position::new(0, 0),
        ),
        Err(WorldError::CharacterCapacity)
    );
    let region = world.region(CAPITAL).unwrap();
    let view = region.project_view(occupants[0], &[], &[]).unwrap();
    assert_eq!(visible_mounted_players(view), occupants);
}

#[test]
fn c006_i06_reservation_and_live_slot_share_the_same_concentration_budget() {
    let mut world = world();
    for ordinal in 1..64 {
        world
            .spawn_character(
                CAPITAL,
                CharacterId::new(ordinal).unwrap(),
                CharacterRevision::FIRST,
                Position::new(0, 0),
            )
            .unwrap();
    }
    let reserved_character = CharacterId::new(64).unwrap();
    let other_character = CharacterId::new(65).unwrap();
    let reservation = world
        .reserve_character(CAPITAL, reserved_character)
        .unwrap();
    let capital = world.region(CAPITAL).unwrap();
    assert_eq!(capital.reserved_character_count(), 1);
    assert_eq!(capital.entity_count(), 63 + FARMER_IDS.len());
    assert_eq!(
        world.reserve_character(CAPITAL, other_character),
        Err(WorldError::CharacterCapacity)
    );
    assert_eq!(
        world.spawn_character(
            CAPITAL,
            other_character,
            CharacterRevision::FIRST,
            Position::new(0, 0)
        ),
        Err(WorldError::CharacterCapacity)
    );
    world.release_character_reservation(reservation).unwrap();

    let reservation = world.reserve_character(CAPITAL, other_character).unwrap();
    world
        .spawn_reserved_character(reservation, CharacterRevision::FIRST, Position::new(0, 0))
        .unwrap();
    let capital = world.region(CAPITAL).unwrap();
    assert_eq!(capital.reserved_character_count(), 0);
    assert_eq!(capital.entity_count(), 64 + FARMER_IDS.len());
    assert_eq!(
        world.reserve_character(CAPITAL, reserved_character),
        Err(WorldError::CharacterCapacity)
    );
}

#[test]
fn c006_i02_effective_threats_outside_the_band_are_fenced_on_despawn() {
    let mut world = world();
    let spawn = |world: &mut WorldState, ordinal, x_cm| {
        world
            .spawn_character(
                CAPITAL,
                CharacterId::new(ordinal).unwrap(),
                CharacterRevision::FIRST,
                Position::new(x_cm, 0),
            )
            .unwrap()
    };
    let viewer = spawn(&mut world, 1, -3_000);
    let far_x = -3_000 + EXIT_RADIUS_CM + 50;
    let threat = spawn(&mut world, 2, far_x);
    let current_view = |world: &WorldState| {
        let capital = world.region(CAPITAL).unwrap();
        visible_mounted_players(
            capital
                .project_view(viewer, &[], capital.effective_threats(viewer))
                .unwrap(),
        )
    };
    assert_eq!(current_view(&world), [viewer]);
    world
        .set_effective_threats(viewer, &[threat, threat])
        .unwrap();
    assert_eq!(current_view(&world), [viewer, threat]);

    world.despawn(threat).unwrap();
    let new_lifetime = spawn(&mut world, 2, far_x);
    assert_eq!(new_lifetime.id, threat.id);
    assert_ne!(new_lifetime.generation, threat.generation);
    assert_eq!(
        world.set_effective_threats(viewer, &[threat]),
        Err(WorldError::StaleEntity)
    );
    assert_eq!(current_view(&world), [viewer]);
}

#[test]
fn c004_rng_and_c013_authored_creature_lifetimes_are_explicit() {
    let a = world();
    let mut b = world();
    assert_eq!(
        a.region(forest()).unwrap().rng_state(),
        b.region(forest()).unwrap().rng_state()
    );
    let mut replay = SimulationRng::new(0);
    assert_eq!(replay.next_u64(), 0xe220_a839_7b1d_cdaf);
    assert_eq!(replay.next_u64(), 0x6e78_9e6a_a1b9_65f4);

    assert_eq!(a.regions().count(), 2);
    let region = b.region(forest()).unwrap();
    let first = region.creature_handle().unwrap();
    let life = region.creature_lifetime(first).unwrap();
    assert_eq!(
        region.entity_view(first).unwrap().content.kind,
        DefinitionKind::Creature
    );
    b.despawn(first).unwrap();
    let second = b.spawn_creature().unwrap();
    let second_life = b
        .region(forest())
        .unwrap()
        .creature_lifetime(second)
        .unwrap();
    assert_eq!(life.region_run, second_life.region_run);
    assert_eq!(life.ordinal.checked_next(), Some(second_life.ordinal));
    assert_ne!(first, second);
}

#[test]
fn c015_i03_checkpoint_confirmation_requires_current_character_and_revision() {
    let mut world = world();
    let initial = CharacterRevision::FIRST;
    let next = initial.checked_next().unwrap();
    let character = CharacterId::FIRST;
    let other = CharacterId::new(2).unwrap();
    let start = Position::new(0, 0);
    let handle = world
        .spawn_character(CAPITAL, character, initial, start)
        .unwrap();

    assert_eq!(
        world.confirm_checkpoint(handle, other, initial, next),
        Err(WorldError::StaleEntity)
    );
    assert_eq!(
        world.confirm_checkpoint(handle, character, initial, next.checked_next().unwrap()),
        Err(WorldError::StaleRevision)
    );
    world
        .confirm_checkpoint(handle, character, initial, next)
        .unwrap();
    assert_eq!(
        world.confirm_checkpoint(handle, character, initial, next),
        Err(WorldError::StaleRevision)
    );
    assert_eq!(
        world.region(CAPITAL).unwrap().character_revision(handle),
        Ok(next)
    );

    world.despawn(handle).unwrap();
    let replacement = world
        .spawn_character(CAPITAL, other, initial, start)
        .unwrap();
    assert_eq!(replacement.id, handle.id);
    assert_eq!(
        world.confirm_checkpoint(handle, character, next, next.checked_next().unwrap()),
        Err(WorldError::StaleEntity)
    );
    assert_eq!(
        world
            .region(CAPITAL)
            .unwrap()
            .character_revision(replacement),
        Ok(initial)
    );
}

#[test]
fn c018_i02_rehydration_replaces_only_the_detached_location_lifetime() {
    let mut world = world();
    let character = CharacterId::FIRST;
    let initial = CharacterRevision::FIRST;
    let confirmed = initial.checked_next().unwrap();
    let handle = world
        .spawn_character(CAPITAL, character, initial, Position::new(0, 0))
        .unwrap();
    let old_control = world.attach_control(handle).unwrap();
    let durable_pose = Position::new(150, 0);
    assert_eq!(
        world.rehydrate_character(handle, character, confirmed, durable_pose),
        Err(WorldError::StaleLease)
    );
    world
        .confirm_checkpoint(handle, character, initial, confirmed)
        .unwrap();
    world.detach_control(old_control).unwrap();
    assert_eq!(
        world.rehydrate_character(handle, character, initial, durable_pose),
        Err(WorldError::StaleRevision)
    );

    let recovered = world
        .rehydrate_character(handle, character, confirmed, durable_pose)
        .unwrap();
    assert_eq!(handle.id, recovered.id);
    assert_ne!(handle.generation, recovered.generation);
    let region = world.region(CAPITAL).unwrap();
    assert_eq!(region.entity_count(), 1 + FARMER_IDS.len());
    assert_eq!(region.character_revision(recovered), Ok(confirmed));
    assert_eq!(
        region.entity_view(recovered).unwrap().pose.position,
        durable_pose
    );
    assert_eq!(
        world.enqueue_movement(old_control, ClientSeq::FIRST, direction(1, 0)),
        Err(WorldError::StaleEntity)
    );
    let new_control = world.attach_control(recovered).unwrap();
    assert_eq!(
        old_control.binding().character(),
        new_control.binding().character()
    );
    assert!(old_control.binding().generation() < new_control.binding().generation());
}

#[test]
fn c017_i01_i07_authoritative_passage_keeps_one_owner_and_the_connection_generation() {
    let mut world = world();
    let character = CharacterId::FIRST;
    let revision = CharacterRevision::FIRST;
    let capital = world.region(CAPITAL).unwrap().definition();
    let trigger = capital.passages()[0].trigger();
    let start = Position::new(trigger.min().x_cm - 1, 0);
    let source = world
        .spawn_character(CAPITAL, character, revision, start)
        .unwrap();
    let lease = world.attach_control(source).unwrap();
    world
        .enqueue_movement(lease, ClientSeq::FIRST, direction(1, 0))
        .unwrap();
    let step = world.step(CAPITAL, Tick::new(1)).unwrap();
    assert_eq!(step.passage_entries.len(), 1);
    let passage = step.passage_entries[0];
    let destination = world.passage_destination(passage).unwrap();
    assert_eq!(destination.region, forest());
    let reserved = world
        .reserve_character(destination.region, character)
        .unwrap();
    world.fence_passage(passage).unwrap();
    assert_eq!(
        world.region(CAPITAL).unwrap().character_handle(character),
        Some(source)
    );
    assert_eq!(
        world.region(forest()).unwrap().character_handle(character),
        None
    );
    assert_eq!(
        world.region(forest()).unwrap().reserved_character_count(),
        1
    );

    assert_eq!(
        world.enqueue_movement(lease, ClientSeq::new(2).unwrap(), direction(1, 0)),
        Err(WorldError::TransferPending)
    );
    let frozen = world
        .region(CAPITAL)
        .unwrap()
        .entity_view(source)
        .unwrap()
        .pose;
    assert!(
        world
            .step(CAPITAL, Tick::new(2))
            .unwrap()
            .passage_entries
            .is_empty()
    );
    assert_eq!(
        world
            .region(CAPITAL)
            .unwrap()
            .entity_view(source)
            .unwrap()
            .pose,
        frozen
    );
    let (arrived, rebound) = world
        .move_reserved_character(
            source,
            reserved,
            revision.checked_next().unwrap(),
            destination.position,
        )
        .unwrap();
    let rebound = rebound.unwrap();
    assert_eq!(rebound.binding(), lease.binding());
    assert_eq!(rebound.entity(), arrived);
    assert_eq!(
        world.region(CAPITAL).unwrap().character_handle(character),
        None
    );
    assert_eq!(
        world.region(forest()).unwrap().character_handle(character),
        Some(arrived)
    );
    assert_eq!(
        world.region(forest()).unwrap().reserved_character_count(),
        0
    );
    assert_eq!(world.detach_control(lease), Err(WorldError::StaleEntity));
    world
        .enqueue_movement(rebound, ClientSeq::new(2).unwrap(), direction(1, 0))
        .unwrap();
}
