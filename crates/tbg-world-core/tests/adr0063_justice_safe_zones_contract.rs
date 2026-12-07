//! ADR-0063 contract tests (`C012-I01`, `C021-I01`, `C021-I05`):
//! - 100% of Explorer City (`capital`) is Green Safe Zone and rejects every PvP strike.
//! - Yellow Mixed Areas record crimes, promote fleeing tagged Outsiders to Fugitive, escalate
//!   unlawful kills through Fugitive -> Bandit (notoriety 1..=4), and grant Vigilante standing
//!   for lawful takedowns of criminals.
//! - Red Lawless Zones remain free PvP without crime penalties or Vigilante awards.
//! - Vigilantes share lawful protection and every Citizen settlement permission, while Fugitives
//!   and Bandits are barred from restricted counters.
//! - Server-defined nameplate RGB colors cover all five statuses distinctly.

#[path = "support/regions.rs"]
mod regions;

use std::collections::BTreeSet;

use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, CharacterId, CharacterRevision, ClientSeq,
    CombatAction, ControlLease, Direction, EntityHandle, FUGITIVE_TICKS, MountIndividual, Position,
    RegionId, Reputation, RiskTier, RosterEntry, Tick, VIGILANTE_TICKS, WorldState,
    content::Catalog, genetics::CreatureGenetics,
};

const CAPITAL: RegionId = match RegionId::new(1) {
    Some(id) => id,
    None => panic!("capital is region 1"),
};
const FOREST: RegionId = match RegionId::new(2) {
    Some(id) => id,
    None => panic!("outer-forest is region 2"),
};
const HIGHLANDS: RegionId = match RegionId::new(4) {
    Some(id) => id,
    None => panic!("ancient-highlands is region 4"),
};

fn admit(world: &mut WorldState, region: RegionId, id: u64, at: Position) -> ControlLease {
    let roster = [RosterEntry {
        coat: "starter-mount".to_owned(),
        individual: MountIndividual {
            instance: 900 + id,
            genetics: CreatureGenetics::new(50, 50, 50, 50).unwrap(),
            generation_version: 1,
            saddled: true,
        },
        experience: 0,
        primary: true,
    }];
    let reservation = world
        .reserve_character(region, CharacterId::new(id).unwrap())
        .unwrap();
    let handle = world
        .spawn_reserved_with_roster(reservation, CharacterRevision::FIRST, at, 0, &[], &roster)
        .unwrap();
    world.attach_control(handle).unwrap()
}

fn shoot(
    world: &mut WorldState,
    region: RegionId,
    tick: &mut u64,
    seq: &mut u64,
    from: ControlLease,
    at: EntityHandle,
) -> AttackOutcome {
    *tick += 1;
    *seq += 1;
    let step = world
        .step_with_combat(
            region,
            Tick::new(*tick),
            &[CombatAction {
                candidate: AttackCandidate {
                    lease: from,
                    seq: ClientSeq::new(*seq).unwrap(),
                    target: at,
                },
                kind: AttackKind::Ranged,
            }],
            &mut |_| true,
        )
        .unwrap();
    step.attack_results[0].outcome
}

fn land(
    world: &mut WorldState,
    region: RegionId,
    tick: &mut u64,
    seq: &mut u64,
    from: ControlLease,
    at: EntityHandle,
) {
    for _ in 0..200 {
        if shoot(world, region, tick, seq, from, at) == AttackOutcome::Applied {
            return;
        }
    }
    panic!("no shot landed");
}

fn kill(
    world: &mut WorldState,
    region: RegionId,
    tick: &mut u64,
    seq: &mut u64,
    from: ControlLease,
    at: EntityHandle,
) {
    for _ in 0..400 {
        land(world, region, tick, seq, from, at);
        if world.region(region).unwrap().entity_view(at).unwrap().hp == 0 {
            return;
        }
    }
    panic!("target never fell");
}

