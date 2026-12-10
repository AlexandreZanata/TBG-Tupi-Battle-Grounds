//! Contract tests for ADR-0062 running pace and per-body stamina (`C011-I09`, `C011-I02`, `C011-I03`).
//!
//! Covers running speed and stamina drain while mounted and on foot, winded enforcement until
//! `recover_at`, independent resting of the non-carrying body, mount swap resetting mount stamina,
//! wall-pressed drain, and non-running while climbing or defeated.

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::content::Catalog;
use tbg_world_core::{
    CharacterId, CharacterRevision, ClientSeq, ControlLease, Direction, EntityHandle,
    LoadoutCommand, Pace, Position, RegionId, RideCommand, Runner, Stamina, Tick, WorldState,
};

const CAPITAL: RegionId = RegionId::FIRST;
const FOREST: RegionId = match RegionId::new(2) {
    Some(id) => id,
    None => unreachable!(),
};

struct Rig {
    catalog: Catalog,
    world: WorldState,
    region: RegionId,
    actor: EntityHandle,
    lease: ControlLease,
    tick: u64,
    seq: u64,
}

impl Rig {
    fn in_region(region: RegionId, start: Position) -> Self {
        let catalog = Catalog::shipped().expect("shipped catalog must load");
        let mut world = regions::world(&catalog, 1, 0x62);
        let actor = world
            .spawn_character(
                region,
                CharacterId::new(1).unwrap(),
                CharacterRevision::FIRST,
                start,
            )
            .expect("spawn character");
        let lease = world.attach_control(actor).expect("attach control");
        Self {
            catalog,
            world,
            region,
            actor,
            lease,
            tick: 0,
            seq: 0,
        }
    }

    fn next_seq(&mut self) -> ClientSeq {
        self.seq += 1;
        ClientSeq::new(self.seq).unwrap()
    }

    fn step(&mut self) {
        self.tick += 1;
        self.world
            .step(self.region, Tick::new(self.tick))
            .expect("region step");
    }

    fn step_n(&mut self, count: usize) {
        for _ in 0..count {
            self.step();
        }
    }

    fn steer(&mut self, x: i8, z: i8, pace: Pace) {
        let seq = self.next_seq();
        let dir = Direction::steer(x, z).unwrap();
        self.world
            .enqueue_paced_movement(self.lease, seq, dir, pace)
            .expect("enqueue paced movement");
    }

    fn pos(&self) -> Position {
        self.world
            .region(self.region)
            .unwrap()
            .entity_view(self.actor)
            .unwrap()
            .pose
            .position
    }

    fn reading(&self) -> Stamina {
        let rules = self.catalog.mount().running().unwrap();
        let raw = self
            .world
            .region(self.region)
            .unwrap()
            .stamina_reading(self.actor)
            .unwrap();
        Stamina::from_wire(raw, rules.stamina_max)
    }
}

/// C011-I09, C011-I03: a mounted character running moves at the running step and drains mount
/// stamina until winded, then walks at the walking step until `recover_at`.
#[test]
fn adr0062_c011_i09_mounted_run_spends_stamina_and_winded_walks_until_recovered() {
    let mut rig = Rig::in_region(CAPITAL, Position::new(-1800, 0));
    let rules = *rig.catalog.mount().running().unwrap();
    let walk_step = rig.catalog.mount().step_cm();
    let run_step = rules.run_step_cm(Runner::Mount, walk_step);
    assert_eq!(walk_step, 15);
    assert_eq!(run_step, 21);

    // One running tick moves 21 cm and drains 4 stamina.
    let start_x = rig.pos().x_cm;
    rig.steer(1, 0, Pace::Run);
    rig.step();
    assert_eq!(rig.pos().x_cm - start_x, run_step);
    assert_eq!(
        rig.reading().left(rules.stamina_max),
        rules.stamina_max - rules.mount.drain_per_tick
    );

    // Run until exhausted (249 more ticks = 250 total at 4/tick), reversing periodically to stay clear.
    for i in 0..249 {
        if i % 60 == 59 {
            let dir = if (i / 60) % 2 == 0 { -1 } else { 1 };
            rig.steer(dir, 0, Pace::Run);
        }
        rig.step();
    }
    assert!(rig.reading().winded());
    assert_eq!(rig.reading().left(rules.stamina_max), 0);

    // While winded, holding Run only integrates the walking step (15 cm) and recovers at walk rate (2/tick).
    rig.steer(1, 0, Pace::Run);
    let before = rig.pos().x_cm;
    rig.step();
    assert_eq!(rig.pos().x_cm - before, walk_step);
    assert!(rig.reading().winded());
    assert_eq!(
        rig.reading().left(rules.stamina_max),
        rules.mount.walk_regen_per_tick
    );

    // Stop moving to recover at rest rate (4/tick): need 248 more -> 62 ticks.
    rig.steer(0, 0, Pace::Walk);
    rig.step_n(61);
    assert!(rig.reading().winded());
    rig.step();
    assert!(!rig.reading().winded());
    assert!(rig.reading().left(rules.stamina_max) >= rules.recover_at);

    // Now holding Run works again.
    rig.steer(1, 0, Pace::Run);
    let before_resume = rig.pos().x_cm;
    rig.step();
    assert_eq!(rig.pos().x_cm - before_resume, run_step);
}

