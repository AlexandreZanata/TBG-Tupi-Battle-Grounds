//! ADR-0049 contract: three starter species with their own base stats and Evolution forms,
//! three starter weapons, and the claw slot — an explorer may hold no weapon and fight with
//! the dinosaur alone, and a weapon that breaks leaves the hand until it is repaired.

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::content::Catalog;
use tbg_world_core::genetics::CreatureGenetics;
use tbg_world_core::{
    ArmedWeapon, AttackCandidate, AttackKind, AttackOutcome, CharacterId, CharacterRevision,
    ClientSeq, CombatAction, ControlLease, EntityHandle, EntityLife, LoadoutCommand,
    MountIndividual, Position, RegionId, RosterEntry, Tick, UNARMED, WorldState,
    mounted_shot_in_arc,
};

const CAPITAL: RegionId = RegionId::FIRST;

#[test]
fn adr0049_three_starters_follow_the_authored_balance() {
    let catalog = Catalog::shipped().unwrap();
    let mount = catalog.mount();
    let starters: Vec<_> = catalog
        .onboarding()
        .unwrap()
        .starter_mounts()
        .map(|s| (s.mount(), s.saddle()))
        .collect();
    assert_eq!(
        starters,
        [
            ("starter-mount", Some("raptor_saddle")),
            ("parasaurolophus", Some("parasaurolophus_saddle")),
            ("triceratops", Some("triceratops_saddle")),
        ]
    );
    // GAME-DESIGN §Onboarding (Proposed): HP, natural damage, defense, speed in cm/tick.
    let genetics = catalog.genetics().unwrap();
    let shared = (
        catalog.attack().tuning().damage_hp,
        genetics.mounts().defense(),
    );
    assert_eq!(
        (mount.max_hp(), shared.0, shared.1, mount.step_cm()),
        (100, 10, 4, 15)
    );
    for (key, hp, damage, defense, step, forms) in [
        ("parasaurolophus", 108, 10, 5, 14, [(100, 140), (300, 173)]),
        ("triceratops", 115, 9, 6, 13, [(100, 150), (300, 184)]),
    ] {
        let line = mount.stable_mount(key).unwrap();
        assert_eq!(
            (
                line.max_hp(),
                line.natural_damage_hp(),
                line.defense(),
                line.step_cm()
            ),
            (hp, Some(damage), Some(defense), step),
            "{key}"
        );
        let stages: Vec<_> = line
            .evolution()
            .iter()
            .map(|s| (s.experience(), s.max_hp()))
            .collect();
        assert_eq!(stages, forms, "{key} forms at 100 and 300 experience");
    }
    // The Raptor's forms and the advanced species are unchanged.
    let raptor: Vec<_> = mount.evolution().iter().map(|s| s.max_hp()).collect();
    assert_eq!(raptor, [130, 160]);
    for key in ["carnotaurus-forest", "ankylosaurus-moss"] {
        let line = mount.stable_mount(key).unwrap();
        assert!(
            line.evolution().is_empty() && line.defense().is_none(),
            "{key}"
        );
    }
    // Three starter weapons of equal sustained damage (6.67 HP/s at 20 Hz).
    let weapons: Vec<_> = catalog
        .onboarding()
        .unwrap()
        .starter_weapons()
        .map(|s| s.weapon())
        .collect();
    assert_eq!(
        weapons,
        ["arco-explorador", "besta-aprendiz", "bacamarte-aprendiz"]
    );
    for key in weapons {
        let w = mount
            .weapons()
            .into_iter()
            .find(|w| w.key() == key)
            .unwrap();
        assert_eq!(
            u32::from(w.damage_hp()) * 60,
            u32::from(w.cooldown_ticks()) * 20,
            "{key}"
        );
    }
}

fn individual(instance: u64) -> MountIndividual {
    MountIndividual {
        instance,
        genetics: CreatureGenetics::new(50, 50, 50, 50).unwrap(),
        generation_version: 1,
        saddled: true,
    }
}

#[test]
fn adr0049_each_species_evolves_along_its_own_line() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = regions::world(&catalog, 1, 0x5442_4749);
    let pads = [
        "plaza-spawn-n",
        "plaza-spawn-nw",
        "plaza-spawn-ne",
        "plaza-spawn-sw",
    ];
    let mut shown = Vec::new();
    for (id, key, experience) in [
        (1, "parasaurolophus", 0),
        (2, "parasaurolophus", 300),
        (3, "triceratops", 300),
        (4, "carnotaurus-forest", 300),
    ] {
        let reservation = world
            .reserve_character(CAPITAL, CharacterId::new(id).unwrap())
            .unwrap();
        let handle = world
            .spawn_reserved_with_roster(
                reservation,
                CharacterRevision::FIRST,
                catalog
                    .region("capital")
                    .unwrap()
                    .spawn_pad_position(pads[usize::try_from(id).unwrap() % pads.len()])
                    .unwrap(),
                0,
                &[],
                &[RosterEntry {
                    coat: key.to_owned(),
                    individual: individual(id),
                    experience,
                    primary: true,
                }],
            )
            .unwrap();
        let region = world.region(CAPITAL).unwrap();
        let view = region.entity_view(handle).unwrap();
        let owned = region.owned_mounts(handle).unwrap().remove(0);
        shown.push((
            view.content.key.to_owned(),
            owned.stats.damage,
            owned.stats.defense,
        ));
    }
    let keys: Vec<_> = shown.iter().map(|(key, _, _)| key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "parasaurolophus",
            "parasaurolophus-alpha",
            "triceratops-alpha",
            "carnotaurus-forest"
        ]
    );
    // Same genes and experience: the Triceratops hits softer and guards harder.
    assert!(shown[2].1 < shown[1].1, "natural damage {shown:?}");
    assert!(shown[2].2 > shown[1].2, "defense {shown:?}");
}

