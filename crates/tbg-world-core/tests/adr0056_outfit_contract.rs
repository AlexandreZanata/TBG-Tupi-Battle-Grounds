//! ADR-0056 human equipment in the simulation (decisions 3–5): worn pieces add defense, maximum
//! life and walking step to the explorer on foot only; mounted, every blow lands on the dinosaur
//! and wears nothing human. A new maximum never heals and a removal only clamps; a stored life
//! above the base survives a login that installs the outfit first. Each on-foot hit wears every
//! piece by one point, a defeat by a share of its durability; a broken piece stays worn and
//! gives nothing; installing the same piece again never restores live wear.

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, CharacterId, CharacterRevision, ClientSeq,
    CombatAction, ControlLease, DEFAULT_HUMAN_HP, EntityHandle, LifeEvent, MountIndividual,
    Position, RegionId, RideCommand, RosterEntry, Tick, WearModifiers, WorldState, WornPiece,
    content::Catalog,
    genetics::{CreatureGenetics, mitigate},
};

const FOREST: RegionId = match RegionId::new(2) {
    Some(id) => id,
    None => panic!("the forest is region 2"),
};

fn admit(world: &mut WorldState, id: u64, at: Position, instance: u64) -> EntityHandle {
    let roster = [RosterEntry {
        coat: "starter-mount".to_owned(),
        individual: MountIndividual {
            instance,
            genetics: CreatureGenetics::new(60, 55, 50, 45).unwrap(),
            generation_version: 1,
            saddled: true,
        },
        experience: 0,
        primary: true,
    }];
    let reservation = world
        .reserve_character(FOREST, CharacterId::new(id).unwrap())
        .unwrap();
    world
        .spawn_reserved_with_roster(reservation, CharacterRevision::FIRST, at, 0, &[], &roster)
        .unwrap()
}

/// A heavy cuirass and greaves: +17 life, +17 defense, −550 bps on the walking step.
fn heavy(durability: u16) -> Vec<WornPiece> {
    let piece = |instance, slot, hp, defense, speed_bps| WornPiece {
        instance,
        slot,
        visual: 1,
        dye: 0,
        modifiers: WearModifiers {
            hp,
            defense,
            speed_bps,
        },
        durability,
        max_durability: 100,
        maintenance: 0,
    };
    vec![piece(9001, 1, 11, 11, -400), piece(9002, 5, 6, 6, -150)]
}

struct Duel {
    world: WorldState,
    hunter: ControlLease,
    rider: ControlLease,
    tick: u64,
    seq: u64,
    events: Vec<LifeEvent>,
}

impl Duel {
    fn step(&mut self) {
        self.tick += 1;
        let step = self.world.step(FOREST, Tick::new(self.tick)).unwrap();
        self.events.extend(step.life_events);
    }

    fn ride(&mut self, command: RideCommand, ticks: u16) {
        self.seq += 1;
        self.world
            .enqueue_ride(self.rider, ClientSeq::new(self.seq).unwrap(), command)
            .unwrap();
        // A passing capybara at the meadow can trigger one 3-tick MOTION10 landing sidestep.
        for _ in 0..=(ticks + 10) {
            self.step();
            if self
                .world
                .region(FOREST)
                .unwrap()
                .entity_view(self.rider.entity())
                .unwrap()
                .climb_ticks_left
                == 0
            {
                break;
            }
        }
    }

    /// Land one shot and return the health it cost.
    fn land(&mut self) -> u16 {
        for _ in 0..200 {
            let before = self.shown().0;
            self.tick += 1;
            self.seq += 1;
            let step = self
                .world
                .step_with_combat(
                    FOREST,
                    Tick::new(self.tick),
                    &[CombatAction {
                        candidate: AttackCandidate {
                            lease: self.hunter,
                            seq: ClientSeq::new(self.seq).unwrap(),
                            target: self.rider.entity(),
                        },
                        kind: AttackKind::Ranged,
                    }],
                    &mut |_| true,
                )
                .unwrap();
            self.events.extend(step.life_events);
            if step.attack_results[0].outcome == AttackOutcome::Applied {
                return before - self.shown().0;
            }
        }
        panic!("no shot landed");
    }

    /// The shown body's health and maximum, the explorer's own maximum, and the step.
    fn shown(&self) -> (u16, u16, u16, i32) {
        let region = self.world.region(FOREST).unwrap();
        let view = region.entity_view(self.rider.entity()).unwrap();
        let (human, _) = region.life(self.rider.entity()).unwrap();
        let step = region.movement_step_cm(self.rider.entity()).unwrap();
        (view.hp, view.max_hp, human.max_hp, step)
    }

    fn durability(&self) -> Vec<u16> {
        let region = self.world.region(FOREST).unwrap();
        let (_, pieces) = region.outfit(self.rider.entity()).unwrap();
        pieces.iter().map(|p| p.durability).collect()
    }

