//! Authoritative flight, retaliation, territorial recovery and parallel gate approaches.

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, CharacterId, CharacterRevision, ClientSeq,
    CombatAction, ControlLease, EntityHandle, EntityLife, LoadoutCommand, Position, RegionId, Tick,
    WorldState, content::Catalog,
};

fn join(world: &mut WorldState, region: RegionId, id: u64, position: Position) -> ControlLease {
    let handle = world
        .spawn_character(
            region,
            CharacterId::new(id).unwrap(),
            CharacterRevision::FIRST,
            position,
        )
        .unwrap();
    world.attach_control(handle).unwrap()
}

fn attack(
    world: &mut WorldState,
    lease: ControlLease,
    target: EntityHandle,
    tick: u64,
) -> AttackOutcome {
    let action = CombatAction {
        candidate: AttackCandidate {
            lease,
            target,
            seq: ClientSeq::new(tick).unwrap(),
        },
        kind: AttackKind::Ranged,
    };
    world
        .step_with_combat(target.region, Tick::new(tick), &[action], &mut |_| true)
        .unwrap()
        .attack_results[0]
        .outcome
}

fn life(world: &WorldState, target: EntityHandle) -> EntityLife {
    world
        .region(target.region)
        .unwrap()
        .entity_view(target)
        .unwrap()
        .life
}

/// Select `target` as `lease`'s public aim at `tick`; returns the aim the world kept.
fn aim(
    world: &mut WorldState,
    lease: ControlLease,
    target: EntityHandle,
    tick: u64,
) -> Option<EntityHandle> {
    world
        .enqueue_loadout(
            lease,
            ClientSeq::new(tick).unwrap(),
            LoadoutCommand::Aim(Some(target)),
        )
        .unwrap();
    world.step(target.region, Tick::new(tick)).unwrap();
    world
        .region(target.region)
        .unwrap()
        .entity_view(lease.entity())
        .unwrap()
        .aim_target
}

fn wildlife(species: &str, pad: &str) -> (WorldState, ControlLease, EntityHandle, Position) {
    let catalog = Catalog::shipped().unwrap();
    let region = catalog.region_id("outer-forest").unwrap();
    let home = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position(pad)
        .unwrap();
    let mut world = regions::world(&catalog, 1, 11);
    let watcher = join(&mut world, region, 1, home);
    world.step(region, Tick::new(1)).unwrap();
    let target = world
        .region(region)
        .unwrap()
        .project_view(watcher.entity(), &[], &[])
        .unwrap()
        .into_iter()
        .filter(|row| row.content.key == species)
        .min_by_key(|row| row.pose.position.z_cm)
        .unwrap();
    let (handle, at) = (target.handle, target.pose.position);
    world.detach_control(watcher).unwrap();
    let lease = join(&mut world, region, 2, Position::new(at.x_cm, at.z_cm - 530));
    (world, lease, handle, at)
}

#[test]
fn passive_flight_keeps_distance_then_returns_and_recovers_without_a_reward() {
    let (mut world, attacker, target, start) = wildlife("capybara", "capybara-meadow");
    assert_eq!(
        attack(&mut world, attacker, target, 2),
        AttackOutcome::Applied
    );
    let shooter = world
        .region(target.region)
        .unwrap()
        .entity_view(attacker.entity())
        .unwrap()
        .pose
        .position;
    let distance = |at: Position| (at.x_cm - shooter.x_cm).pow(2) + (at.z_cm - shooter.z_cm).pow(2);
    let mut most = distance(start);
    for tick in 3..30 {
        world.step(target.region, Tick::new(tick)).unwrap();
        let row = world
            .region(target.region)
            .unwrap()
            .entity_view(target)
            .unwrap();
        most = most.max(distance(row.pose.position));
    }
    assert!(
        most > (530 + 150) * (530 + 150),
        "herd member fled from the actual shooter"
    );
    world.detach_control(attacker).unwrap();
    let mut retreated = false;
    let mut recovered = false;
    for tick in 30..330 {
        let update = world.step(target.region, Tick::new(tick)).unwrap();
        assert!(update.defeats.is_empty());
        let row = world
            .region(target.region)
            .unwrap()
            .entity_view(target)
            .unwrap();
        retreated |= row.life == EntityLife::Returning;
        if retreated && row.life == EntityLife::Live && row.hp == row.max_hp {
            assert!(
                (row.pose.position.x_cm - start.x_cm).abs() <= 120
                    && (row.pose.position.z_cm - start.z_cm).abs() <= 120
            );
            recovered = true;
            break;
        }
    }
    assert!(retreated && recovered);
    assert_eq!(
        world
            .region(target.region)
            .unwrap()
            .entity_view(attacker.entity())
            .unwrap()
            .experience,
        0
    );
}

