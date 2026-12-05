//! ECO04 individual weapons in combat: the armed instance fires with its upgraded damage, one
//! authoritative shot wears it by one point, a broken weapon cannot fire while it stays
//! owned and armed, two weapons of one model are two instances, and reloading the belt keeps
//! live wear unless a repair raised the instance's repair generation.

#[path = "support/regions.rs"]
mod regions;

use std::{fs, path::Path};

use tbg_world_core::{
    ArmedWeapon, AttackCandidate, AttackKind, AttackOutcome, CharacterId, CharacterRevision,
    ClientSeq, CombatAction, ControlLease, EntityHandle, EntityLife, LoadoutCommand, Position,
    RegionId, Tick, WorldState,
    content::{Catalog, ContentFile},
    mounted_shot_in_arc, upgraded_damage,
};

fn catalog() -> Catalog {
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
    Catalog::load(&manifest, &files).unwrap()
}

struct Rig {
    world: WorldState,
    forest: RegionId,
    actor: EntityHandle,
    lease: ControlLease,
    tick: u64,
    seq: u64,
    /// The mounted rider's rear aim limit (ADR-0030): only targets inside it can be shot.
    aim_rear_permille: u16,
}

impl Rig {
    fn at(catalog: &Catalog, start: Position) -> Self {
        let forest = RegionId::new(2).unwrap();
        let mut world = regions::world(catalog, 1, 19);
        let actor = world
            .spawn_character(
                forest,
                CharacterId::new(11).unwrap(),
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
            aim_rear_permille: catalog.mount().rider().mounted_aim_rear_permille(),
        };
        rig.step();
        rig
    }

    fn step(&mut self) {
        self.tick += 1;
        self.world.step(self.forest, Tick::new(self.tick)).unwrap();
    }

    fn rest(&mut self, ticks: u16) {
        for _ in 0..ticks {
            self.step();
        }
    }

    fn shoot(&mut self, target: EntityHandle) -> AttackOutcome {
        self.tick += 1;
        self.seq += 1;
        let step = self
            .world
            .step_with_combat(
                self.forest,
                Tick::new(self.tick),
                &[CombatAction {
                    candidate: AttackCandidate {
                        lease: self.lease,
                        seq: ClientSeq::new(self.seq).unwrap(),
                        target,
                    },
                    kind: AttackKind::Ranged,
                }],
                &mut |_| true,
            )
            .unwrap();
        step.attack_results[0].outcome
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

    fn belt(&self) -> (Vec<ArmedWeapon>, u8) {
        self.world
            .region(self.forest)
            .unwrap()
            .arsenal(self.actor)
            .unwrap()
            .expect("the actor carries instances")
    }

    fn hp(&self, target: EntityHandle) -> u16 {
        self.world
            .region(self.forest)
            .unwrap()
            .entity_view(target)
            .unwrap()
            .hp
    }

    fn capybara(&self) -> EntityHandle {
        let region = self.world.region(self.forest).unwrap();
        let pose = region.entity_view(self.actor).unwrap().pose;
        let me = pose.position;
        // ADR-0044 moves fleeing herds differently, so the nearest one may stand behind
        // the rider: take the nearest the mounted rider can aim at.
        region
            .project_view(self.actor, &[], &[])
            .unwrap()
            .into_iter()
            .filter(|v| {
                v.handle != self.actor
                    && v.life == EntityLife::Live
                    && v.content.key == "capybara"
                    && mounted_shot_in_arc(pose, v.pose.position, self.aim_rear_permille)
            })
            .min_by_key(|v| {
                let dx = i64::from(v.pose.position.x_cm) - i64::from(me.x_cm);
                let dz = i64::from(v.pose.position.z_cm) - i64::from(me.z_cm);
                dx * dx + dz * dz
            })
            .map(|v| v.handle)
            .expect("a live capybara in the meadow")
    }
}

fn crossbow(instance: u128, upgrade: u8, durability: u16, maintenance: u32) -> ArmedWeapon {
    ArmedWeapon {
        instance,
        weapon_id: 0,
        upgrade,
        durability,
        max_durability: 120,
        maintenance,
    }
}

#[test]
fn eco04_the_armed_instance_fires_with_its_own_upgrade_and_wears_per_shot() {
    let catalog = catalog();
    let base = catalog.mount().weapon();
    let meadow = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    // Outside melee reach, inside Besta Tupi range (ADR-0028 geometry).
    let mut rig = Rig::at(&catalog, Position::new(meadow.x_cm - 600, meadow.z_cm));
    // Two crossbows of the same model: an upgraded one about to break and a fresh one.
    rig.world
        .set_arsenal(
            rig.actor,
            vec![crossbow(7, 2, 1, 0), crossbow(9, 0, 120, 0)],
        )
        .unwrap();
    let (belt, armed) = rig.belt();
    assert_eq!((belt.len(), armed), (2, 0));
    assert_ne!(belt[0].instance, belt[1].instance);

    let target = rig.capybara();
    let before = rig.hp(target);
    assert_eq!(rig.shoot(target), AttackOutcome::Applied);
    assert_eq!(
        before - rig.hp(target),
        upgraded_damage(base.damage_hp(), 2),
        "the +2 crossbow hits harder than its model"
    );
    let (belt, _) = rig.belt();
    assert_eq!((belt[0].durability, belt[1].durability), (0, 120));

    // Broken: still owned and armed, but it cannot fire.
    rig.rest(base.cooldown_ticks());
    let target = rig.capybara();
    assert_eq!(rig.shoot(target), AttackOutcome::RuleRejected);
    assert_eq!(rig.belt().0.len(), 2);

    // The other instance of the same model fires at base damage and wears on its own.
    rig.arm(1);
    let target = rig.capybara();
    let before = rig.hp(target);
    assert_eq!(rig.shoot(target), AttackOutcome::Applied);
    assert_eq!(before - rig.hp(target), base.damage_hp().min(before));
    let (belt, armed) = rig.belt();
    assert_eq!((armed, belt[0].durability, belt[1].durability), (1, 0, 119));

    // A reload from storage keeps live wear; a repair (new generation) restores durability.
    rig.world
        .set_arsenal(
            rig.actor,
            vec![crossbow(7, 2, 1, 0), crossbow(9, 0, 120, 0)],
        )
        .unwrap();
    let (belt, armed) = rig.belt();
    assert_eq!((armed, belt[0].durability, belt[1].durability), (1, 0, 119));
    rig.world
        .set_arsenal(
            rig.actor,
            vec![crossbow(7, 2, 120, 1), crossbow(9, 0, 120, 0)],
        )
        .unwrap();
    assert_eq!(rig.belt().0[0].durability, 120);
}
