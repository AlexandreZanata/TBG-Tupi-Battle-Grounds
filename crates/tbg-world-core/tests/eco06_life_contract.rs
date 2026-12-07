//! ECO06 independent life (LIFE-01..05): the explorer and each dinosaur keep their own health.
//! A mounted explorer's wounds go to the dinosaur; mounting and dismounting never heal; a
//! dinosaur brought to zero falls, is incapacitated, and throws its rider clear alive with
//! the explorer's own health and no overflow; a fallen dinosaur cannot be healed or ridden; a
//! defeated explorer starts a new life at full health while the dinosaur stays as it was, and
//! only the stable's recovery stands it up again with the health the authority grants.

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, CharacterId, CharacterRevision, ClientSeq,
    CombatAction, ControlLease, DEFAULT_HUMAN_HP, EntityHandle, LifeEvent, MountHealth,
    MountIndividual, Position, RegionId, RideCommand, RosterEntry, Tick, WorldState,
    content::Catalog, genetics::CreatureGenetics,
};

const FOREST: RegionId = match RegionId::new(2) {
    Some(id) => id,
    None => panic!("the forest is region 2"),
};
const INSTANCE: u64 = 601;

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

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.step();
        }
    }

    fn ride(&mut self, command: RideCommand) {
        self.seq += 1;
        self.world
            .enqueue_ride(self.rider, ClientSeq::new(self.seq).unwrap(), command)
            .unwrap();
        self.step();
    }

    fn shoot(&mut self) -> AttackOutcome {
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
        step.attack_results[0].outcome
    }

    fn land(&mut self) {
        for _ in 0..200 {
            if self.shoot() == AttackOutcome::Applied {
                return;
            }
        }
        panic!("no shot landed");
    }

    /// The entity's live health and the explorer's and dinosaur's pools.
    fn health(&self) -> (u16, u16, u16, MountHealth) {
        let region = self.world.region(FOREST).unwrap();
        let view = region.entity_view(self.rider.entity()).unwrap();
        let (human, mounts) = region.life(self.rider.entity()).unwrap();
        (view.hp, view.max_hp, human.hp, mounts[&INSTANCE])
    }
}

#[test]
fn eco06_mount_absorbs_falls_and_never_heals_while_the_explorer_lives_apart() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = regions::world(&catalog, 1, 0x4543_4f36);
    let meadow = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    let rider = admit(&mut world, 1, meadow, INSTANCE);
    let hunter = admit(
        &mut world,
        2,
        Position::new(meadow.x_cm - 500, meadow.z_cm),
        602,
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
    duel.wait(90);
    let (hp, max, human, _) = duel.health();
    assert_eq!(hp, max, "the dinosaur starts whole");
    assert_eq!(human, DEFAULT_HUMAN_HP, "LIFE-01: 120 for the explorer");
    assert_ne!(max, DEFAULT_HUMAN_HP, "two different bodies");

    // LIFE-02: a mounted explorer's wound goes to the dinosaur.
    duel.land();
    let (wounded, _, human, pool) = duel.health();
    assert!(wounded < max);
    assert_eq!(human, DEFAULT_HUMAN_HP, "the explorer is untouched");
    assert_eq!(pool.hp, Some(wounded));

    // LIFE-03: dismounting and mounting move between bodies and heal neither.
    let rules = catalog.mount().rider();
    duel.ride(RideCommand::Dismount);
    duel.wait(u32::from(rules.dismount_ticks()) + 1);
    let (shown, shown_max, _, pool) = duel.health();
    assert_eq!(
        (shown, shown_max),
        (DEFAULT_HUMAN_HP, DEFAULT_HUMAN_HP),
        "on foot"
    );
    assert_eq!(
        pool.hp,
        Some(wounded),
        "the parked dinosaur keeps its wound"
    );
    duel.ride(RideCommand::Mount);
    duel.wait(u32::from(rules.mount_ticks()) + 1);
    let (remounted, remounted_max, _, _) = duel.health();
    assert_eq!((remounted, remounted_max), (wounded, max), "no free heal");

    // LIFE-04: at zero the dinosaur falls; the rider lands alive, with no overflow.
    for _ in 0..100 {
        duel.land();
        if !duel.events.is_empty() {
            break;
        }
    }
    let fell = LifeEvent::MountIncapacitated {
        character: CharacterId::new(1).unwrap(),
        instance: INSTANCE,
        by: Some(CharacterId::new(2).unwrap()),
    };
    assert_eq!(duel.events, vec![fell], "attributed once");
    duel.events.clear();
    let (on_foot, foot_max, human, pool) = duel.health();
    assert_eq!((on_foot, foot_max), (DEFAULT_HUMAN_HP, DEFAULT_HUMAN_HP));
    assert_eq!(human, DEFAULT_HUMAN_HP);
    assert_eq!(
        pool,
        MountHealth {
            hp: Some(0),
            incapacitated: true
        }
    );
    // A fallen dinosaur is neither ridden nor healed.
    duel.ride(RideCommand::Mount);
    assert_eq!(duel.health().0, DEFAULT_HUMAN_HP, "still on foot");
    assert!(
        duel.world
            .heal(duel.rider.entity(), Some(INSTANCE), 100)
            .is_err()
    );

    // Now the blows reach the explorer, whose own healing is capped at their maximum.
    duel.land();
    let (hurt, _, human, _) = duel.health();
    assert!(hurt < DEFAULT_HUMAN_HP && human == hurt);
    let healed = duel.world.heal(duel.rider.entity(), None, 500).unwrap();
    assert_eq!(healed, DEFAULT_HUMAN_HP, "never above the maximum");

    // LIFE-05: the explorer's defeat is a new life at full health; the dinosaur stays fallen.
    for _ in 0..200 {
        duel.land();
        if !duel.events.is_empty() {
            break;
        }
    }
    assert_eq!(duel.events.len(), 1);
    assert!(matches!(
        duel.events[0],
        LifeEvent::HumanDefeated {
            character,
            life: 0,
            by,
            risk: tbg_world_core::RiskTier::Yellow,
            ..
        } if character == CharacterId::new(1).unwrap() && by == Some(CharacterId::new(2).unwrap())
    ));
    duel.wait(250);
    let (revision, home) = duel.world.respawn_destination(duel.rider.entity()).unwrap();
    let slot = duel
        .world
        .reserve_character(home.region, CharacterId::new(1).unwrap())
        .unwrap();
    let (reborn, _) = duel
        .world
        .move_reserved_character(
            duel.rider.entity(),
            slot,
            revision.checked_next().unwrap(),
            home.position,
        )
        .unwrap();
    let capital = duel.world.region(home.region).unwrap();
    let view = capital.entity_view(reborn).unwrap();
    let (human, mounts) = capital.life(reborn).unwrap();
    assert_eq!((view.hp, human.hp), (DEFAULT_HUMAN_HP, DEFAULT_HUMAN_HP));
    assert_eq!(capital.lives(reborn), 1, "a new life");
    assert_eq!(
        mounts[&INSTANCE],
        MountHealth {
            hp: Some(0),
            incapacitated: true
        },
        "death heals no dinosaur"
    );

    // Only the stable's recovery stands it up, with exactly the health it grants.
    duel.world.recover_mount(reborn, INSTANCE, 40).unwrap();
    let capital = duel.world.region(home.region).unwrap();
    let view = capital.entity_view(reborn).unwrap();
    assert_eq!(view.hp, 40, "ridden again, not healed to full");
    assert!(duel.world.recover_mount(reborn, INSTANCE, 40).is_err());
}