/// ADR-0025 with C013-I04: a passive herd member walking home stays a target. It can be aimed
/// and shot again, which frightens it once more, so an Auto-Farm hunt never loses it.
#[test]
fn adr0025_passive_member_walking_home_can_be_aimed_and_struck_again() {
    let (mut world, attacker, target, start) = wildlife("capybara", "capybara-meadow");
    assert_eq!(
        attack(&mut world, attacker, target, 2),
        AttackOutcome::Applied
    );
    // A second explorer that never shot, so its aim is only its own selection, standing beside
    // the first one on open ground.
    let spotter = [-250, 250, -500, 500]
        .into_iter()
        .find_map(|dx| {
            let at = Position::new(start.x_cm + dx, start.z_cm - 530);
            world
                .spawn_character(
                    target.region,
                    CharacterId::new(3).unwrap(),
                    CharacterRevision::FIRST,
                    at,
                )
                .ok()
        })
        .map(|handle| world.attach_control(handle).unwrap())
        .expect("open ground beside the shooter");
    let mut tick = 3;
    while life(&world, target) != EntityLife::Returning {
        assert!(tick < 330, "the frightened capybara never turned home");
        world.step(target.region, Tick::new(tick)).unwrap();
        tick += 1;
    }
    assert_eq!(aim(&mut world, spotter, target, tick), Some(target));
    tick += 1;
    let mut struck = false;
    while life(&world, target) == EntityLife::Returning && tick < 400 {
        struck = attack(&mut world, attacker, target, tick) == AttackOutcome::Applied;
        tick += 1;
        if struck {
            break;
        }
    }
    assert!(struck, "a shot at the capybara on its way home was refused");
    assert_eq!(
        life(&world, target),
        EntityLife::Live,
        "the second shot frightens it again"
    );
}

#[test]
fn fleeing_animal_steers_around_a_live_mounted_bystander() {
    let (mut world, attacker, target, start) = wildlife("capybara", "capybara-meadow");
    let obstacle = Position::new(start.x_cm, start.z_cm + 175);
    let bystander = join(&mut world, target.region, 3, obstacle);
    assert_eq!(
        attack(&mut world, attacker, target, 2),
        AttackOutcome::Applied
    );
    let mut closest = i64::MAX;
    let mut lateral = 0;
    for t in 3..75 {
        world.step(target.region, Tick::new(t)).unwrap();
        let position = world
            .region(target.region)
            .unwrap()
            .entity_view(target)
            .unwrap()
            .pose
            .position;
        let dx = i64::from(position.x_cm - obstacle.x_cm);
        let dz = i64::from(position.z_cm - obstacle.z_cm);
        closest = closest.min(dx * dx + dz * dz);
        lateral = lateral.max((position.x_cm - start.x_cm).abs());
    }
    assert!(
        closest >= 65 * 65,
        "the animal entered a live bystander's footprint"
    );
    assert!(
        lateral >= 45,
        "the animal should choose a route beside the bystander"
    );
    assert_eq!(
        world
            .region(target.region)
            .unwrap()
            .entity_view(bystander.entity())
            .unwrap()
            .pose
            .position,
        obstacle
    );
}

#[test]
fn defensive_toxodon_closes_ranged_gap_strikes_and_loses_detached_attacker() {
    let (mut world, attacker, target, start) = wildlife("toxodon", "toxodon-wallow");
    assert_eq!(
        attack(&mut world, attacker, target, 2),
        AttackOutcome::Applied
    );
    let full = world
        .region(target.region)
        .unwrap()
        .entity_view(attacker.entity())
        .unwrap()
        .max_hp;
    let mut counter = false;
    let mut travel = 0;
    let mut tick = 3;
    while tick < 110 {
        world.step(target.region, Tick::new(tick)).unwrap();
        let region = world.region(target.region).unwrap();
        travel = travel.max(start.z_cm - region.entity_view(target).unwrap().pose.position.z_cm);
        tick += 1;
        if region.entity_view(attacker.entity()).unwrap().hp < full {
            counter = true;
            break;
        }
    }
    assert!(
        counter && travel > 100,
        "the distant attacker was reached after travelling {travel} cm"
    );
    world.detach_control(attacker).unwrap();
    world.step(target.region, Tick::new(tick)).unwrap();
    assert_eq!(life(&world, target), EntityLife::Returning);
    // C013-I04: a returning combatant can be neither aimed nor struck until it is home.
    let latecomer = join(
        &mut world,
        target.region,
        3,
        Position::new(start.x_cm, start.z_cm - 530),
    );
    assert_eq!(aim(&mut world, latecomer, target, tick + 1), None);
    assert_eq!(
        attack(&mut world, latecomer, target, tick + 2),
        AttackOutcome::RuleRejected
    );
}

