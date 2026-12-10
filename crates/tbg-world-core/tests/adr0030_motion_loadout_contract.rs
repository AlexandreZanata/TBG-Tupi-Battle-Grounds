//! ADR-0030 & MOTION08-12 contract tests: Space Blocking collision matrix,
//! deterministic Sweep-and-Slide separation, chokepoint anti-blocking,
//! multi-ring occupied-body dismount landing, Hunter's Bag weapon switching
//! with monotonic `action_seq`, and Casa da Montaria mount swapping.

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::contact::separation;
use tbg_world_core::content::{Catalog, ContactMode, DefinitionKind};
use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, BODY_MARGIN_CM, BodyCollider, CharacterId,
    CharacterRevision, ClientSeq, CollisionCategory, CombatAction, ControlLease, Direction,
    EntityAction, EntityHandle, EntityLife, LoadoutCommand, Position, RegionId, RideCommand, Tick,
    WorldState, clear_of_bodies, point_clear_of_bodies,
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
    regions::world(catalog, 1, 0x5442_4730)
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

/// MOTION09 "never overlap": footprint circles in legacy mode; under ADR-0044 Dynamic Body
/// Contact the contact volumes, within the solver's 2 cm residual.
fn apart(catalog: &Catalog, world: &WorldState, a: EntityHandle, b: EntityHandle) -> bool {
    let region = world.region(CAPITAL).unwrap();
    let (a, b) = (
        region.entity_view(a).unwrap(),
        region.entity_view(b).unwrap(),
    );
    let physics = catalog
        .physics()
        .filter(|physics| physics.contact().mode == ContactMode::Dynamic);
    if let Some(physics) = physics {
        let volume = |view: &tbg_world_core::EntityView<'_>| {
            physics
                .profile(view.content.key)
                .unwrap()
                .body
                .placed(view.pose.position, view.pose.facing)
        };
        return separation(&volume(&a), &volume(&b)).gap_cm >= -2;
    }
    let extent = i64::from(catalog.mount().footprint_half_extent_cm());
    let min_sep = extent * 2 + i64::from(BODY_MARGIN_CM);
    let dx = i64::from(a.pose.position.x_cm) - i64::from(b.pose.position.x_cm);
    let dz = i64::from(a.pose.position.z_cm) - i64::from(b.pose.position.z_cm);
    dx * dx + dz * dz >= min_sep * min_sep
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
        assert!(
            apart(&catalog, &world, a, b),
            "tick {tick}: players penetrated! a={:?}, b={:?}",
            pos(&world, a),
            pos(&world, b)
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
        assert!(
            apart(&catalog, &world, a, b),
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
fn outpost_vault_requires_the_live_owner_in_reach_and_enforces_carriage() {
    let catalog = catalog();
    let mut world = world(&catalog);
    let place = catalog
        .ordered_regions()
        .iter()
        .find(|r| r.key() == "capital")
        .unwrap()
        .map_places()
        .iter()
        .find(|p| p.id == "outpost-vault")
        .unwrap();
    let (near, old) = spawn_actor(&mut world, CAPITAL, 410, place.position());
    let live = world.attach_control(near).unwrap();
    let (_, distant) = spawn_actor(&mut world, CAPITAL, 411, Position::new(0, 0));
    let region = world.region(CAPITAL).unwrap();
    assert!(region.vault_in_reach(live));
    assert!(!region.vault_in_reach(old));
    assert!(!region.vault_in_reach(distant));
    assert!(world.set_carried_weapons(near, 7).is_err());
    world.set_carried_weapons(near, 1 << 5).unwrap();
    world
        .enqueue_loadout(
            live,
            ClientSeq::new(1).unwrap(),
            LoadoutCommand::SelectWeapon(0),
        )
        .unwrap();
    world.step(CAPITAL, Tick::new(1)).unwrap();
    assert_eq!(
        world
            .region(CAPITAL)
            .unwrap()
            .entity_view(near)
            .unwrap()
            .weapon_id,
        5
    );
    world.set_carried_weapons(near, 0).unwrap();
    assert_eq!(
        world
            .region(CAPITAL)
            .unwrap()
            .entity_view(near)
            .unwrap()
            .weapon_id,
        tbg_world_core::NO_WEAPON
    );
}

#[test]
fn c016_field_vaults_require_a_live_lease_in_reach_of_the_authored_counter() {
    let catalog = catalog();
    let mut world = world(&catalog);
    let sites = [
        ("outer-forest", "forest_sawmill"),
        ("river-basin", "basalt_quarry"),
        ("ancient-highlands", "highland_mine"),
        ("trail-forest-3", "cipo_field_post"),
    ];
    for (index, (sector, counter)) in sites.into_iter().enumerate() {
        let definition = catalog.region(sector).unwrap();
        let region_id = catalog.region_id(sector).unwrap();
        let service = definition
            .settlement_services()
            .iter()
            .find(|service| service.id == counter)
            .unwrap();
        let place = definition.settlement_place(service).unwrap();
        let character = 610 + index as u64 * 2;
        let (near, stale) = spawn_actor(&mut world, region_id, character, place.position());
        let live = world.attach_control(near).unwrap();
        let (_, distant) = spawn_actor(
            &mut world,
            region_id,
            character + 1,
            definition.default_spawn_position(),
        );
        let region = world.region(region_id).unwrap();
        assert!(region.vault_in_reach(live), "{sector}");
        assert!(!region.vault_in_reach(stale), "{sector}");
        assert!(!region.vault_in_reach(distant), "{sector}");
    }
}

#[test]
fn adr0030_hunter_bag_weapon_switching_updates_ballistics_and_monotonic_action_seq() {
    for slot in 2..=5 {
        let catalog = catalog();
        let mut world = world(&catalog);
        let beginners = catalog.region_id("beginners-city").unwrap();
        let (observer, _) = spawn_actor(&mut world, beginners, 30, Position::new(-550, 2275));
        world.step(beginners, Tick::new(1)).unwrap();

        // Find a live capybara in the Beginners' City starter pen visible from the player's spot.
        let farm_target = world
            .region(beginners)
            .unwrap()
            .project_view(observer, &[], &[])
            .unwrap()
            .into_iter()
            .find(|v| v.content.key == "capybara-juvenile" && v.life == EntityLife::Live)
            .map(|v| v.handle)
            .expect("beginners-city starter pen spawns capybara");
        let p = world
            .region(beginners)
            .unwrap()
            .entity_view(farm_target)
            .unwrap()
            .pose
            .position;
        let (player, lease) = spawn_actor(
            &mut world,
            beginners,
            31,
            Position::new(p.x_cm - 260, p.z_cm),
        );

        world
            .set_carried_weapons(player, (1 << 1) | (1 << slot))
            .unwrap();

        // 1. Switch to Bacamarte de Silex (weapon_id = 1) -> accepted.
        world
            .enqueue_loadout(
                lease,
                ClientSeq::new(1).unwrap(),
                LoadoutCommand::SelectWeapon(1),
            )
            .unwrap();
        world.step(beginners, Tick::new(2)).unwrap();
        let self_view = world
            .region(beginners)
            .unwrap()
            .entity_view(player)
            .unwrap();
        assert_eq!(self_view.weapon_id, 1, "Bacamarte de Silex equipped");
        assert_eq!(self_view.action_seq, 0);

        // 2. Switch to Carabina de Explorador (weapon_id = 2, range 16.5 m, damage 11) and fire!
        world
            .enqueue_loadout(
                lease,
                ClientSeq::new(2).unwrap(),
                LoadoutCommand::SelectWeapon(slot),
            )
            .unwrap();
        world.step(beginners, Tick::new(3)).unwrap();

        let before_hp = world
            .region(beginners)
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
            .step_with_combat(beginners, Tick::new(4), &[shot], &mut |_| false)
            .unwrap();
        let region = world.region(beginners).unwrap();
        let self_after = region.entity_view(player).unwrap();
        let target_after = region.entity_view(farm_target).unwrap();

        assert_eq!(self_after.weapon_id, slot);
        assert_eq!(
            self_after.action_seq, 1,
            "shooting must increment monotonic action_seq for zero-duplication VFX sync"
        );
        let carbine_dmg = catalog.mount().weapon_by_id(slot).unwrap().damage_hp();
        assert_eq!(
            before_hp.saturating_sub(target_after.hp),
            carbine_dmg.min(before_hp),
            "Slot {slot} deals its authoritative damage ({carbine_dmg})"
        );
    }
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

    // Inside Casa da Montaria yard -> only the granted coat of each species can be selected.
    let yard_spot = Position::new(
        (stable_zone.min().x_cm + stable_zone.max().x_cm) / 2,
        (stable_zone.min().z_cm + stable_zone.max().z_cm) / 2,
    );
    let reservation = world
        .reserve_character(CAPITAL, CharacterId::new(41).unwrap())
        .unwrap();
    let inside = world
        .spawn_reserved_with_mounts(
            reservation,
            CharacterRevision::FIRST,
            yard_spot,
            0,
            &[
                ("carnotaurus-forest".into(), 0),
                ("ankylosaurus-moss".into(), 0),
            ],
        )
        .unwrap();
    let lease_inside = world.attach_control(inside).unwrap();

    let choices = [
        ("carnotaurus-forest", "carnotaurus-forest"),
        ("carnotaurus-crimson", "carnotaurus-forest"),
        ("ankylosaurus-moss", "ankylosaurus-moss"),
        ("ankylosaurus-ember", "ankylosaurus-moss"),
        ("starter-mount", "starter-mount"),
    ];
    for (idx, (mount_key, expected)) in choices.iter().enumerate() {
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
            view.content.key, *expected,
            "Casa da Montaria swap to {mount_key} must apply"
        );
    }
}

#[test]
fn adr0030_mounted_dual_attack_fires_melee_and_ranged_with_independent_cooldowns() {
    let catalog = catalog();
    let mut world = world(&catalog);
    let melee = catalog.attack().tuning();
    let weapon = catalog.mount().weapon();

    // Spawn at capybara-meadow in outer-forest where adult capybaras have >18 HP so both hits register cleanly.
    let forest_region = catalog.region("outer-forest").unwrap();
    let meadow = forest_region.spawn_pad_position("capybara-meadow").unwrap();
    let (player, lease) = spawn_actor(&mut world, FOREST, 50, meadow);
    world.step(FOREST, Tick::new(1)).unwrap();
    let min_hp = melee.damage_hp + weapon.damage_hp() + 1;
    let (target, t_pos, hp_before) = world
        .region(FOREST)
        .unwrap()
        .project_view(player, &[], &[])
        .unwrap()
        .into_iter()
        .find(|v| v.handle != player && v.life == EntityLife::Live && v.hp >= min_hp)
        .map(|v| (v.handle, v.pose.position, v.hp))
        .expect("outer-forest meadow spawns an adult capybara with >18 HP");

    let mount_extent = catalog.mount().footprint_half_extent_cm();
    let close_pos = [
        Position::new(t_pos.x_cm - 80, t_pos.z_cm),
        Position::new(t_pos.x_cm + 80, t_pos.z_cm),
        Position::new(t_pos.x_cm, t_pos.z_cm - 80),
        Position::new(t_pos.x_cm, t_pos.z_cm + 80),
    ]
    .into_iter()
    .find(|&p| forest_region.is_walkable(p, mount_extent))
    .expect("walkable close position beside capybara");
    let (melee_player, melee_lease) = spawn_actor(&mut world, FOREST, 51, close_pos);
    world.step(FOREST, Tick::new(2)).unwrap();

    // 1. Mounted in melee reach with both cooldowns ready -> DualAttack applies melee + weapon damage!
    let shot = CombatAction {
        candidate: AttackCandidate {
            lease: melee_lease,
            target,
            seq: ClientSeq::new(1).unwrap(),
        },
        kind: AttackKind::Ranged,
    };
    let res = world
        .step_with_combat(FOREST, Tick::new(3), &[shot], &mut |_| false)
        .unwrap();
    assert_eq!(res.attack_results[0].outcome, AttackOutcome::Applied);

    let region = world.region(FOREST).unwrap();
    let self_view = region.entity_view(melee_player).unwrap();
    let target_after = region.entity_view(target).unwrap();
    assert_eq!(self_view.action, EntityAction::DualAttack);
    assert_eq!(
        hp_before.saturating_sub(target_after.hp),
        melee.damage_hp + weapon.damage_hp(),
        "mounted attack in melee reach must deal dinosaur bite + weapon shot damage together"
    );

    // 2. While weapon is on cooldown, once melee recovers inside melee reach, mount still bites cleanly!
    let next_melee_tick = 3 + u64::from(melee.cooldown_ticks);
    for t in 4..next_melee_tick {
        world.step(FOREST, Tick::new(t)).unwrap();
    }
    let hp_mid = world
        .region(FOREST)
        .unwrap()
        .entity_view(target)
        .unwrap()
        .hp;
    assert!(
        weapon.cooldown_ticks() > melee.cooldown_ticks && hp_mid > 0,
        "adult capybara must survive DualAttack so independent melee cooldown is exercised"
    );
    let follow_up = CombatAction {
        candidate: AttackCandidate {
            lease: melee_lease,
            target,
            seq: ClientSeq::new(2).unwrap(),
        },
        kind: AttackKind::Ranged,
    };
    let step_melee = world
        .step_with_combat(
            FOREST,
            Tick::new(next_melee_tick),
            &[follow_up],
            &mut |_| false,
        )
        .unwrap();
    assert_eq!(step_melee.attack_results[0].outcome, AttackOutcome::Applied);
    assert_eq!(
        world
            .region(FOREST)
            .unwrap()
            .entity_view(melee_player)
            .unwrap()
            .action,
        EntityAction::Strike
    );

    // 3. Explicit rider dismount on another actor does NOT trigger DualAttack when on foot.
    let dismount_tick = next_melee_tick + 1;
    world
        .enqueue_ride(lease, ClientSeq::new(1).unwrap(), RideCommand::Dismount)
        .unwrap();
    for t in
        dismount_tick..(dismount_tick + u64::from(catalog.mount().rider().dismount_ticks()) + 2)
    {
        world.step(FOREST, Tick::new(t)).unwrap();
    }
    let on_foot_tick = dismount_tick + u64::from(catalog.mount().rider().dismount_ticks()) + 2;
    let max_d2 = i64::from(weapon.range_cm()) * i64::from(weapon.range_cm());
    let me = world
        .region(FOREST)
        .unwrap()
        .entity_view(player)
        .unwrap()
        .pose
        .position;
    let foot_target = world
        .region(FOREST)
        .unwrap()
        .project_view(player, &[], &[])
        .unwrap()
        .into_iter()
        .filter(|v| {
            v.handle != player
                && v.handle != melee_player
                && v.life == EntityLife::Live
                && v.content.key == "capybara"
        })
        .filter_map(|v| {
            let dx = i64::from(v.pose.position.x_cm) - i64::from(me.x_cm);
            let dz = i64::from(v.pose.position.z_cm) - i64::from(me.z_cm);
            let d2 = dx * dx + dz * dz;
            (d2 < max_d2).then_some((d2, v.handle))
        })
        .min_by_key(|&(d2, _)| d2)
        .map(|(_, h)| h)
        .expect("live capybara in range for dismounted shot check");
    let foot_shot = CombatAction {
        candidate: AttackCandidate {
            lease,
            target: foot_target,
            seq: ClientSeq::new(2).unwrap(),
        },
        kind: AttackKind::Ranged,
    };
    let res_foot = world
        .step_with_combat(FOREST, Tick::new(on_foot_tick), &[foot_shot], &mut |_| {
            false
        })
        .unwrap();
    assert_eq!(res_foot.attack_results[0].outcome, AttackOutcome::Applied);
    assert_eq!(
        world
            .region(FOREST)
            .unwrap()
            .entity_view(player)
            .unwrap()
            .action,
        EntityAction::Shoot,
        "on foot must only fire ranged weapon (never DualAttack)"
    );
}
