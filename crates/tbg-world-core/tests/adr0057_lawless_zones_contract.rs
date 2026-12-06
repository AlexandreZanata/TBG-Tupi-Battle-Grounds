//! Contract tests for ADR-0057 universal risk zones, portal sanctuaries, Red Zone free PvP,
//! combat-tag passage blocking, and cargo visual tier encoding (`C021-I01`, `C021-I04`).

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::content::Catalog;
use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, CharacterId, CharacterRevision, ClientSeq,
    CombatAction, Direction, Position, RegionId, Reputation, RiskTier, Tick, WorldError,
    WorldState,
};

fn boot_world() -> (Catalog, WorldState) {
    let catalog = Catalog::shipped().expect("shipped catalog must load at revision 25");
    let world = regions::world(&catalog, 1, 77);
    (catalog, world)
}

fn step_region(
    world: &mut WorldState,
    region: RegionId,
    actions: &[CombatAction],
) -> tbg_world_core::StepResult {
    let tick = world.region(region).unwrap().tick().checked_next().unwrap();
    world
        .step_with_combat(region, tick, actions, &mut |_| true)
        .unwrap()
}

#[test]
fn adr0057_capital_is_100_percent_green_and_regions_carry_risk_tiers() {
    let (catalog, _) = boot_world();
    assert!(catalog.lawless().is_some());
    let capital = catalog.region("capital").unwrap();
    // Eastern gate corridor that was previously unprotected is now Green.
    assert_eq!(capital.risk_tier(Position::new(3200, 0)), RiskTier::Green);
    assert_eq!(
        capital.risk_tier(Position::new(2500, 2000)),
        RiskTier::Green
    );
    assert_eq!(
        capital.risk_tier(Position::new(-5350, -9350)),
        RiskTier::Green
    );
    assert_eq!(
        capital.risk_tier(Position::new(3500, 5200)),
        RiskTier::Green
    );

    let forest = catalog.region("outer-forest").unwrap();
    // Sawmill sanctuary + arrival corridor are Green; wilderness is Yellow.
    assert_eq!(
        forest.risk_tier(Position::new(-3400, 2000)),
        RiskTier::Green
    );
    assert_eq!(forest.risk_tier(Position::new(-3000, 0)), RiskTier::Green);
    assert!(forest.is_arrival_sanctuary(Position::new(-3000, 0)));
    assert_eq!(
        forest.risk_tier(Position::new(1200, -2400)),
        RiskTier::Yellow
    );

    let basin = catalog.region("river-basin").unwrap();
    assert_eq!(basin.risk_tier(Position::new(-4000, 0)), RiskTier::Green);
    assert_eq!(basin.risk_tier(Position::new(-2200, 400)), RiskTier::Green);
    assert_eq!(
        basin.risk_tier(Position::new(-3000, -1000)),
        RiskTier::Yellow
    );
    assert_eq!(basin.risk_tier(Position::new(1500, 2500)), RiskTier::Red);
    assert_eq!(
        basin.risk_tier_with_flags(Position::new(1500, 2500), false),
        RiskTier::Yellow
    );

    let highlands = catalog.region("ancient-highlands").unwrap();
    assert_eq!(
        highlands.risk_tier(Position::new(-4000, 0)),
        RiskTier::Green
    );
    assert_eq!(
        highlands.risk_tier(Position::new(-3000, 2000)),
        RiskTier::Green
    );
    assert_eq!(
        highlands.risk_tier(Position::new(-2500, 0)),
        RiskTier::Yellow
    );
    assert_eq!(
        highlands.risk_tier(Position::new(1200, 1200)),
        RiskTier::Red
    );
}