struct Rig {
    world: WorldState,
    forest: RegionId,
    actor: EntityHandle,
    lease: ControlLease,
    tick: u64,
    seq: u64,
}

impl Rig {
    fn new(catalog: &Catalog) -> Self {
        let forest = RegionId::new(2).unwrap();
        let meadow = catalog
            .region("outer-forest")
            .unwrap()
            .spawn_pad_position("capybara-meadow")
            .unwrap();
        let mut world = regions::world(catalog, 1, 0x5442_4750);
        // Outside melee reach, inside crossbow range (ADR-0028 geometry).
        let start = Position::new(meadow.x_cm - 600, meadow.z_cm);
        let actor = world
            .spawn_character(
                forest,
                CharacterId::new(9).unwrap(),
                CharacterRevision::FIRST,
                start,
            )
            .unwrap();
        let lease = world.attach_control(actor).unwrap();
        let mut rig = Self {
            world,
            forest,
            actor,
            lease,
            tick: 0,
            seq: 0,
        };
        rig.step();
        rig
    }

    fn step(&mut self) {
        self.tick += 1;
        self.world.step(self.forest, Tick::new(self.tick)).unwrap();
    }

    fn arm(&mut self, slot: u8) {
        self.seq += 1;
        self.world
            .enqueue_loadout(
                self.lease,
                ClientSeq::new(self.seq).unwrap(),
                LoadoutCommand::Arm(slot),
            )
            .unwrap();
        self.step();
    }

    fn armed(&self) -> u8 {
        let region = self.world.region(self.forest).unwrap();
        region.arsenal(self.actor).unwrap().unwrap().1
    }

    fn shoot_nearest(&mut self, aim_rear_permille: u16) -> AttackOutcome {
        let region = self.world.region(self.forest).unwrap();
        let pose = region.entity_view(self.actor).unwrap().pose;
        let target = region
            .project_view(self.actor, &[], &[])
            .unwrap()
            .into_iter()
            .filter(|v| {
                v.handle != self.actor
                    && v.life == EntityLife::Live
                    && v.content.key == "capybara"
                    && mounted_shot_in_arc(pose, v.pose.position, aim_rear_permille)
            })
            .min_by_key(|v| {
                let dx = i64::from(v.pose.position.x_cm - pose.position.x_cm);
                let dz = i64::from(v.pose.position.z_cm - pose.position.z_cm);
                dx * dx + dz * dz
            })
            .expect("a live capybara in the meadow")
            .handle;
        self.tick += 1;
        self.seq += 1;
        let action = CombatAction {
            candidate: AttackCandidate {
                lease: self.lease,
                seq: ClientSeq::new(self.seq).unwrap(),
                target,
            },
            kind: AttackKind::Ranged,
        };
        self.world
            .step_with_combat(self.forest, Tick::new(self.tick), &[action], &mut |_| true)
            .unwrap()
            .attack_results[0]
            .outcome
    }
}

fn crossbow(instance: u128, durability: u16) -> ArmedWeapon {
    ArmedWeapon {
        instance,
        weapon_id: 0,
        upgrade: 0,
        durability,
        max_durability: 1200,
        maintenance: 0,
    }
}

#[test]
fn adr0049_the_claw_slot_holds_no_weapon_and_a_broken_one_leaves_the_hand() {
    let catalog = Catalog::shipped().unwrap();
    let aim = catalog.mount().rider().mounted_aim_rear_permille();
    let mut rig = Rig::new(&catalog);
    rig.world
        .set_arsenal(rig.actor, vec![crossbow(7, 1), crossbow(9, 1200)])
        .unwrap();
    assert_eq!(rig.armed(), 0);

    // The claw: no weapon in hand, so a target beyond the dinosaur's reach cannot be shot.
    rig.arm(UNARMED);
    assert_eq!(rig.armed(), UNARMED);
    assert_eq!(rig.shoot_nearest(aim), AttackOutcome::RuleRejected);
    // A belt reload keeps the explorer's choice of holding nothing.
    rig.world
        .set_arsenal(rig.actor, vec![crossbow(7, 1), crossbow(9, 1200)])
        .unwrap();
    assert_eq!(rig.armed(), UNARMED);

    // The last point of durability: the shot lands and the broken weapon is put away.
    rig.arm(0);
    assert_eq!(rig.shoot_nearest(aim), AttackOutcome::Applied);
    assert_eq!(rig.armed(), UNARMED, "a broken weapon leaves the hand");
    // It cannot be taken back out until repaired; the working one can.
    rig.arm(0);
    assert_eq!(rig.armed(), UNARMED);
    rig.arm(1);
    assert_eq!(rig.armed(), 1);
    // A repair (new generation) makes it usable again.
    let repaired = ArmedWeapon {
        maintenance: 1,
        ..crossbow(7, 1200)
    };
    rig.world
        .set_arsenal(rig.actor, vec![repaired, crossbow(9, 1200)])
        .unwrap();
    rig.arm(0);
    assert_eq!(rig.armed(), 0);
}
