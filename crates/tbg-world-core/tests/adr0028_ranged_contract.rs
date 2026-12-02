//! ADR-0028 ranged combat contract (Besta Tupi): medium-range shots work both
//! mounted and on foot, broadcast Shoot followed by Reload across the cooldown,
//! enforce line of sight through obstacles (not water), and are refused while
//! climbing or on cooldown.

use std::{fs, path::Path};

use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, CharacterId, CharacterRevision, ClientSeq,
    CombatAction, ControlLease, EntityAction, EntityHandle, EntityLife, Position, RegionActivation,
    RegionId, RegionRunId, RideCommand, Tick, WorldId, WorldState,
    content::{Catalog, ContentFile},
};

fn catalog() -> Catalog {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let manifest = fs::read(root.join("catalog.json")).unwrap();
    let paths = Catalog::definition_paths(&manifest).unwrap();
    let bytes = paths
        .each_ref()
        .map(|path| fs::read(root.join(path)).unwrap());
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
}

impl Rig {
    fn at(catalog: &Catalog, start: Position) -> Self {
        let forest = RegionId::new(2).unwrap();
        let mut world = WorldState::new(
            WorldId::FIRST,
            catalog,
            [
                RegionActivation {
                    region: RegionId::FIRST,
                    catalog_key: "capital",
                    run: RegionRunId::new(1).unwrap(),
                },
                RegionActivation {
                    region: forest,
                    catalog_key: "outer-forest",
                    run: RegionRunId::new(2).unwrap(),
                },
            ],
            19,
        )
        .unwrap();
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
        };
        // Step once so fauna territories populate their initial herds (same as ADR-0024).
        rig.step();
        rig
    }

    fn step(&mut self) {
        self.tick += 1;
        self.world.step(self.forest, Tick::new(self.tick)).unwrap();
    }

    fn combat(&mut self, target: EntityHandle, kind: AttackKind) -> AttackOutcome {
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
                    kind,
                }],
                &mut |_| true,
            )
            .unwrap();
        step.attack_results[0].outcome
    }

    fn dismount(&mut self) {
        self.seq += 1;
        self.world
            .enqueue_ride(
                self.lease,
                ClientSeq::new(self.seq).unwrap(),
                RideCommand::Dismount,
            )
            .unwrap();
        self.step();
    }

    fn action(&self) -> EntityAction {
        self.world
            .region(self.forest)
            .unwrap()
            .entity_view(self.actor)
            .unwrap()
            .action
    }

    fn nearest_fauna(&self) -> (EntityHandle, Position, u16) {
        let region = self.world.region(self.forest).unwrap();
        let me = region.entity_view(self.actor).unwrap().pose.position;
        region
            .project_view(self.actor, &[], &[])
            .unwrap()
            .into_iter()
            .filter(|view| {
                view.handle != self.actor
                    && view.life == EntityLife::Live
                    && view.content.key == "capybara"
            })
            .min_by_key(|view| {
                let dx = i64::from(view.pose.position.x_cm) - i64::from(me.x_cm);
                let dz = i64::from(view.pose.position.z_cm) - i64::from(me.z_cm);
                dx * dx + dz * dz
            })
            .map(|view| (view.handle, view.pose.position, view.hp))
            .expect("a live capybara in the meadow")
    }
}

