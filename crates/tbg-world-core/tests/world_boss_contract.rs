//! C012 and C020: an authenticated cooperative encounter has one health pool and exact effective damage.

#[path = "support/regions.rs"]
mod regions;

use std::collections::BTreeMap;

use tbg_world_core::{
    AttackCandidate, AttackOutcome, BossAbility, BossAbilityKind, BossIdentity, BossPhase,
    BossRules, CharacterId, CharacterRevision, ClientSeq, ControlLease, EntityHandle, Position,
    RegionId, Tick, WorldState, content::Catalog,
};

#[test]
fn account_quorum_controls_defeat_and_restore_preserves_damage() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = regions::world(&catalog, 1, 0);
    let region = catalog.region_id("outer-forest").unwrap();
    let home = Position::new(430, 1050);
    let rules = BossRules {
        max_health: 33,
        minimum_participants: 2,
        minimum_damage: 2,
        minimum_damage_permille: 0,
        encounter_ticks: 1_000,
        preparation_ticks: 1,
        territory_radius_cm: 800,
        footprint_cm: 100,
        walk_step_cm: 2,
        defense_permille: 0,
        player_damage_multiplier: 3,
        vulnerable_at_permille: 455,
        regroup_ticks: 100,
        abilities: vec![BossAbility {
            kind: BossAbilityKind::AreaStomp,
            radius_cm: 425,
            damage_hp: 10,
            windup_ticks: 10,
            cooldown_ticks: 200,
        }],
    };
    let boss = world
        .spawn_world_boss(region, 9, "forest-creature", home, rules, None)
        .unwrap();
    let first = player(&mut world, region, 1001, Position::new(430, 800));
    let alt = player(&mut world, region, 1002, Position::new(180, 1050));
    let second = player(&mut world, region, 1003, Position::new(680, 1050));
    let identities = BTreeMap::from([
        (first.character(), identity(101)),
        (alt.character(), identity(101)),
        (second.character(), identity(102)),
    ]);
    world.set_world_boss_identities(region, identities.clone());

    let result = world
        .step_with_attacks(
            region,
            Tick::new(1),
            &[attack(first, 1, boss), attack(alt, 1, boss)],
            &mut |_| false,
        )
        .unwrap();
    assert_eq!(result.attack_results[0].outcome, AttackOutcome::Applied);
    assert_eq!(
        result.attack_results[1].outcome,
        AttackOutcome::RuleRejected
    );
    let (state, _) = world.region(region).unwrap().boss().unwrap();
    assert_eq!(state.hp, 15);
    assert_eq!(state.contributions[&101].damage, 18);

    world.step(region, Tick::new(2)).unwrap();
    assert_eq!(
        world.region(region).unwrap().boss().unwrap().0.phase,
        BossPhase::Regrouping
    );
    let image = world.checkpoint_image().unwrap();
    let mut restored = regions::world(&catalog, 100, 2);
    restored.restore_checkpoint_image(&image).unwrap();
    assert_eq!(
        world.region(region).unwrap().boss(),
        restored.region(region).unwrap().boss()
    );
    restored.set_world_boss_identities(region, identities);
    let report = restored
        .step_with_attacks(
            region,
            Tick::new(3),
            &[attack(second, 1, boss)],
            &mut |_| false,
        )
        .unwrap();
    assert_eq!(report.attack_results[0].outcome, AttackOutcome::Applied);
    for tick in 4..21 {
        restored.step(region, Tick::new(tick)).unwrap();
    }
    let result = restored
        .step_with_attacks(
            region,
            Tick::new(21),
            &[attack(first, 2, boss)],
            &mut |_| false,
        )
        .unwrap();
    assert_eq!(result.attack_results[0].outcome, AttackOutcome::Applied);
    assert!(
        result.defeats.is_empty(),
        "bosses settle through their own durable lifetime"
    );
    let (state, _) = restored.region(region).unwrap().boss().unwrap();
    assert_eq!(state.phase, BossPhase::Defeated);
    assert_eq!(state.hp, 0);
    assert_eq!(state.contributions[&101].damage, 22);
    assert_eq!(state.contributions[&102].damage, 11);
    assert!(state.valid());
}

fn player(world: &mut WorldState, region: RegionId, id: u64, at: Position) -> ControlLease {
    let handle = world
        .spawn_character(
            region,
            CharacterId::new(id).unwrap(),
            CharacterRevision::FIRST,
            at,
        )
        .unwrap();
    world.attach_control(handle).unwrap()
}

fn identity(account: i64) -> BossIdentity {
    BossIdentity {
        account,
        clan: None,
    }
}

fn attack(lease: ControlLease, sequence: u64, target: EntityHandle) -> AttackCandidate {
    AttackCandidate {
        lease,
        seq: ClientSeq::new(sequence).unwrap(),
        target,
    }
}
