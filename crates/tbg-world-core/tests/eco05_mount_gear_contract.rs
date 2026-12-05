//! ECO05 mount gear on a ridden dinosaur (ADR-0040): installed pieces add their modifiers once
//! over the individual's genetic stats, a gear change never heals, every landed hit wears the
//! ridden pieces by one point, a broken piece stops giving its bonuses at once, the saddle and
//! body armor variants are public, and the individual's genes and identity never change.

#[path = "support/regions.rs"]
mod regions;

use std::collections::BTreeMap;

use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, CharacterId, CharacterRevision, ClientSeq,
    CombatAction, ControlLease, EntityHandle, GearModifiers, GearPiece, MountIndividual, Position,
    RegionId, RosterEntry, Tick, WorldState, content::Catalog, genetics::CreatureGenetics,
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
            saddled: false,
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

fn piece(instance: u128, slot: u8, modifiers: GearModifiers, durability: u16) -> GearPiece {
    GearPiece {
        instance,
        slot,
        visual: 1,
        modifiers,
        durability,
        max_durability: 200,
        maintenance: 0,
    }
}

const SADDLE: GearModifiers = GearModifiers {
    hp: 10,
    damage: 0,
    defense: 2,
    speed_bps: 0,
};
const BARDING: GearModifiers = GearModifiers {
    hp: 15,
    damage: 0,
    defense: 12,
    speed_bps: -300,
};

struct Duel {
    world: WorldState,
    hunter: ControlLease,
    rider: EntityHandle,
    tick: u64,
    seq: u64,
}

impl Duel {
    fn step(&mut self) {
        self.tick += 1;
        self.world.step(FOREST, Tick::new(self.tick)).unwrap();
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
                        target: self.rider,
                    },
                    kind: AttackKind::Ranged,
                }],
                &mut |_| true,
            )
            .unwrap();
        step.attack_results[0].outcome
    }

    /// Shoot until one shot lands (the weapon's cadence spaces them).
    fn land(&mut self) {
        for _ in 0..200 {
            if self.shoot() == AttackOutcome::Applied {
                return;
            }
        }
        panic!("no shot landed");
    }

    fn rider(&self) -> (u16, u16, BTreeMap<u64, Vec<GearPiece>>) {
        let region = self.world.region(FOREST).unwrap();
        let view = region.entity_view(self.rider).unwrap();
        (view.hp, view.max_hp, region.mount_gear(self.rider).unwrap())
    }
}

#[test]
fn eco05_ridden_gear_adds_once_never_heals_and_wears_per_hit() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = regions::world(&catalog, 1, 0x4543_4f35);
    let meadow = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    let rider = admit(&mut world, 1, meadow, 501);
    let hunter_at = Position::new(meadow.x_cm - 500, meadow.z_cm);
    let hunter = admit(&mut world, 2, hunter_at, 502);
    let hunter = world.attach_control(hunter).unwrap();
    world.attach_control(rider).unwrap();
    let mut duel = Duel {
        world,
        hunter,
        rider,
        tick: 0,
        seq: 0,
    };
    // Past the arrival shields.
    for _ in 0..90 {
        duel.step();
    }
    let region = duel.world.region(FOREST).unwrap();
    let before = region.owned_mounts(rider).unwrap().remove(0);
    let (hp, max_hp, _) = duel.rider();
    assert_eq!(max_hp, before.natural.max_hp);
    assert_eq!(region.gear_visuals(rider), 0);

    // Installing gear raises the maximum once and never heals.
    let gear = BTreeMap::from([(501, vec![piece(1, 0, SADDLE, 200), piece(2, 2, BARDING, 1)])]);
    duel.world.set_mount_gear(rider, gear, false).unwrap();
    let (worn_hp, worn_max, _) = duel.rider();
    assert_eq!(worn_max, before.natural.max_hp + 25);
    assert_eq!(worn_hp, hp, "no free heal");
    let region = duel.world.region(FOREST).unwrap();
    let after = region.owned_mounts(rider).unwrap().remove(0);
    assert_eq!(after.stats.defense, before.natural.defense + 14);
    assert!(
        after.stats.step_cm < before.natural.step_cm,
        "barding slows"
    );
    let (a, b) = (after.individual, before.individual);
    assert_eq!(
        (a.instance, a.genetics, a.generation_version),
        (b.instance, b.genetics, b.generation_version),
        "genes and identity stay"
    );
    assert!(
        a.saddled && !b.saddled,
        "the installed saddle is the saddle"
    );
    assert_eq!(region.gear_visuals(rider), (1 << 2) | (1 << 5));

    // One landed hit wears every ridden piece by one: the barding breaks and gives nothing.
    duel.land();
    let (hit_hp, hit_max, gear) = duel.rider();
    let pieces = &gear[&501];
    assert_eq!(
        (pieces[0].durability, pieces[1].durability),
        (199, 0),
        "one point per hit"
    );
    assert_eq!(
        hit_max,
        before.natural.max_hp + 10,
        "the broken barding gives nothing"
    );
    assert!(hit_hp <= hit_max && hit_hp < worn_hp);
    let region = duel.world.region(FOREST).unwrap();
    let broken = region.owned_mounts(rider).unwrap().remove(0);
    assert_eq!(broken.stats.defense, before.natural.defense + 2);
    assert_eq!(
        region.gear_visuals(rider),
        (1 << 2) | (1 << 5),
        "a broken piece is still worn"
    );

    // Reinstalling the same piece and repair generation keeps the live wear.
    let stale = BTreeMap::from([(
        501,
        vec![piece(1, 0, SADDLE, 200), piece(2, 2, BARDING, 200)],
    )]);
    duel.world.set_mount_gear(rider, stale, false).unwrap();
    let (_, _, kept) = duel.rider();
    assert_eq!(
        (kept[&501][0].durability, kept[&501][1].durability),
        (199, 0)
    );
}