#[test]
fn adr0028_mounted_and_on_foot_shots_apply_damage_and_broadcast_shoot_then_reload() {
    let catalog = catalog();
    let weapon = catalog.mount().weapon();
    let meadow = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    // Stand ~6 m west of the meadow center: outside melee reach, inside Besta Tupi 12 m range.
    let mut rig = Rig::at(&catalog, Position::new(meadow.x_cm - 600, meadow.z_cm));
    let (target, _, hp_before) = rig.nearest_fauna();

    // Melee is out of reach here, but Besta Tupi hits cleanly while mounted.
    assert_eq!(
        rig.combat(target, AttackKind::Melee),
        AttackOutcome::RuleRejected
    );
    assert_eq!(
        rig.combat(target, AttackKind::Ranged),
        AttackOutcome::Applied
    );

    let region = rig.world.region(rig.forest).unwrap();
    let hp_after = region.entity_view(target).unwrap().hp;
    assert_eq!(hp_after, hp_before.saturating_sub(weapon.damage_hp()));
    assert_eq!(rig.action(), EntityAction::Shoot);

    // Cooldown rejects an immediate second shot.
    assert_eq!(
        rig.combat(target, AttackKind::Ranged),
        AttackOutcome::RuleRejected
    );

    // Advance into the reload window and verify Reload is broadcast until cooldown finishes.
    let shoot_ticks = weapon.cooldown_ticks() - weapon.reload_ticks();
    for _ in 0..shoot_ticks {
        rig.step();
    }
    assert_eq!(rig.action(), EntityAction::Reload);

    for _ in 0..weapon.reload_ticks() {
        rig.step();
    }
    assert_eq!(rig.action(), EntityAction::None);

    // Begin dismounting: shooting while climbing is rejected.
    rig.dismount();
    assert_eq!(rig.action(), EntityAction::Dismounting);
    assert_eq!(
        rig.combat(target, AttackKind::Ranged),
        AttackOutcome::RuleRejected
    );

    // Finish dismounting onto foot.
    for _ in 0..catalog.mount().rider().dismount_ticks() {
        rig.step();
    }
    assert_eq!(rig.action(), EntityAction::None);

    // On foot: melee remains forbidden, Besta Tupi fires cleanly.
    let (target_on_foot, _, hp_foot_before) = rig.nearest_fauna();
    assert_eq!(
        rig.combat(target_on_foot, AttackKind::Melee),
        AttackOutcome::RuleRejected
    );
    assert_eq!(
        rig.combat(target_on_foot, AttackKind::Ranged),
        AttackOutcome::Applied
    );
    assert_eq!(rig.action(), EntityAction::Shoot);
    let hp_foot_after = rig
        .world
        .region(rig.forest)
        .unwrap()
        .entity_view(target_on_foot)
        .unwrap()
        .hp;
    assert_eq!(
        hp_foot_after,
        hp_foot_before.saturating_sub(weapon.damage_hp())
    );
}

#[test]
fn adr0028_shot_rejects_out_of_range_targets() {
    let catalog = catalog();
    let meadow = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    // 25 m west of the meadow center: clearly outside Besta Tupi 12 m range.
    let mut rig = Rig::at(&catalog, Position::new(meadow.x_cm - 2_500, meadow.z_cm));
    // Grab the encounter creature handle in outer-forest (far away at creature home).
    let creature = rig
        .world
        .region(rig.forest)
        .unwrap()
        .creature_handle()
        .unwrap();
    assert_eq!(
        rig.combat(creature, AttackKind::Ranged),
        AttackOutcome::RuleRejected
    );
}

#[test]
fn a_lethal_shot_keeps_its_target_and_weapon_in_the_recipient_view() {
    use tbg_world_core::LoadoutCommand;

    let catalog = catalog();
    let home = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("creature-home")
        .unwrap();
    let mut rig = Rig::at(&catalog, Position::new(home.x_cm - 200, home.z_cm));
    let region = rig.world.region(rig.forest).unwrap();
    let victim = region.creature_handle().unwrap();

    for _ in 0..5 {
        assert_eq!(
            rig.combat(victim, AttackKind::Ranged),
            AttackOutcome::Applied
        );
        let region = rig.world.region(rig.forest).unwrap();
        if region.entity_view(victim).is_err() {
            break;
        }
        let cooldown = catalog.mount().weapon().cooldown_ticks();
        for _ in 0..cooldown {
            rig.step();
        }
    }
    let region = rig.world.region(rig.forest).unwrap();
    assert!(region.entity_view(victim).is_err());
    assert!(region.creature_handle().is_none());
    let shot = region.entity_view(rig.actor).unwrap();
    let shot_sequence = shot.action_seq;
    assert!(matches!(
        shot.action,
        EntityAction::Shoot | EntityAction::DualAttack
    ));

    for command in [LoadoutCommand::Aim(None), LoadoutCommand::SelectWeapon(4)] {
        rig.seq += 1;
        rig.world
            .enqueue_loadout(rig.lease, ClientSeq::new(rig.seq).unwrap(), command)
            .unwrap();
    }
    rig.step();
    let region = rig.world.region(rig.forest).unwrap();
    let view = region.project_view(rig.actor, &[victim], &[]).unwrap();
    let shooter = view.iter().find(|row| row.handle == rig.actor).unwrap();
    assert_eq!(shooter.action_seq, shot_sequence);
    assert_eq!(shooter.aim_target, Some(victim));
    assert_eq!(shooter.weapon_id, 0);
    let corpse = view.iter().find(|row| row.handle == victim).unwrap();
    assert_eq!((corpse.life, corpse.hp), (EntityLife::Defeated, 0));

    for _ in 0..80 {
        rig.step();
    }
    let region = rig.world.region(rig.forest).unwrap();
    let view = region.project_view(rig.actor, &[victim], &[]).unwrap();
    assert!(view.iter().all(|row| row.handle != victim));
    assert_eq!(region.entity_view(rig.actor).unwrap().weapon_id, 4);
}
