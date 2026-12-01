//! ADR-0027 riding contract (C011-R1–R7): dismounting leaves a parked mount
//! and puts the rider on foot with its own movement; mounting needs reach
//! and restores the form where the mount stood; riders on foot cannot strike
//! or use passages; climbs hold the character still; a rider that leaves
//! takes its parked mount with it.

use std::{fs, path::Path};

use tbg_world_core::{
    AttackCandidate, AttackOutcome, CharacterId, CharacterRevision, ClientSeq, ControlLease,
    Direction, EntityAction, EntityHandle, EntityLife, EntityView, Position, RegionActivation,
    RegionId, RegionRunId, RideCommand, Tick, WorldError, WorldId, WorldState,
    content::{Catalog, ContentFile, DefinitionKind},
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
    passages: usize,
}

impl Rig {
    fn new(catalog: &Catalog, experience: u32) -> Self {
        // An open spot west of the meadow, clear of the herd and the ponds.
        let meadow = catalog
            .region("outer-forest")
            .unwrap()
            .spawn_pad_position("capybara-meadow")
            .unwrap();
        Self::at(
            catalog,
            experience,
            Position::new(meadow.x_cm - 1_500, meadow.z_cm),
        )
    }

    fn at(catalog: &Catalog, experience: u32, start: Position) -> Self {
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
            7,
        )
        .unwrap();
        let actor = world
            .spawn_experienced_character(
                forest,
                CharacterId::new(9).unwrap(),
                CharacterRevision::FIRST,
                start,
                experience,
            )
            .unwrap();
        let lease = world.attach_control(actor).unwrap();
        Self {
            world,
            forest,
            actor,
            lease,
            tick: 0,
            seq: 0,
            passages: 0,
        }
    }

    fn step(&mut self) -> Vec<Result<(), WorldError>> {
        self.tick += 1;
        let step = self.world.step(self.forest, Tick::new(self.tick)).unwrap();
        self.passages += step.passage_entries.len();
        step.movement_results
            .into_iter()
            .map(|result| result.resolution)
            .collect()
    }

    fn ride(&mut self, command: RideCommand) -> Result<(), WorldError> {
        self.seq += 1;
        self.world
            .enqueue_ride(self.lease, ClientSeq::new(self.seq).unwrap(), command)
            .unwrap();
        self.step().pop().unwrap()
    }

    fn hold(&mut self, x: i8, z: i8, ticks: u32) {
        self.seq += 1;
        self.world
            .enqueue_movement(
                self.lease,
                ClientSeq::new(self.seq).unwrap(),
                Direction::new(x, z).unwrap(),
            )
            .unwrap();
        for _ in 0..ticks {
            self.step();
        }
    }

    fn me(&self) -> EntityView<'_> {
        self.world
            .region(self.forest)
            .unwrap()
            .entity_view(self.actor)
            .unwrap()
    }

    fn parked(&self) -> Vec<EntityView<'_>> {
        self.world
            .region(self.forest)
            .unwrap()
            .project_view(self.actor, &[], &[])
            .unwrap()
            .into_iter()
            .filter(|view| view.life == EntityLife::Parked)
            .collect()
    }

    fn wait(&mut self, ticks: u16) {
        for _ in 0..ticks {
            self.step();
        }
    }
}

#[test]
fn r1_dismounting_parks_the_mount_and_puts_the_rider_on_foot() {
    let catalog = catalog();
    let rider = catalog.mount().rider();
    let mut rig = Rig::new(&catalog, 0);
    let start = rig.me().pose.position;

    assert_eq!(rig.ride(RideCommand::Dismount), Ok(()));
    // R5: the climb holds the character still and shows on its row.
    assert_eq!(rig.me().action, EntityAction::Dismounting);
    assert_eq!(rig.me().content.kind, DefinitionKind::Mount);
    rig.hold(1, 0, 3);
    assert_eq!(
        rig.me().pose.position,
        start,
        "no movement while climbing down"
    );
    rig.wait(rider.dismount_ticks());

    let me = rig.me();
    assert_eq!(me.content.kind, DefinitionKind::Rider);
    assert_eq!(me.content.key, rider.key());
    assert_eq!(me.action, EntityAction::None);
    // Facing north (+Z), the mount's left is +X (east, ART-007 axes).
    assert_eq!(
        me.pose.position,
        Position::new(start.x_cm + rider.dismount_offset_cm(), start.z_cm)
    );
    let parked = rig.parked();
    assert_eq!(parked.len(), 1);
    assert_eq!(parked[0].pose.position, start);
    assert_eq!(parked[0].content.kind, DefinitionKind::Mount);
    assert_eq!(parked[0].content.key, catalog.mount().key());

    // R2: on foot the rider moves with its own step.
    let landed = rig.me().pose.position;
    rig.hold(1, 0, 4);
    assert_eq!(
        rig.me().pose.position.x_cm - landed.x_cm,
        4 * rider.step_cm()
    );
}

