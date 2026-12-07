//! Verify bilateral barriers, combat tags, fresh lifetimes, simultaneous damage and safe respawn.

#[path = "support/regions.rs"]
mod regions;

use std::{fs, path::Path};

use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, CharacterId, CharacterRevision, ClientSeq,
    CombatAction, ControlLease, Direction, EntityHandle, Position, RegionId, WorldState,
    content::{Catalog, ContentFile},
};

fn fixture() -> (Catalog, WorldState, RegionId) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let manifest = fs::read(root.join("catalog.json")).unwrap();
    let paths = Catalog::all_definition_paths(&manifest).unwrap();
    let bytes = paths
        .iter()
        .map(|path| fs::read(root.join(path)).unwrap())
        .collect::<Vec<_>>();
    let files = paths
        .iter()
        .zip(&bytes)
        .map(|(path, bytes)| ContentFile { path, bytes })
        .collect::<Vec<_>>();
    let catalog = Catalog::load(&manifest, &files).unwrap();
    let forest = RegionId::new(2).unwrap();
    let world = regions::world(&catalog, 1, 0);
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

fn exchange(
    world: &mut WorldState,
    region: RegionId,
    pairs: &[(ControlLease, ControlLease)],
) -> Vec<AttackOutcome> {
    let tick = world.region(region).unwrap().tick().checked_next().unwrap();
    let actions: Vec<_> = pairs
        .iter()
        .enumerate()
        .map(|(i, (a, b))| CombatAction {
            kind: AttackKind::Ranged,
            candidate: attack(*a, tick.get() * 8 + i as u64, b.entity()),
        })
        .collect();
    let step = world
        .step_with_combat(region, tick, &actions, &mut |_| {
            panic!("PvP must never request an economy receipt")
        })
        .unwrap();
    assert!(step.defeats.is_empty());
    step.attack_results.iter().map(|r| r.outcome).collect()
}

#[test]
fn protected_endpoints_tag_expiry_and_reconnection() {
    let (_, mut world, region) = fixture();
    // ADR-0057: Explorer City is 100% Green, so test the safe/Yellow border at the
    // Outer Forest arrival sanctuary edge (`x = -2700`).
    let scout = player(&mut world, region, 1, Position::new(-2710, 0));
    let guard = player(&mut world, region, 2, Position::new(-2300, 0));
    assert_eq!(
        exchange(&mut world, region, &[(scout, guard), (guard, scout)]),
        [AttackOutcome::RuleRejected; 2]
    );
    world
        .enqueue_movement(
            scout,
            ClientSeq::new(1).unwrap(),
            Direction::new(1, 0).unwrap(),
        )
        .unwrap();
    assert_eq!(
        exchange(&mut world, region, &[(scout, guard)]),
        [AttackOutcome::Applied]
    );
    world
        .enqueue_movement(
            scout,
            ClientSeq::new(2).unwrap(),
            Direction::new(-1, 0).unwrap(),
        )
        .unwrap();
    assert_eq!(
        exchange(&mut world, region, &[(guard, scout)]),
        [AttackOutcome::Applied]
    );
    world
        .enqueue_movement(scout, ClientSeq::new(3).unwrap(), Direction::NEUTRAL)
        .unwrap();
    world.detach_control(scout).unwrap();
    let rejoined = world.attach_control(scout.entity()).unwrap();
    assert_eq!(
        exchange(&mut world, region, &[(scout, guard), (rejoined, guard)]),
        [AttackOutcome::RuleRejected; 2]
    );
    for _ in 0..62 {
        exchange(&mut world, region, &[]);
    }
    // ECO06 (ADR-0041 §7): the scout struck first, so its tag lasts 30 s and fleeing into the
    // safe zone protects it only once that tag ends.
    assert_eq!(
        exchange(&mut world, region, &[(guard, rejoined)]),
        [AttackOutcome::Applied]
    );
    for _ in 0..600 {
        exchange(&mut world, region, &[]);
    }
    assert_eq!(
        exchange(&mut world, region, &[(guard, rejoined)]),
        [AttackOutcome::RuleRejected]
    );
}