#[test]
fn adr0057_pvp_blocked_in_green_sanctuary_yellow_generates_crime_red_is_lawless() {
    let (_, mut world) = boot_world();
    let highlands_id = RegionId::new(4).unwrap();

    // 1. Arrival sanctuary (Green): attacking from or into Green is rejected.
    let a = world
        .spawn_character(
            highlands_id,
            CharacterId::new(1).unwrap(),
            CharacterRevision::FIRST,
            Position::new(-3700, 0),
        )
        .unwrap();
    let b = world
        .spawn_character(
            highlands_id,
            CharacterId::new(2).unwrap(),
            CharacterRevision::FIRST,
            Position::new(-3500, 0),
        )
        .unwrap();
    let la = world.attach_control(a).unwrap();
    let _lb = world.attach_control(b).unwrap();
    for _ in 0..85 {
        step_region(&mut world, highlands_id, &[]);
    }
    let res = step_region(
        &mut world,
        highlands_id,
        &[CombatAction {
            candidate: AttackCandidate {
                lease: la,
                seq: ClientSeq::new(1).unwrap(),
                target: b,
            },
            kind: AttackKind::Melee,
        }],
    );
    assert_eq!(res.attack_results[0].outcome, AttackOutcome::RuleRejected);

    // 2. Yellow corridor (-2500, 0): unprovoked strike turns citizen into Outsider.
    let y1 = world
        .spawn_character(
            highlands_id,
            CharacterId::new(3).unwrap(),
            CharacterRevision::FIRST,
            Position::new(-2500, 0),
        )
        .unwrap();
    let y2 = world
        .spawn_character(
            highlands_id,
            CharacterId::new(4).unwrap(),
            CharacterRevision::FIRST,
            Position::new(-2350, 0),
        )
        .unwrap();
    let ly1 = world.attach_control(y1).unwrap();
    let _ly2 = world.attach_control(y2).unwrap();
    for _ in 0..85 {
        step_region(&mut world, highlands_id, &[]);
    }
    let res = step_region(
        &mut world,
        highlands_id,
        &[CombatAction {
            candidate: AttackCandidate {
                lease: ly1,
                seq: ClientSeq::new(1).unwrap(),
                target: y2,
            },
            kind: AttackKind::Melee,
        }],
    );
    assert_eq!(res.attack_results[0].outcome, AttackOutcome::Applied);
    assert_eq!(
        world
            .region(highlands_id)
            .unwrap()
            .standing(y1)
            .unwrap()
            .reputation,
        Reputation::Outsider
    );

    // 3. Red Lawless Zone (1200, 1200): free PvP generates NO crime, keeps citizen standing,
    //    sets PvP combat tag, and packs cargo_tier cleanly into standing_flags bits 6..7.
    let r1 = world
        .spawn_character(
            highlands_id,
            CharacterId::new(5).unwrap(),
            CharacterRevision::FIRST,
            Position::new(1200, 1200),
        )
        .unwrap();
    let r2 = world
        .spawn_character(
            highlands_id,
            CharacterId::new(6).unwrap(),
            CharacterRevision::FIRST,
            Position::new(1350, 1200),
        )
        .unwrap();
    let lr1 = world.attach_control(r1).unwrap();
    let _lr2 = world.attach_control(r2).unwrap();
    world.set_cargo_tier(r1, 3).unwrap();
    for _ in 0..85 {
        step_region(&mut world, highlands_id, &[]);
    }
    let res = step_region(
        &mut world,
        highlands_id,
        &[CombatAction {
            candidate: AttackCandidate {
                lease: lr1,
                seq: ClientSeq::new(1).unwrap(),
                target: r2,
            },
            kind: AttackKind::Melee,
        }],
    );
    assert_eq!(res.attack_results[0].outcome, AttackOutcome::Applied);
    let region = world.region(highlands_id).unwrap();
    assert_eq!(region.standing(r1).unwrap().reputation, Reputation::Citizen);
    assert!(region.is_pvp_tagged(r1));
    assert_eq!((region.standing_flags(r1) >> 6) & 0x03, 3);
}

#[test]
fn adr0057_combat_tagged_player_cannot_escape_through_passage() {
    let (_, mut world) = boot_world();
    let highlands_id = RegionId::new(4).unwrap();
    let a = world
        .spawn_character(
            highlands_id,
            CharacterId::new(10).unwrap(),
            CharacterRevision::FIRST,
            Position::new(-2500, 0),
        )
        .unwrap();
    let b = world
        .spawn_character(
            highlands_id,
            CharacterId::new(11).unwrap(),
            CharacterRevision::FIRST,
            Position::new(-2350, 0),
        )
        .unwrap();
    let la = world.attach_control(a).unwrap();
    let _lb = world.attach_control(b).unwrap();
    for _ in 0..85 {
        step_region(&mut world, highlands_id, &[]);
    }
    let hit = step_region(
        &mut world,
        highlands_id,
        &[CombatAction {
            candidate: AttackCandidate {
                lease: la,
                seq: ClientSeq::new(1).unwrap(),
                target: b,
            },
            kind: AttackKind::Melee,
        }],
    );
    assert_eq!(hit.attack_results[0].outcome, AttackOutcome::Applied);
    // Walk west toward basin-gate while combat-tagged (30s initiator tag = 600 ticks).
    world
        .enqueue_movement(
            la,
            ClientSeq::new(2).unwrap(),
            Direction::new(-1, 0).unwrap(),
        )
        .unwrap();
    let mut blocked = false;
    for _ in 0..220 {
        let step = step_region(&mut world, highlands_id, &[]);
        for entry in step.passage_entries {
            if entry.lease == la {
                let err = world.fence_passage(entry).unwrap_err();
                assert_eq!(err, WorldError::TransferPending);
                blocked = true;
                break;
            }
        }
        if blocked {
            break;
        }
    }
    assert!(
        blocked,
        "combat-tagged player must be refused passage fencing"
    );
    // Sanity check Tick import isn't unused
    let _ = Tick::new(1);
}