#[test]
fn c021_i05_entire_explorer_city_is_green_safe_zone_and_blocks_pvp() {
    let catalog = Catalog::shipped().unwrap();
    let capital = catalog.region("capital").unwrap();
    assert_eq!(capital.default_risk(), RiskTier::Green);
    let (min, max) = (capital.bounds().min(), capital.bounds().max());
    for x in (min.x_cm..=max.x_cm).step_by(400) {
        for z in (min.z_cm..=max.z_cm).step_by(400) {
            let p = Position::new(x, z);
            assert_eq!(
                capital.risk_tier(p),
                RiskTier::Green,
                "every point in Explorer City must be Green: {p:?}"
            );
            assert!(capital.is_protected_zone(p));
        }
    }

    let mut world = regions::world(&catalog, 1, 0x0063_0001);
    let plaza = capital.default_spawn_position();
    let a = admit(&mut world, CAPITAL, 1, plaza);
    let b = admit(
        &mut world,
        CAPITAL,
        2,
        Position::new(plaza.x_cm + 300, plaza.z_cm),
    );
    let (mut tick, mut seq) = (0, 0);
    for _ in 0..90 {
        tick += 1;
        world.step(CAPITAL, Tick::new(tick)).unwrap();
    }
    assert_eq!(
        shoot(&mut world, CAPITAL, &mut tick, &mut seq, a, b.entity()),
        AttackOutcome::RuleRejected,
        "C021-I05: Explorer City must reject every PvP strike"
    );
    assert_eq!(
        world
            .region(CAPITAL)
            .unwrap()
            .standing(a.entity())
            .unwrap()
            .reputation,
        Reputation::Citizen
    );
}

#[test]
fn c021_i01_c012_i01_vigilante_fugitive_flee_and_red_lawless_rules() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = regions::world(&catalog, 1, 0x0063_0002);

    // 1. Yellow Mixed Area: combat-tagged Outsider fleeing into arrival sanctuary becomes Fugitive.
    let scout = admit(&mut world, FOREST, 1, Position::new(-2690, 0));
    let guard = admit(&mut world, FOREST, 2, Position::new(-2300, 0));
    let (mut tick, mut seq) = (0, 0);
    for _ in 0..90 {
        tick += 1;
        world.step(FOREST, Tick::new(tick)).unwrap();
    }
    land(
        &mut world,
        FOREST,
        &mut tick,
        &mut seq,
        scout,
        guard.entity(),
    );
    assert_eq!(
        world
            .region(FOREST)
            .unwrap()
            .standing(scout.entity())
            .unwrap()
            .reputation,
        Reputation::Outsider
    );
    // Walk west back across x = -2700 into the Green arrival sanctuary while combat-tagged.
    seq += 1;
    world
        .enqueue_movement(
            scout,
            ClientSeq::new(seq).unwrap(),
            Direction::new(-1, 0).unwrap(),
        )
        .unwrap();
    for _ in 0..10 {
        tick += 1;
        world.step(FOREST, Tick::new(tick)).unwrap();
    }
    let fled = world
        .region(FOREST)
        .unwrap()
        .standing(scout.entity())
        .unwrap();
    assert_eq!(
        fled.reputation,
        Reputation::Fugitive,
        "a combat-tagged Outsider who flees into a protected sanctuary becomes a Fugitive"
    );
    assert!(fled.remaining_ticks <= FUGITIVE_TICKS && fled.remaining_ticks + 20 >= FUGITIVE_TICKS);
    // Criminal time does NOT run down while standing inside the Green sanctuary.
    seq += 1;
    world
        .enqueue_movement(scout, ClientSeq::new(seq).unwrap(), Direction::NEUTRAL)
        .unwrap();
    for _ in 0..700 {
        tick += 1;
        world.step(FOREST, Tick::new(tick)).unwrap();
    }
    assert_eq!(
        world
            .region(FOREST)
            .unwrap()
            .standing(scout.entity())
            .unwrap()
            .remaining_ticks,
        fled.remaining_ticks,
        "criminal sentence must pause inside a Green protected zone"
    );

    // 2. Lawful takedown of a criminal grants Vigilante, and Vigilante is protected by law.
    // Use clear Yellow Mixed Area ground east of the Forest arrival sanctuary (x = -2200..=-1800).
    let thief = admit(&mut world, FOREST, 10, Position::new(-2100, 0));
    let victim = admit(&mut world, FOREST, 11, Position::new(-2250, 0));
    let ranger = admit(&mut world, FOREST, 12, Position::new(-1950, 0));
    let ambusher = admit(&mut world, FOREST, 13, Position::new(-1950, 250));
    for _ in 0..90 {
        tick += 1;
        world.step(FOREST, Tick::new(tick)).unwrap();
    }
    // Thief commits an unprovoked hit -> Outsider; Ranger kills Thief -> Ranger becomes Vigilante.
    land(
        &mut world,
        FOREST,
        &mut tick,
        &mut seq,
        thief,
        victim.entity(),
    );
    kill(
        &mut world,
        FOREST,
        &mut tick,
        &mut seq,
        ranger,
        thief.entity(),
    );
    let vig = world
        .region(FOREST)
        .unwrap()
        .standing(ranger.entity())
        .unwrap();
    assert_eq!(vig.reputation, Reputation::Vigilante);
    assert_eq!(vig.justice_kills, 1);
    assert!(vig.remaining_ticks <= VIGILANTE_TICKS && vig.remaining_ticks + 2 >= VIGILANTE_TICKS);

    // Attacking a Vigilante unprovoked is a crime (makes Ambusher an Outsider).
    land(
        &mut world,
        FOREST,
        &mut tick,
        &mut seq,
        ambusher,
        ranger.entity(),
    );
    assert_eq!(
        world
            .region(FOREST)
            .unwrap()
            .standing(ambusher.entity())
            .unwrap()
            .reputation,
        Reputation::Outsider,
        "unprovoked hit on a Vigilante must be unlawful"
    );

    // If a Vigilante strikes an innocent Citizen unprovoked, they lose Vigilante and become Outsider.
    land(
        &mut world,
        FOREST,
        &mut tick,
        &mut seq,
        ranger,
        victim.entity(),
    );
    assert_eq!(
        world
            .region(FOREST)
            .unwrap()
            .standing(ranger.entity())
            .unwrap()
            .reputation,
        Reputation::Outsider,
        "unprovoked assault must immediately revoke Vigilante status"
    );

    // 3. Red Lawless Zone: free PvP produces zero crime penalties.
    let highlands = catalog.region("ancient-highlands").unwrap();
    let red = highlands.red_zones()[0];
    let red_spot = ((red.min().x_cm + 400)..(red.max().x_cm - 400))
        .step_by(200)
        .flat_map(|x| {
            ((red.min().z_cm + 400)..(red.max().z_cm - 400))
                .step_by(200)
                .map(move |z| Position::new(x, z))
        })
        .find(|&p| {
            let p2 = Position::new(p.x_cm + 300, p.z_cm);
            highlands.is_walkable(p, 120)
                && highlands.is_walkable(p2, 120)
                && highlands.clear_attack_line(p, p2)
                && highlands.risk_tier(p) == RiskTier::Red
                && highlands.risk_tier(p2) == RiskTier::Red
        })
        .expect("ancient-highlands has clear walkable Red Zone ground");
    let r1 = admit(&mut world, HIGHLANDS, 20, red_spot);
    let r2 = admit(
        &mut world,
        HIGHLANDS,
        21,
        Position::new(red_spot.x_cm + 300, red_spot.z_cm),
    );
    let (mut htick, mut hseq) = (0, 0);
    for _ in 0..90 {
        htick += 1;
        world.step(HIGHLANDS, Tick::new(htick)).unwrap();
    }
    kill(
        &mut world,
        HIGHLANDS,
        &mut htick,
        &mut hseq,
        r1,
        r2.entity(),
    );
    let lawless_killer = world
        .region(HIGHLANDS)
        .unwrap()
        .standing(r1.entity())
        .unwrap();
    assert_eq!(
        lawless_killer.reputation,
        Reputation::Citizen,
        "Red Zone kill must confer zero criminal status"
    );
    assert_eq!(lawless_killer.illegal_kills, 0);
}

