//! ADR-0030 & MOTION08-12 contract tests: Space Blocking collision matrix,
//! deterministic Sweep-and-Slide separation, chokepoint anti-blocking,
//! multi-ring occupied-body dismount landing, Hunter's Bag weapon switching
//! with monotonic `action_seq`, and Casa da Montaria mount swapping.

use tbg_world_core::content::{Catalog, ContentFile, DefinitionKind};
use tbg_world_core::{
    AttackCandidate, AttackKind, BODY_MARGIN_CM, BodyCollider, CharacterId, CharacterRevision,
    ClientSeq, CollisionCategory, CombatAction, ControlLease, Direction, EntityHandle, EntityLife,
    LoadoutCommand, Position, RegionActivation, RegionId, RegionRunId, RideCommand, Tick, WorldId,
    WorldState, clear_of_bodies, point_clear_of_bodies,
};

const CAPITAL: RegionId = RegionId::FIRST;
const FOREST: RegionId = match RegionId::new(2) {
    Some(id) => id,
    None => unreachable!(),
};

fn catalog() -> Catalog {
    Catalog::load(
        include_bytes!("../../../content/catalog.json"),
        &[
            ContentFile {
                path: "attacks/contact-strike.json",
                bytes: include_bytes!("../../../content/attacks/contact-strike.json"),
            },
            ContentFile {
                path: "creatures/forest-creature.json",
                bytes: include_bytes!("../../../content/creatures/forest-creature.json"),
            },
            ContentFile {
                path: "mounts/starter-mount.json",
                bytes: include_bytes!("../../../content/mounts/starter-mount.json"),
            },
            ContentFile {
                path: "regions/capital.json",
                bytes: include_bytes!("../../../content/regions/capital.json"),
            },
            ContentFile {
                path: "regions/outer-forest.json",
                bytes: include_bytes!("../../../content/regions/outer-forest.json"),
            },
            ContentFile {
                path: "rewards/forest-encounter-reward.json",
                bytes: include_bytes!("../../../content/rewards/forest-encounter-reward.json"),
            },
        ],
    )
    .expect("checked catalog loads")
}

fn world(catalog: &Catalog) -> WorldState {
    WorldState::new(
        WorldId::FIRST,
        catalog,
        [
            RegionActivation {
                region: CAPITAL,
                catalog_key: "capital",
                run: RegionRunId::new(1).unwrap(),
            },
            RegionActivation {
                region: FOREST,
                catalog_key: "outer-forest",
                run: RegionRunId::new(2).unwrap(),
            },
        ],
        0x5442_4730,
    )
    .expect("world activates")
}

fn spawn_actor(
    world: &mut WorldState,
    region: RegionId,
    char_id: u64,
    at: Position,
) -> (EntityHandle, ControlLease) {
    let cid = CharacterId::new(char_id).unwrap();
    let actor = world
        .spawn_character(region, cid, CharacterRevision::FIRST, at)
        .expect("character spawns");
    let lease = world.attach_control(actor).expect("lease attaches");
    (actor, lease)
}

fn pos(world: &WorldState, handle: EntityHandle) -> Position {
    world
        .region(CAPITAL)
        .unwrap()
        .entity_view(handle)
        .unwrap()
        .pose
        .position
}

