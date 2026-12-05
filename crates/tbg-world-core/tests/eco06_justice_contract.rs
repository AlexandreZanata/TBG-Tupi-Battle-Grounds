//! ECO06 criminality (CRIME-01..05): an unprovoked hit on a citizen makes the attacker an
//! Outsider for 600 s and keeps them in combat 30 s; the victim answers in self-defense
//! lawfully; an unlawful kill makes a Bandit for 1800 s; striking or killing a criminal is
//! lawful and counts for the justiceiro; criminal time runs down only while the explorer is
//! online, in the frontier and out of combat.

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, BANDIT_TICKS, CharacterId, CharacterRevision,
    ClientSeq, CombatAction, ControlLease, EntityHandle, INITIATOR_TAG_TICKS, MountIndividual,
    OUTSIDER_TICKS, Position, RegionId, Reputation, RosterEntry, Tick, WorldState,
    content::Catalog, genetics::CreatureGenetics,
};

const FOREST: RegionId = match RegionId::new(2) {
    Some(id) => id,
    None => panic!("the forest is region 2"),
};

fn admit(world: &mut WorldState, id: u64, at: Position) -> ControlLease {
    let roster = [RosterEntry {
        coat: "starter-mount".to_owned(),
        individual: MountIndividual {
            instance: 700 + id,
            genetics: CreatureGenetics::new(50, 50, 50, 50).unwrap(),
            generation_version: 1,
            saddled: true,
        },
        experience: 0,
        primary: true,
    }];
    let reservation = world
        .reserve_character(FOREST, CharacterId::new(id).unwrap())
        .unwrap();
    let handle = world
        .spawn_reserved_with_roster(reservation, CharacterRevision::FIRST, at, 0, &[], &roster)
        .unwrap();
    world.attach_control(handle).unwrap()
}

struct Field {
    world: WorldState,
    tick: u64,
    seq: u64,
}

impl Field {
    fn step(&mut self) {
        self.tick += 1;
        self.world.step(FOREST, Tick::new(self.tick)).unwrap();
    }

    fn shoot(&mut self, from: ControlLease, at: EntityHandle) -> AttackOutcome {
        self.tick += 1;
        self.seq += 1;
        let step = self
            .world
            .step_with_combat(
                FOREST,
                Tick::new(self.tick),
                &[CombatAction {
                    candidate: AttackCandidate {
                        lease: from,
                        seq: ClientSeq::new(self.seq).unwrap(),
                        target: at,
                    },
                    kind: AttackKind::Ranged,
                }],
                &mut |_| true,
            )
            .unwrap();
        step.attack_results[0].outcome
    }

    fn land(&mut self, from: ControlLease, at: EntityHandle) {
        for _ in 0..200 {
            if self.shoot(from, at) == AttackOutcome::Applied {
                return;
            }
        }
        panic!("no shot landed");
    }

    /// Land shots until the target explorer is down (dinosaur first, then the explorer).
    fn kill(&mut self, from: ControlLease, at: EntityHandle) {
        for _ in 0..400 {
            self.land(from, at);
            let region = self.world.region(FOREST).unwrap();
            if region.entity_view(at).unwrap().hp == 0 {
                return;
            }
        }
        panic!("the target never fell");
    }

    fn record(&self, who: ControlLease) -> tbg_world_core::Standing {
        self.world
            .region(FOREST)
            .unwrap()
            .standing(who.entity())
            .unwrap()
    }

    fn flags(&self, who: ControlLease) -> u8 {
        self.world
            .region(FOREST)
            .unwrap()
            .standing_flags(who.entity())
    }
}

#[test]
fn eco06_unlawful_blows_make_outsiders_and_bandits_and_time_is_served_online() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = regions::world(&catalog, 1, 0x4352_494d);
    let meadow = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    let a = admit(&mut world, 1, meadow);
    let b = admit(&mut world, 2, Position::new(meadow.x_cm - 500, meadow.z_cm));
    let c = admit(&mut world, 3, Position::new(meadow.x_cm, meadow.z_cm - 500));
    let mut field = Field {
        world,
        tick: 0,
        seq: 0,
    };
    for _ in 0..90 {
        field.step();
    }
    assert_eq!(field.record(a).reputation, Reputation::Citizen);

    // CRIME-01: an unprovoked hit on a citizen makes an Outsider in combat for 30 s.
    field.land(a, b.entity());
    let record = field.record(a);
    assert_eq!(record.reputation, Reputation::Outsider);
    assert!(
        record.remaining_ticks <= OUTSIDER_TICKS && record.remaining_ticks + 2 >= OUTSIDER_TICKS
    );
    assert_eq!(field.flags(a) & 0b11, 1, "shown as an Outsider");
    assert_ne!(field.flags(a) & (1 << 5), 0, "in combat as the initiator");
    assert!(u32::from(INITIATOR_TAG_TICKS) > 60);

    // CRIME-02: the victim answers in self-defense and stays a citizen.
    field.land(b, a.entity());
    assert_eq!(field.record(b).reputation, Reputation::Citizen);
    // Combat logging: the initiator who leaves mid-fight is still struck.
    field.world.detach_control(a).unwrap();
    field.land(b, a.entity());
    let a = field.world.attach_control(a.entity()).unwrap();

    // CRIME-03: an unlawful kill makes a Bandit (notoriety Procurado) for 1800 s.
    field.kill(a, b.entity());
    let bandit = field.record(a);
    assert_eq!(bandit.reputation, Reputation::Bandit);
    assert_eq!((bandit.streak_kills, bandit.illegal_kills), (1, 1));
    assert_eq!(bandit.notoriety(), 1);
    assert!(bandit.remaining_ticks <= BANDIT_TICKS && bandit.remaining_ticks + 2 >= BANDIT_TICKS);
    assert_eq!(field.record(b).pvp_deaths, 1);
    assert_eq!(
        field.record(b).reputation,
        Reputation::Citizen,
        "a victim is no criminal"
    );

    // CRIME-05: time runs down only while online, in the frontier and out of combat.
    let tagged = field.record(a).remaining_ticks;
    for _ in 0..700 {
        field.step();
    }
    let served = field.record(a).remaining_ticks;
    assert!(
        served < tagged && served > tagged - 700,
        "nothing served while in combat, then one tick per tick"
    );
    let a_binding = a.binding();
    field.world.detach_control(a).unwrap();
    for _ in 0..40 {
        field.step();
    }
    assert_eq!(
        field.record(a).remaining_ticks,
        served,
        "offline time does not count"
    );
    let a = field.world.attach_control(a.entity()).unwrap();
    assert_eq!(a.binding().character(), a_binding.character());

    // CRIME-04: striking and bringing down a criminal is lawful and counts for the justiceiro.
    field.kill(c, a.entity());
    let justiceiro = field.record(c);
    assert_eq!(justiceiro.reputation, Reputation::Citizen);
    assert_eq!(justiceiro.justice_kills, 1);
    assert_eq!(
        field.record(a).reputation,
        Reputation::Bandit,
        "death clears no record"
    );
}
