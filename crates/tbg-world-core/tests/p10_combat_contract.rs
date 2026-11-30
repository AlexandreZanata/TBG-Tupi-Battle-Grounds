//! Deterministic strike eligibility, resource reservation, and encounter lifetime in P10.

use std::{fs, path::Path};

use tbg_world_core::{
    AttackCandidate, AttackOutcome, CharacterId, CharacterRevision, ClientSeq, ControlLease,
    EntityHandle, Position, RegionActivation, RegionId, RegionRunId, Tick, WorldId, WorldState,
    content::{Catalog, ContentFile},
};

fn fixture() -> (Catalog, WorldState, RegionId) {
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
    let catalog = Catalog::load(&manifest, &files).unwrap();
    let forest = RegionId::new(2).unwrap();
    let world = WorldState::new(
        WorldId::FIRST,
        &catalog,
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
        0,
    )
    .unwrap();
    (catalog, world, forest)
}

fn player(
    world: &mut WorldState,
    forest: RegionId,
    ordinal: u64,
    position: Position,
) -> ControlLease {
    let actor = world
        .spawn_character(
            forest,
            CharacterId::new(ordinal).unwrap(),
            CharacterRevision::FIRST,
            position,
        )
        .unwrap();
    world.attach_control(actor).unwrap()
}

fn attack(lease: ControlLease, seq: u64, target: EntityHandle) -> AttackCandidate {
    AttackCandidate {
        lease,
        seq: ClientSeq::new(seq).unwrap(),
        target,
    }
}

#[test]
fn c012_i01_i02_i03_i05_lethal_capacity_failure_spends_neither_damage_nor_cooldown() {
    let (catalog, mut world, forest) = fixture();
    let region = world.region(forest).unwrap();
    let creature = region.creature_handle().unwrap();
    let lifetime = region.creature_lifetime(creature).unwrap();
    let home = region.entity_view(creature).unwrap().pose.position;
    let reach = catalog.attack().tuning().range_cm;
    let first = player(
        &mut world,
        forest,
        1,
        Position::new(home.x_cm - reach, home.z_cm),
    );
    let second = player(
        &mut world,
        forest,
        2,
        Position::new(home.x_cm + reach, home.z_cm),
    );

    let first_hit = world
        .step_with_attacks(
            forest,
            Tick::new(1),
            &[attack(first, 1, creature)],
            &mut |_| false,
        )
        .unwrap();
    assert_eq!(first_hit.attack_results[0].outcome, AttackOutcome::Applied);
    let early = world
        .step_with_attacks(
            forest,
            Tick::new(2),
            &[attack(first, 2, creature), attack(second, 1, creature)],
            &mut |_| false,
        )
        .unwrap();
    assert_eq!(early.attack_results[0].outcome, AttackOutcome::RuleRejected);
    assert_eq!(early.attack_results[1].outcome, AttackOutcome::Applied);
    let ready = 2 + u64::from(catalog.attack().tuning().cooldown_ticks);
    for tick in 3..ready {
        world.step(forest, Tick::new(tick)).unwrap();
    }

    let contenders = [attack(second, 2, creature), attack(first, 3, creature)];
    let blocked = world
        .step_with_attacks(forest, Tick::new(ready), &contenders, &mut |_| false)
        .unwrap();
    assert!(blocked.defeats.is_empty());
    assert_eq!(
        blocked
            .attack_results
            .iter()
            .map(|r| r.outcome)
            .collect::<Vec<_>>(),
        [AttackOutcome::Busy, AttackOutcome::Busy]
    );
    let region = world.region(forest).unwrap();
    assert_eq!(
        region.entity_view(creature).unwrap().hp,
        catalog.attack().tuning().damage_hp
    );
    assert_eq!(
        region.attack_ready_tick(second.entity()).unwrap(),
        Tick::new(ready)
    );

    let mut reserved = Vec::new();
    let accepted = world
        .step_with_attacks(forest, Tick::new(ready + 1), &contenders, &mut |event| {
            reserved.push(event);
            true
        })
        .unwrap();
    assert_eq!(accepted.attack_results[0].outcome, AttackOutcome::Applied);
    assert_eq!(
        accepted.attack_results[1].outcome,
        AttackOutcome::UnknownTarget
    );
    assert_eq!(accepted.defeats, reserved);
    assert_eq!(accepted.defeats.len(), 1);
    assert_eq!(accepted.defeats[0].lifetime, lifetime);
    assert_eq!(accepted.defeats[0].lease.character(), second.character());
    assert!(world.region(forest).unwrap().entity_view(creature).is_err());

    let due = ready + 1 + u64::from(catalog.creature().tuning().respawn_ticks);
    for tick in ready + 2..=due {
        world.step(forest, Tick::new(tick)).unwrap();
    }
    let region = world.region(forest).unwrap();
    let new_handle = region.creature_handle().unwrap();
    let new_lifetime = region.creature_lifetime(new_handle).unwrap();
    assert_ne!(new_handle, creature);
    assert_eq!(new_lifetime.region_run, lifetime.region_run);
    assert_eq!(lifetime.ordinal.checked_next(), Some(new_lifetime.ordinal));
    assert_eq!(
        region.entity_view(new_handle).unwrap().hp,
        catalog.creature().max_hp()
    );
}

#[test]
fn c012_i01_i07_closed_los_and_detach_retention_respect_authoritative_geometry() {
    let (catalog, mut world, forest) = fixture();
    let capital = catalog.region("capital").unwrap();
    let edge = capital.obstacles()[0];
    let tangent = edge.min().z_cm;
    assert!(!capital.clear_attack_line(
        Position::new(edge.min().x_cm - 1, tangent),
        Position::new(edge.max().x_cm + 1, tangent)
    ));
    assert!(capital.clear_attack_line(
        Position::new(edge.min().x_cm - 1, tangent - 1),
        Position::new(edge.max().x_cm + 1, tangent - 1)
    ));

    let region = world.region(forest).unwrap();
    let creature = region.creature_handle().unwrap();
    let home = region.entity_view(creature).unwrap().pose.position;
    let actor = player(&mut world, forest, 1, home);
    let damage = catalog.attack().tuning().damage_hp;
    world
        .step_with_attacks(
            forest,
            Tick::new(1),
            &[attack(actor, 1, creature)],
            &mut |_| false,
        )
        .unwrap();
    world.detach_control(actor).unwrap();
    let cooldown = u64::from(catalog.attack().tuning().cooldown_ticks);
    for tick in 2..=cooldown + 1 {
        world.step(forest, Tick::new(tick)).unwrap();
    }
    let hp = world
        .region(forest)
        .unwrap()
        .entity_view(actor.entity())
        .unwrap()
        .hp;
    assert_eq!(hp, catalog.mount().max_hp() - 2 * damage);
    world.expire_detached_combat(actor.entity()).unwrap();
    for tick in cooldown + 2..=2 * cooldown + 1 {
        world.step(forest, Tick::new(tick)).unwrap();
    }
    assert_eq!(
        world
            .region(forest)
            .unwrap()
            .entity_view(actor.entity())
            .unwrap()
            .hp,
        hp
    );
}