#[test]
fn motion08_collision_matrix_blocks_living_bodies_and_ignores_decorative() {
    use CollisionCategory::*;
    let solid_categories = [
        MountedPlayer,
        OnFootPlayer,
        ParkedMount,
        FarmCreature,
        HostileCreature,
    ];
    for a in solid_categories {
        assert!(a.blocks(StaticObstacle), "{a:?} must block StaticObstacle");
        assert!(
            !a.blocks(DecorativeEntity),
            "{a:?} ignores DecorativeEntity"
        );
        assert!(!DecorativeEntity.blocks(a), "DecorativeEntity never blocks");
        for b in solid_categories {
            assert!(a.blocks(b), "{a:?} must block {b:?}");
        }
    }
    let blocker = BodyCollider {
        center: Position::new(100, 0),
        radius_cm: 40,
        category: MountedPlayer,
    };
    assert!(!point_clear_of_bodies(
        Position::new(180, 0),
        40,
        OnFootPlayer,
        &[blocker]
    ));
    assert!(point_clear_of_bodies(
        Position::new(100 + 40 + 40 + BODY_MARGIN_CM, 0),
        40,
        OnFootPlayer,
        &[blocker]
    ));
    assert!(clear_of_bodies(
        Position::new(120, 0),
        Position::new(135, 0),
        40,
        MountedPlayer,
        &[blocker],
        false,
    ));
}

#[test]
fn motion09_two_mounted_players_never_overlap_and_slide_tangentially() {
    let catalog = catalog();
    let mut world = world(&catalog);
    // Open stretch south of plaza, away from spawn pads, obstacles, and farm.
    let (a, lease_a) = spawn_actor(&mut world, CAPITAL, 1, Position::new(-180, 1200));
    let (b, lease_b) = spawn_actor(&mut world, CAPITAL, 2, Position::new(180, 1200));
    let extent = i64::from(catalog.mount().footprint_half_extent_cm());
    let min_sep = extent * 2 + i64::from(BODY_MARGIN_CM);

    // Walk head-on toward each other for 35 ticks.
    for tick in 1..=35_u64 {
        let seq = ClientSeq::new(tick).unwrap();
        world
            .enqueue_movement(lease_a, seq, Direction::new(1, 0).unwrap())
            .unwrap();
        world
            .enqueue_movement(lease_b, seq, Direction::new(-1, 0).unwrap())
            .unwrap();
        world.step(CAPITAL, Tick::new(tick)).unwrap();

        let pos_a = pos(&world, a);
        let pos_b = pos(&world, b);
        let dx = i64::from(pos_a.x_cm) - i64::from(pos_b.x_cm);
        let dz = i64::from(pos_a.z_cm) - i64::from(pos_b.z_cm);
        assert!(
            dx * dx + dz * dz >= min_sep * min_sep,
            "tick {tick}: players penetrated! a={pos_a:?}, b={pos_b:?}, dist_sq={} < {}",
            dx * dx + dz * dz,
            min_sep * min_sep
        );
    }

    // Now player A pushes diagonally (+X, +Z) against stationary player B:
    // Sweep-and-Slide must allow smooth tangential +Z progress without overlapping!
    let start_z = pos(&world, a).z_cm;
    for tick in 36..=55_u64 {
        let seq = ClientSeq::new(tick).unwrap();
        world
            .enqueue_movement(lease_a, seq, Direction::new(1, 1).unwrap())
            .unwrap();
        world.step(CAPITAL, Tick::new(tick)).unwrap();
        let pos_a = pos(&world, a);
        let pos_b = pos(&world, b);
        let dx = i64::from(pos_a.x_cm) - i64::from(pos_b.x_cm);
        let dz = i64::from(pos_a.z_cm) - i64::from(pos_b.z_cm);
        assert!(
            dx * dx + dz * dz >= min_sep * min_sep,
            "tick {tick}: diagonal slide overlapped!"
        );
    }
    let end_z = pos(&world, a).z_cm;
    assert!(
        end_z > start_z + 100,
        "tangential slide must progress smoothly along Z ({start_z} -> {end_z})"
    );
}