#[test]
fn adr0063_settlement_permissions_and_server_nameplate_palette_cover_all_five_statuses() {
    let catalog = Catalog::shipped().unwrap();
    let capital = catalog.region("capital").unwrap();
    let market = capital
        .settlement_services()
        .iter()
        .find(|s| s.id == "resource_market")
        .expect("resource_market exists");
    assert!(market.admits(Reputation::Citizen));
    assert!(
        market.admits(Reputation::Vigilante),
        "Vigilante must be admitted wherever Citizen is admitted"
    );
    assert!(market.admits(Reputation::Outsider));
    assert!(
        !market.admits(Reputation::Fugitive),
        "Fugitive must be barred from restricted commercial counters"
    );
    assert!(!market.admits(Reputation::Bandit));

    // All five reputations have distinct server-defined RGB colors and bijective wire codes.
    let mut colors = BTreeSet::new();
    for (idx, rep) in [
        Reputation::Citizen,
        Reputation::Vigilante,
        Reputation::Outsider,
        Reputation::Fugitive,
        Reputation::Bandit,
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(usize::from(rep.wire_code()), idx);
        assert_eq!(Reputation::from_wire_code(idx as u8), Some(rep));
        assert!(
            colors.insert(rep.nameplate_rgb()),
            "every status must have a distinct server-defined nameplate RGB color"
        );
    }
    assert_eq!(Reputation::from_wire_code(5), None);
}