#[test]
fn c017_three_mounted_explorers_keep_their_lanes_on_the_forest_road() {
    use tbg_world_core::Direction;
    let catalog = Catalog::shipped().unwrap();
    let capital = catalog.region("capital").unwrap();
    let capital_id = catalog.region_id("capital").unwrap();
    let forest = catalog.region("outer-forest").unwrap();
    let mut world = regions::world(&catalog, 1, 20);
    let edge = capital.road_seam_goal(&capital.passages()[0]).unwrap();
    let destination_x = edge.x_cm + capital.world_origin().x_cm - forest.world_origin().x_cm;
    for (i, lane) in [-330, 0, 330].into_iter().enumerate() {
        let lease = join(
            &mut world,
            capital_id,
            1 + i as u64,
            Position::new(edge.x_cm - 2, lane),
        );
        world
            .enqueue_movement(
                lease,
                ClientSeq::new(1).unwrap(),
                Direction::new(1, 0).unwrap(),
            )
            .unwrap();
        let updates = world.step(capital_id, Tick::new(i as u64 + 1)).unwrap();
        let entry = updates
            .passage_entries
            .into_iter()
            .find(|entry| entry.lease == lease)
            .unwrap();
        let dest = world.passage_destination(entry).unwrap();
        assert_eq!(dest.region, catalog.region_id("outer-forest").unwrap());
        assert_eq!(dest.position, Position::new(destination_x, lane));
    }
}

#[test]
fn colossal_stomp_warns_then_hits_two_living_explorers_once() {
    let catalog = Catalog::shipped().unwrap();
    let (region_def, species) = catalog.species("ancestral-brontosaurus").unwrap();
    let region = catalog.region_id(region_def.key()).unwrap();
    let home = region_def.spawn_pad_position("titan-clearing").unwrap();
    let attack = species.attack().unwrap();
    let windup = u64::from(attack.contact.unwrap().primary_ticks);
    let mut world = regions::world(&catalog, 1, 11);
    let viewer = join(
        &mut world,
        region,
        1,
        Position::new(home.x_cm - 1200, home.z_cm),
    );
    world.step(region, Tick::new(1)).unwrap();
    let resident = world
        .region(region)
        .unwrap()
        .project_view(viewer.entity(), &[], &[])
        .unwrap()
        .into_iter()
        .find(|row| row.content.key == species.key())
        .unwrap();
    let (titan, center) = (resident.handle, resident.pose.position);
    let striker = join(
        &mut world,
        region,
        2,
        Position::new(center.x_cm, center.z_cm + 505),
    );
    let bystander = join(
        &mut world,
        region,
        3,
        Position::new(center.x_cm + 400, center.z_cm),
    );
    let hp = |world: &WorldState, lease: ControlLease| {
        world
            .region(region)
            .unwrap()
            .entity_view(lease.entity())
            .unwrap()
            .hp
    };
    let full = hp(&world, striker);
    let candidate = AttackCandidate {
        lease: striker,
        seq: ClientSeq::new(1).unwrap(),
        target: titan,
    };
    let result = world
        .step_with_attacks(region, Tick::new(2), &[candidate], &mut |_| true)
        .unwrap();
    assert_eq!(result.attack_results[0].outcome, AttackOutcome::Applied);
    for tick in 3..3 + windup {
        world.step(region, Tick::new(tick)).unwrap();
        assert_eq!(
            world
                .region(region)
                .unwrap()
                .entity_view(titan)
                .unwrap()
                .action,
            tbg_world_core::EntityAction::Stomp
        );
        assert_eq!((hp(&world, striker), hp(&world, bystander)), (full, full));
    }
    for tick in 3 + windup..3 + windup + 6 {
        world.step(region, Tick::new(tick)).unwrap();
        assert_eq!(
            (hp(&world, striker), hp(&world, bystander)),
            (full - attack.damage_hp, full - attack.damage_hp)
        );
        assert_eq!(hp(&world, viewer), full);
    }
}