#[test]
fn motion09_chokepoint_anti_blocking_never_deadlocks_on_spawn_pad() {
    let catalog = catalog();
    let mut world = world(&catalog);
    let pad = catalog.region("capital").unwrap().default_spawn_position();
    let (a, lease_a) = spawn_actor(&mut world, CAPITAL, 10, pad);
    let (b, _) = spawn_actor(&mut world, CAPITAL, 11, pad);

    // Player A can walk straight off the shared arrival pad without deadlocking on B.
    for tick in 1..=15_u64 {
        world
            .enqueue_movement(
                lease_a,
                ClientSeq::new(tick).unwrap(),
                Direction::new(0, 1).unwrap(),
            )
            .unwrap();
        world.step(CAPITAL, Tick::new(tick)).unwrap();
    }
    let pos_a = pos(&world, a);
    let pos_b = pos(&world, b);
    assert!(
        pos_a.z_cm > pos_b.z_cm + 150,
        "spawn pad anti-blocking must let player A walk freely off overlapping spawn ({pos_a:?} vs {pos_b:?})"
    );
}

#[test]
fn motion10_dismount_uses_alternate_ring_slot_when_left_side_is_occupied() {
    let catalog = catalog();
    let mut world = world(&catalog);
    // Rider faces South (+Z by default), so default left-side dismount is +X (`+100 cm`).
    // Place another mounted player right at `(+100, 1400)` to occupy the left dismount slot!
    let center = Position::new(0, 1400);
    let (rider, lease_rider) = spawn_actor(&mut world, CAPITAL, 20, center);
    let (blocker, _) = spawn_actor(&mut world, CAPITAL, 21, Position::new(100, 1400));

    world
        .enqueue_ride(
            lease_rider,
            ClientSeq::new(1).unwrap(),
            RideCommand::Dismount,
        )
        .unwrap();
    let dismount_ticks = u64::from(catalog.mount().rider().dismount_ticks()) + 2;
    for tick in 1..=dismount_ticks {
        world.step(CAPITAL, Tick::new(tick)).unwrap();
    }

    let rider_pos = pos(&world, rider);
    let blocker_pos = pos(&world, blocker);
    let rider_r = i64::from(catalog.mount().rider().footprint_half_extent_cm());
    let blocker_r = i64::from(catalog.mount().footprint_half_extent_cm());
    let min_sep = rider_r + blocker_r + i64::from(BODY_MARGIN_CM);

    let dx = i64::from(rider_pos.x_cm) - i64::from(blocker_pos.x_cm);
    let dz = i64::from(rider_pos.z_cm) - i64::from(blocker_pos.z_cm);
    assert!(
        dx * dx + dz * dz >= min_sep * min_sep,
        "dismounted rider landed inside blocker! rider={rider_pos:?}, blocker={blocker_pos:?}"
    );
    assert_ne!(
        rider_pos, center,
        "rider must dismount onto an alternate clear ring slot beside the parked mount"
    );
}