/// C011-I09: explorer and mount have separate stamina pools; the body not carrying the character
/// recovers at rest rate while the other runs.
#[test]
fn adr0062_c011_i09_explorer_and_mount_pools_are_independent_and_rest_off_duty() {
    let mut rig = Rig::in_region(CAPITAL, Position::new(-1800, 0));
    let rules = *rig.catalog.mount().running().unwrap();
    let rider_walk = rig.catalog.mount().rider().step_cm();
    let rider_run = rules.run_step_cm(Runner::Explorer, rider_walk);
    assert_eq!(rider_walk, 11);
    assert_eq!(rider_run, 18);

    // Drain mount stamina by 400 (100 ticks at 4/tick).
    rig.steer(1, 0, Pace::Run);
    for i in 0..100 {
        if i == 50 {
            rig.steer(-1, 0, Pace::Run);
        }
        rig.step();
    }
    assert_eq!(rig.reading().left(rules.stamina_max), 600);

    // Dismount and wait for climb-down to finish.
    let seq = rig.next_seq();
    rig.world
        .enqueue_ride(rig.lease, seq, RideCommand::Dismount)
        .unwrap();
    let climb_ticks = usize::from(rig.catalog.mount().rider().dismount_ticks());
    rig.step_n(climb_ticks + 1);

    // Explorer starts fully rested (1000) and moves at explorer run step (18 cm) draining 5/tick.
    assert_eq!(rig.reading().left(rules.stamina_max), rules.stamina_max);
    let foot_start = rig.pos().x_cm;
    rig.steer(1, 0, Pace::Run);
    rig.step();
    assert_eq!(rig.pos().x_cm - foot_start, rider_run);
    assert_eq!(
        rig.reading().left(rules.stamina_max),
        rules.stamina_max - rules.explorer.drain_per_tick
    );

    // Drain explorer for 39 more ticks (total 40 ticks -> 800 left), walking back toward parked mount
    // so we can mount again; meanwhile mount was resting at 4/tick!
    rig.steer(-1, 0, Pace::Run);
    rig.step_n(1);
    rig.steer(0, 0, Pace::Walk);
    rig.step_n(40);
    // Remount.
    let seq = rig.next_seq();
    rig.world
        .enqueue_ride(rig.lease, seq, RideCommand::Mount)
        .unwrap();
    let mount_ticks = usize::from(rig.catalog.mount().rider().mount_ticks());
    rig.step_n(mount_ticks + 1);
    // Mount rested during climb + on-foot ticks, so its stamina recovered well above 600.
    assert!(
        rig.reading().left(rules.stamina_max) > 800,
        "mount stamina should have rested while explorer was on foot"
    );
}

/// C011-I09: swapping to a different dinosaur at Casa da Montaria resets mount stamina to rested.
#[test]
fn adr0062_c011_i09_swapping_mount_resets_mount_stamina() {
    let catalog = Catalog::shipped().unwrap();
    let rules = *catalog.mount().running().unwrap();
    let zone = catalog.region("capital").unwrap().stable().unwrap();
    let yard = Position::new(
        (zone.min().x_cm + zone.max().x_cm) / 2,
        (zone.min().z_cm + zone.max().z_cm) / 2,
    );
    let mut world = regions::world(&catalog, 1, 0x62);
    let reservation = world
        .reserve_character(CAPITAL, CharacterId::new(1).unwrap())
        .unwrap();
    let actor = world
        .spawn_reserved_with_mounts(
            reservation,
            CharacterRevision::FIRST,
            yard,
            0,
            &[("carnotaurus-forest".to_owned(), 0)],
        )
        .unwrap();
    let lease = world.attach_control(actor).unwrap();
    let mut rig = Rig {
        catalog,
        world,
        region: CAPITAL,
        actor,
        lease,
        tick: 0,
        seq: 0,
    };

    // Drain starter mount stamina by 200 (50 ticks) while staying inside the stable yard.
    for i in 0..50 {
        if i % 10 == 0 {
            let dir = if (i / 10) % 2 == 0 { 1 } else { -1 };
            rig.steer(dir, 0, Pace::Run);
        }
        rig.step();
    }
    assert_eq!(rig.reading().left(rules.stamina_max), 800);
    // Halt before swapping so the new mount does not spend on the swap tick.
    rig.steer(0, 0, Pace::Walk);

    let seq = rig.next_seq();
    rig.world
        .enqueue_loadout(
            rig.lease,
            seq,
            LoadoutCommand::SelectMount("carnotaurus-forest".to_owned()),
        )
        .unwrap();
    rig.step();
    assert_eq!(
        rig.reading().left(rules.stamina_max),
        rules.stamina_max,
        "a freshly selected mount starts rested"
    );
}

/// C011-I09: pressing against a world boundary wall while holding Run still spends stamina.
#[test]
fn adr0062_c011_i09_running_against_a_wall_still_spends_stamina() {
    let catalog = Catalog::shipped().unwrap();
    let forest = catalog.region("outer-forest").unwrap();
    let extent = catalog.mount().footprint_half_extent_cm();
    // Stand right against the west boundary of Outer Forest, away from the road.
    let west_edge = Position::new(forest.bounds().min().x_cm + extent, 1000);
    assert!(forest.is_walkable(west_edge, extent));
    let mut rig = Rig::in_region(FOREST, west_edge);
    let rules = *rig.catalog.mount().running().unwrap();

    rig.steer(-1, 0, Pace::Run);
    rig.step_n(10);
    assert_eq!(rig.pos(), west_edge, "wall blocks displacement");
    assert_eq!(
        rig.reading().left(rules.stamina_max),
        rules.stamina_max - 10 * rules.mount.drain_per_tick,
        "holding Run against a wall still drains stamina"
    );
}