    fn wear(&mut self, pieces: Vec<WornPiece>, revision: u32) {
        self.world
            .set_outfit(self.rider.entity(), pieces, revision)
            .unwrap();
    }
}

#[test]
fn adr0056_outfit_serves_the_explorer_on_foot_only_and_wears_without_healing() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = regions::world(&catalog, 1, 0x4144_5248);
    let meadow = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    let rider = admit(&mut world, 1, meadow, 701);
    let hunter = admit(
        &mut world,
        2,
        Position::new(meadow.x_cm - 500, meadow.z_cm),
        702,
    );
    let hunter = world.attach_control(hunter).unwrap();
    let rider = world.attach_control(rider).unwrap();
    let mut duel = Duel {
        world,
        hunter,
        rider,
        tick: 0,
        seq: 0,
        events: Vec::new(),
    };
    for _ in 0..90 {
        duel.step();
    }
    let rules = catalog.mount().rider();
    let (mount_hp, mount_max, _, mount_step) = duel.shown();

    // Mounted: the outfit raises the explorer's own maximum and nothing of the dinosaur's.
    duel.wear(heavy(100), 1);
    let (hp, max, human_max, step) = duel.shown();
    assert_eq!((hp, max, step), (mount_hp, mount_max, mount_step));
    assert_eq!(human_max, DEFAULT_HUMAN_HP + 17);
    duel.land();
    assert_eq!(duel.durability(), [100, 100], "the dinosaur took the blow");

    // On foot: a new maximum never heals; the walking step pays for the weight.
    duel.ride(RideCommand::Dismount, rules.dismount_ticks());
    let (hp, max, _, step) = duel.shown();
    assert_eq!((hp, max), (DEFAULT_HUMAN_HP, DEFAULT_HUMAN_HP + 17));
    assert_eq!(step, rules.step_cm() - 1, "−5.5% rounds to one centimetre");
    let healed = duel.world.heal(duel.rider.entity(), None, 500).unwrap();
    assert_eq!(healed, DEFAULT_HUMAN_HP + 17);

    // Defense mitigates the blow, and the hit wears each piece once.
    let armored = duel.land();
    assert_eq!(duel.durability(), [99, 99]);
    duel.wear(Vec::new(), 2);
    let (hp, max, _, step) = duel.shown();
    assert_eq!(max, DEFAULT_HUMAN_HP, "removal clamps");
    assert_eq!(hp, (DEFAULT_HUMAN_HP + 17 - armored).min(DEFAULT_HUMAN_HP));
    assert_eq!(step, rules.step_cm());
    let bare = duel.land();
    assert_eq!(armored, mitigate(bare, 17));

    // The same piece installed again keeps its live wear, whatever persistence last wrote.
    duel.wear(heavy(99), 3);
    duel.land();
    duel.wear(heavy(100), 4);
    assert_eq!(duel.durability(), [98, 98], "re-wearing never repairs");

    // A broken piece stays worn and gives nothing; the maximum drops and clamps.
    let mut fragile = heavy(98);
    fragile[0].durability = 1;
    fragile[0].maintenance = 1;
    duel.wear(fragile, 5);
    duel.land();
    let (hp, max, _, _) = duel.shown();
    assert_eq!(duel.durability(), [0, 97]);
    assert_eq!(max, DEFAULT_HUMAN_HP + 6);
    assert!(hp <= max);

    // A defeat by another explorer costs each piece 10% of its full durability.
    for _ in 0..200 {
        duel.land();
        if !duel.events.is_empty() {
            break;
        }
    }
    assert!(matches!(
        duel.events.as_slice(),
        [LifeEvent::HumanDefeated { .. }]
    ));
    let left = duel.durability();
    assert_eq!(left[0], 0);
    assert!(
        left[1] < 97 - 10,
        "every on-foot hit and the defeat wore it"
    );
}

#[test]
fn adr0056_a_login_installs_the_outfit_before_the_stored_life() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = regions::world(&catalog, 1, 0x4144_5249);
    let meadow = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    let reservation = world
        .reserve_character(FOREST, CharacterId::new(3).unwrap())
        .unwrap();
    let explorer = world
        .spawn_reserved_with_roster(reservation, CharacterRevision::FIRST, meadow, 0, &[], &[])
        .unwrap();
    world.set_outfit(explorer, heavy(100), 1).unwrap();
    world
        .set_life(explorer, DEFAULT_HUMAN_HP + 10, Default::default(), 0)
        .unwrap();
    let view = world.region(FOREST).unwrap().entity_view(explorer).unwrap();
    assert_eq!(
        (view.hp, view.max_hp),
        (DEFAULT_HUMAN_HP + 10, DEFAULT_HUMAN_HP + 17)
    );
}