#[test]
fn simultaneous_lethal_exchange_and_guarded_cross_region_respawn() {
    let (_, mut world, forest) = fixture();
    let a = player(&mut world, forest, 1, Position::new(-2200, 0));
    let b = player(&mut world, forest, 2, Position::new(-1700, 0));
    for _ in 0..450 {
        exchange(&mut world, forest, &[(a, b), (b, a)]);
        if world
            .region(forest)
            .unwrap()
            .entity_view(a.entity())
            .unwrap()
            .hp
            == 0
        {
            break;
        }
    }
    let region = world.region(forest).unwrap();
    assert_eq!(region.entity_view(a.entity()).unwrap().hp, 0);
    assert_eq!(region.entity_view(b.entity()).unwrap().hp, 0);
    for _ in 0..250 {
        exchange(&mut world, forest, &[]);
    }
    let (revision, home) = world.respawn_destination(a.entity()).unwrap();
    assert_eq!(home.region, RegionId::FIRST);
    let slot = world
        .reserve_character(home.region, a.binding().character())
        .unwrap();
    let (new, attached) = world
        .move_reserved_character(
            a.entity(),
            slot,
            revision.checked_next().unwrap(),
            home.position,
        )
        .unwrap();
    let capital = world.region(home.region).unwrap();
    assert!(capital.definition().is_safe_zone(home.position));
    assert_eq!(capital.player_combat_flags(new), 2);
    assert!(attached.is_some());
    assert!(
        world
            .region(forest)
            .unwrap()
            .entity_view(a.entity())
            .is_err()
    );
    for _ in 0..81 {
        exchange(&mut world, home.region, &[]);
    }
    assert_eq!(
        world.region(home.region).unwrap().player_combat_flags(new),
        0
    );
}

#[test]
fn self_or_detached_targets_cannot_be_used_for_damage() {
    let (_, mut world, forest) = fixture();
    let a = player(&mut world, forest, 1, Position::new(-2200, 0));
    let b = player(&mut world, forest, 2, Position::new(-1700, 0));
    world.detach_control(b).unwrap();
    assert_eq!(
        exchange(&mut world, forest, &[(a, a), (b, a), (a, b)]),
        [AttackOutcome::RuleRejected; 3]
    );
}

#[test]
fn frontier_arsenal_enforces_range_damage_cooldown_and_remote_equipment() {
    use tbg_world_core::LoadoutCommand;
    for (slot, range, hp, cooldown, reload) in [
        (3, 1050, 7, 18, 12),
        (4, 1400, 10, 22, 14),
        (5, 1950, 21, 44, 30),
    ] {
        let (catalog, mut world, region) = fixture();
        let rule = catalog.mount().weapon_by_id(slot).unwrap();
        assert_eq!(
            (
                rule.range_cm(),
                rule.damage_hp(),
                rule.cooldown_ticks(),
                rule.reload_ticks()
            ),
            (range, hp, cooldown, reload)
        );
        let a = player(&mut world, region, 1, Position::new(-2200, 0));
        let b = player(&mut world, region, 2, Position::new(-2200 + range, 0));
        world
            .set_carried_weapons(a.entity(), 1 | (1 << slot))
            .unwrap();
        world
            .enqueue_loadout(
                a,
                ClientSeq::new(1).unwrap(),
                LoadoutCommand::SelectWeapon(slot),
            )
            .unwrap();
        exchange(&mut world, region, &[]);
        let observed = world
            .region(region)
            .unwrap()
            .project_view(b.entity(), &[], &[])
            .unwrap();
        assert_eq!(
            observed
                .iter()
                .find(|r| r.handle == a.entity())
                .unwrap()
                .weapon_id,
            slot
        );
        assert_eq!(
            exchange(&mut world, region, &[(a, b)]),
            [AttackOutcome::Applied]
        );
        assert_eq!(
            world
                .region(region)
                .unwrap()
                .entity_view(b.entity())
                .unwrap()
                .hp,
            100 - hp
        );
        for _ in 1..cooldown {
            assert_eq!(
                exchange(&mut world, region, &[(a, b)]),
                [AttackOutcome::RuleRejected]
            );
        }
        assert_eq!(
            exchange(&mut world, region, &[(a, b)]),
            [AttackOutcome::Applied]
        );
        let (_, mut outside, region) = fixture();
        let a = player(&mut outside, region, 1, Position::new(-2200, 0));
        let b = player(
            &mut outside,
            region,
            2,
            Position::new(-2200 + range + 200, 0),
        );
        outside
            .set_carried_weapons(a.entity(), 1 | (1 << slot))
            .unwrap();
        outside
            .enqueue_loadout(
                a,
                ClientSeq::new(1).unwrap(),
                LoadoutCommand::SelectWeapon(slot),
            )
            .unwrap();
        exchange(&mut outside, region, &[]);
        assert_eq!(
            exchange(&mut outside, region, &[(a, b)]),
            [AttackOutcome::RuleRejected]
        );
    }
}