#[test]
fn adr0030_hunter_bag_weapon_switching_updates_ballistics_and_monotonic_action_seq() {
    let catalog = catalog();
    let mut world = world(&catalog);
    let (player, lease) = spawn_actor(&mut world, CAPITAL, 30, Position::new(-1400, 2275));
    world.step(CAPITAL, Tick::new(1)).unwrap();

    // Find a live capybara in the starter farm visible from the player's spot.
    let farm_target = world
        .region(CAPITAL)
        .unwrap()
        .project_view(player, &[], &[])
        .unwrap()
        .into_iter()
        .find(|v| v.handle != player && v.life == EntityLife::Live)
        .map(|v| v.handle)
        .expect("capital starter farm spawns capybara");

    // 1. Switch to Bacamarte de Silex (weapon_id = 1) -> accepted.
    world
        .enqueue_loadout(
            lease,
            ClientSeq::new(1).unwrap(),
            LoadoutCommand::SelectWeapon(1),
        )
        .unwrap();
    world.step(CAPITAL, Tick::new(2)).unwrap();
    let self_view = world.region(CAPITAL).unwrap().entity_view(player).unwrap();
    assert_eq!(self_view.weapon_id, 1, "Bacamarte de Silex equipped");
    assert_eq!(self_view.action_seq, 0);

    // 2. Switch to Carabina de Explorador (weapon_id = 2, range 16.5 m, damage 11) and fire!
    world
        .enqueue_loadout(
            lease,
            ClientSeq::new(2).unwrap(),
            LoadoutCommand::SelectWeapon(2),
        )
        .unwrap();
    world.step(CAPITAL, Tick::new(3)).unwrap();

    let before_hp = world
        .region(CAPITAL)
        .unwrap()
        .entity_view(farm_target)
        .unwrap()
        .hp;

    let shot = CombatAction {
        candidate: AttackCandidate {
            lease,
            target: farm_target,
            seq: ClientSeq::new(3).unwrap(),
        },
        kind: AttackKind::Ranged,
    };
    world
        .step_with_combat(CAPITAL, Tick::new(4), &[shot], &mut |_| false)
        .unwrap();
    let region = world.region(CAPITAL).unwrap();
    let self_after = region.entity_view(player).unwrap();
    let target_after = region.entity_view(farm_target).unwrap();

    assert_eq!(self_after.weapon_id, 2);
    assert_eq!(
        self_after.action_seq, 1,
        "shooting must increment monotonic action_seq for zero-duplication VFX sync"
    );
    let carbine_dmg = catalog.mount().weapon_by_id(2).unwrap().damage_hp();
    assert_eq!(
        before_hp.saturating_sub(target_after.hp),
        carbine_dmg,
        "Carabina de Explorador deals its authoritative damage ({carbine_dmg})"
    );
}

#[test]
fn adr0030_casa_da_montaria_swaps_all_seven_mounts_and_rejects_outside_stable_yard() {
    let catalog = catalog();
    let mut world = world(&catalog);
    let stable_zone = catalog
        .region("capital")
        .unwrap()
        .stable()
        .expect("capital declares Casa da Montaria stable zone");

    // Outside stable yard -> SelectMount rejected (mount remains starter-mount).
    let (outside, lease_outside) = spawn_actor(&mut world, CAPITAL, 40, Position::new(0, 0));
    world
        .enqueue_loadout(
            lease_outside,
            ClientSeq::new(1).unwrap(),
            LoadoutCommand::SelectMount("carnotaurus-crimson".to_owned()),
        )
        .unwrap();
    world.step(CAPITAL, Tick::new(1)).unwrap();
    let outside_view = world.region(CAPITAL).unwrap().entity_view(outside).unwrap();
    assert_eq!(
        outside_view.content.key, "starter-mount",
        "SelectMount outside Casa da Montaria yard must be rejected"
    );

    // Inside Casa da Montaria yard -> every one of the 7 playable mounts swaps authoritatively!
    let yard_spot = Position::new(
        (stable_zone.min().x_cm + stable_zone.max().x_cm) / 2,
        (stable_zone.min().z_cm + stable_zone.max().z_cm) / 2,
    );
    let (inside, lease_inside) = spawn_actor(&mut world, CAPITAL, 41, yard_spot);

    let all_seven = [
        "carnotaurus-forest",
        "carnotaurus-crimson",
        "carnotaurus-obsidian",
        "ankylosaurus-moss",
        "ankylosaurus-iron",
        "ankylosaurus-ember",
        "starter-mount",
    ];
    for (idx, mount_key) in all_seven.iter().enumerate() {
        let tick = 2 + idx as u64;
        world
            .enqueue_loadout(
                lease_inside,
                ClientSeq::new(idx as u64 + 1).unwrap(),
                LoadoutCommand::SelectMount((*mount_key).to_owned()),
            )
            .unwrap();
        world.step(CAPITAL, Tick::new(tick)).unwrap();
        let view = world.region(CAPITAL).unwrap().entity_view(inside).unwrap();
        assert_eq!(view.content.kind, DefinitionKind::Mount);
        assert_eq!(
            view.content.key, *mount_key,
            "Casa da Montaria swap to {mount_key} must apply"
        );
    }
}