#[test]
fn r3_mounting_needs_reach_and_restores_the_form_where_the_mount_stood() {
    let catalog = catalog();
    let rider = catalog.mount().rider();
    // Enough experience for the adult form.
    let mut rig = Rig::new(&catalog, 150);
    let form = rig.me().content.key.to_owned();
    assert_ne!(form, catalog.mount().key(), "the adult form rides");
    rig.ride(RideCommand::Dismount).unwrap();
    rig.wait(rider.dismount_ticks());
    let parked = rig.parked()[0].pose;
    assert_eq!(
        rig.parked()[0].content.key,
        form,
        "the parked mount keeps the form"
    );

    // Out of reach: refused. ADR-0030 Space Blocking slides smoothly around the
    // solid parked mount instead of clipping through its body (~10 extra ticks).
    rig.hold(-1, 0, 52);
    assert_eq!(rig.ride(RideCommand::Mount), Err(WorldError::InvalidRide));
    // Back within reach: the rider climbs, then rides where the mount stood.
    rig.hold(1, 0, 52);
    rig.hold(0, 0, 1);
    assert_eq!(rig.ride(RideCommand::Mount), Ok(()));
    assert_eq!(rig.me().action, EntityAction::Mounting);
    assert_eq!(rig.me().content.kind, DefinitionKind::Rider);
    rig.wait(rider.mount_ticks());
    let me = rig.me();
    assert_eq!(me.content.kind, DefinitionKind::Mount);
    assert_eq!(me.content.key, form);
    assert_eq!(me.pose, parked);
    assert!(rig.parked().is_empty(), "the parked mount is ridden again");
}

#[test]
fn r4_requests_out_of_turn_are_refused() {
    let catalog = catalog();
    let rider = catalog.mount().rider();
    let mut rig = Rig::new(&catalog, 0);
    assert_eq!(rig.ride(RideCommand::Mount), Err(WorldError::InvalidRide));
    assert_eq!(rig.ride(RideCommand::Dismount), Ok(()));
    assert_eq!(
        rig.ride(RideCommand::Dismount),
        Err(WorldError::InvalidRide)
    );
    rig.wait(rider.dismount_ticks());
    assert_eq!(
        rig.ride(RideCommand::Dismount),
        Err(WorldError::InvalidRide)
    );
}

#[test]
fn r6_a_rider_on_foot_cannot_strike() {
    let catalog = catalog();
    let rider = catalog.mount().rider();
    let mut rig = Rig::new(&catalog, 0);
    rig.ride(RideCommand::Dismount).unwrap();
    rig.wait(rider.dismount_ticks());
    // The nearest capybara, wherever it grazes: on foot every strike is refused.
    let target = rig
        .world
        .region(rig.forest)
        .unwrap()
        .project_view(rig.actor, &[], &[])
        .unwrap()
        .into_iter()
        .find(|view| view.content.key == "capybara")
        .map(|view| view.handle)
        .unwrap();
    rig.tick += 1;
    let step = rig
        .world
        .step_with_attacks(
            rig.forest,
            Tick::new(rig.tick),
            &[AttackCandidate {
                lease: rig.lease,
                seq: ClientSeq::new(900).unwrap(),
                target,
            }],
            &mut |_| false,
        )
        .unwrap();
    assert_eq!(step.attack_results[0].outcome, AttackOutcome::RuleRejected);
}

#[test]
fn r7_a_rider_that_leaves_takes_its_parked_mount() {
    let catalog = catalog();
    let rider = catalog.mount().rider();
    let mut rig = Rig::new(&catalog, 0);
    rig.ride(RideCommand::Dismount).unwrap();
    rig.wait(rider.dismount_ticks());
    assert_eq!(rig.parked().len(), 1);
    let parked = rig.parked()[0].handle;
    rig.world.despawn(rig.actor).unwrap();
    assert!(
        rig.world
            .region(rig.forest)
            .unwrap()
            .entity_view(parked)
            .is_err(),
        "no mount stays behind without its rider"
    );
}

#[test]
fn r6_a_rider_on_foot_does_not_use_a_passage() {
    let catalog = catalog();
    let rider = catalog.mount().rider();
    let forest = catalog.region("outer-forest").unwrap();
    let gate = forest.passages()[0].trigger();
    // East of the capital gate, facing north: the rider lands east, then walks
    // west into the trigger.
    let start = Position::new(
        gate.max().x_cm + 300,
        (gate.min().z_cm + gate.max().z_cm) / 2,
    );
    let mut rig = Rig::at(&catalog, 0, start);
    rig.ride(RideCommand::Dismount).unwrap();
    rig.wait(rider.dismount_ticks());
    // About 4 m west, sliding smoothly around the solid parked mount (ADR-0030).
    rig.hold(-1, 0, 48);
    assert!(
        gate.contains(rig.me().pose.position),
        "the rider walked into the trigger"
    );
    assert_eq!(rig.passages, 0, "on foot the gate does not take the rider");
}
