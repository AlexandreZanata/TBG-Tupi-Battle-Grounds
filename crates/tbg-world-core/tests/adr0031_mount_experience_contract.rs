//! ADR-0031 contract: experience belongs to each mount of a character. The
//! selected mount's value drives Evolution and the public view; the others wait
//! at the stable and survive swaps, passages, rehydration and a live handoff.

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::content::Catalog;
use tbg_world_core::{
    CharacterId, CharacterRevision, ClientSeq, ControlLease, Direction, EntityHandle,
    LoadoutCommand, Pace, Position, RegionId, RideCommand, Tick, WorldState,
    collision::BODY_MARGIN_CM, contact::separation,
};

const CAPITAL: RegionId = RegionId::FIRST;
const STARTER: &str = "starter-mount";
const CARNOTAURUS: &str = "carnotaurus-forest";
const ANKYLOSAURUS: &str = "ankylosaurus-moss";

fn catalog() -> Catalog {
    Catalog::shipped().expect("the authored catalog must be valid")
}

fn stable_yard(catalog: &Catalog) -> Position {
    let zone = catalog
        .region("capital")
        .unwrap()
        .stable()
        .expect("the capital declares the Casa da Montaria yard");
    Position::new(
        (zone.min().x_cm + zone.max().x_cm) / 2,
        (zone.min().z_cm + zone.max().z_cm) / 2,
    )
}

/// A resident whose mounts already earned `starter` and `stabled` before this lifetime.
fn resident(
    world: &mut WorldState,
    id: u64,
    at: Position,
    starter: u32,
    stabled: &[(&str, u32)],
) -> (CharacterId, EntityHandle, ControlLease) {
    let character = CharacterId::new(id).unwrap();
    let reservation = world.reserve_character(CAPITAL, character).unwrap();
    let stabled: Vec<_> = stabled
        .iter()
        .map(|(key, experience)| ((*key).to_owned(), *experience))
        .collect();
    let handle = world
        .spawn_reserved_with_mounts(reservation, CharacterRevision::FIRST, at, starter, &stabled)
        .expect("the resident spawns with every mount's experience");
    let lease = world.attach_control(handle).unwrap();
    (character, handle, lease)
}

fn mounts(world: &WorldState, handle: EntityHandle) -> Vec<(String, u32)> {
    world
        .region(handle.region)
        .unwrap()
        .character_mount_experience(handle)
        .unwrap()
        .into_iter()
        .map(|(ledger, experience)| match ledger {
            tbg_world_core::MountLedger::Coat(key) => (key, experience),
            tbg_world_core::MountLedger::Instance { coat, .. } => (coat, experience),
        })
        .collect()
}

fn pairs(expected: &[(&str, u32)]) -> Vec<(String, u32)> {
    expected
        .iter()
        .map(|(key, experience)| ((*key).to_owned(), *experience))
        .collect()
}

struct Stable {
    world: WorldState,
    handle: EntityHandle,
    lease: ControlLease,
    step: u64,
}

impl Stable {
    fn select(&mut self, mount: &str) {
        self.step += 1;
        self.world
            .enqueue_loadout(
                self.lease,
                ClientSeq::new(self.step).unwrap(),
                LoadoutCommand::SelectMount(mount.to_owned()),
            )
            .unwrap();
        self.world.step(CAPITAL, Tick::new(self.step)).unwrap();
    }

    fn ridden(&self) -> (String, u32, u16) {
        let view = self
            .world
            .region(CAPITAL)
            .unwrap()
            .entity_view(self.handle)
            .unwrap();
        (view.content.key.to_owned(), view.experience, view.max_hp)
    }
}

fn stable(starter: u32, stabled: &[(&str, u32)]) -> Stable {
    let catalog = catalog();
    let mut world = regions::world(&catalog, 1, 0x5442_4731);
    let yard = stable_yard(&catalog);
    let (_, handle, lease) = resident(&mut world, 41, yard, starter, stabled);
    Stable {
        world,
        handle,
        lease,
        step: 0,
    }
}

#[test]
fn adr0031_each_mount_keeps_its_own_experience_across_stable_swaps() {
    // A key the catalog no longer offers and a mount that earned nothing hold no value.
    let mut yard = stable(
        120,
        &[(CARNOTAURUS, 45), ("retired-mount", 9), (ANKYLOSAURUS, 0)],
    );
    assert_eq!(yard.ridden(), ("starter-mount-adult".to_owned(), 120, 130));
    assert_eq!(
        mounts(&yard.world, yard.handle),
        pairs(&[(STARTER, 120), (CARNOTAURUS, 45)])
    );

    yard.select(CARNOTAURUS);
    let (key, experience, _) = yard.ridden();
    assert_eq!(
        (key.as_str(), experience),
        (CARNOTAURUS, 45),
        "the view and Evolution read the selected mount's own experience"
    );
    assert_eq!(
        mounts(&yard.world, yard.handle),
        pairs(&[(CARNOTAURUS, 45), (STARTER, 120)]),
        "the starter's 120 waits at the stable"
    );

    yard.select(ANKYLOSAURUS);
    let (key, experience, _) = yard.ridden();
    assert_eq!((key.as_str(), experience), (ANKYLOSAURUS, 0));
    assert_eq!(
        mounts(&yard.world, yard.handle),
        pairs(&[(ANKYLOSAURUS, 0), (CARNOTAURUS, 45), (STARTER, 120)])
    );

    // Selecting the mount already ridden changes nothing.
    yard.select(ANKYLOSAURUS);
    assert_eq!(
        mounts(&yard.world, yard.handle),
        pairs(&[(ANKYLOSAURUS, 0), (CARNOTAURUS, 45), (STARTER, 120)])
    );

    yard.select(STARTER);
    assert_eq!(
        yard.ridden(),
        ("starter-mount-adult".to_owned(), 120, 130),
        "the starter returns in the form its own experience earned"
    );
    assert_eq!(
        mounts(&yard.world, yard.handle),
        pairs(&[(STARTER, 120), (CARNOTAURUS, 45)])
    );
}

#[test]
fn adr0031_starter_form_ignores_experience_earned_on_other_mounts() {
    let mut yard = stable(0, &[(CARNOTAURUS, 5_000)]);
    yard.select(CARNOTAURUS);
    assert_eq!(yard.ridden().1, 5_000);
    yard.select(STARTER);
    let (key, experience, _) = yard.ridden();
    assert_eq!(
        (key.as_str(), experience),
        (STARTER, 0),
        "another mount's experience never evolves the starter"
    );
}

#[test]
fn adr0073_c011_r1_r3_i07_i09_ranch_titan_coats_run_dismount_and_remount() {
    let catalog = catalog();
    let rider = catalog.mount().rider();
    let physics = catalog.physics().unwrap();
    for (key, base) in [
        ("tyrannosaurus-russet", "tyrannosaurus-mount"),
        ("brontosaurus-stoneback", "brontosaurus-mount"),
    ] {
        let coat = catalog.mount().stable_mount(key).unwrap();
        let base = catalog.mount().stable_mount(base).unwrap();
        assert_eq!(coat.step_cm(), base.step_cm());
        assert_eq!(coat.max_hp(), base.max_hp());
        assert_eq!(coat.natural_damage_hp(), base.natural_damage_hp());
        assert_eq!(coat.defense(), base.defense());
        assert_eq!(
            coat.footprint_half_extent_cm(),
            base.footprint_half_extent_cm()
        );
        assert_eq!(physics.profile(key), physics.profile(base.key()));

        let mut yard = stable(0, &[(key, 1_750)]);
        yard.select(key);
        assert_eq!(yard.ridden(), (key.to_owned(), 1_750, coat.max_hp()));
        let at = |yard: &Stable| {
            yard.world
                .region(CAPITAL)
                .unwrap()
                .entity_view(yard.handle)
                .unwrap()
                .pose
                .position
        };
        let initial = at(&yard);
        for pace in [Pace::Walk, Pace::Run] {
            yard.step += 1;
            yard.world
                .enqueue_paced_movement(
                    yard.lease,
                    ClientSeq::new(yard.step).unwrap(),
                    Direction::new(1, 0).unwrap(),
                    pace,
                )
                .unwrap();
            yard.world.step(CAPITAL, Tick::new(yard.step)).unwrap();
        }
        assert!(at(&yard).x_cm - initial.x_cm > 2 * coat.step_cm());
        let region = yard.world.region(CAPITAL).unwrap();
        assert!(region.stamina_reading(yard.handle).unwrap() < 1000);
        let mounted_position = at(&yard);

        for (command, ticks) in [
            (RideCommand::Dismount, rider.dismount_ticks()),
            (RideCommand::Mount, rider.mount_ticks()),
        ] {
            yard.world
                .enqueue_ride(yard.lease, ClientSeq::new(yard.step + 1).unwrap(), command)
                .unwrap();
            for _ in 0..=ticks {
                yard.step += 1;
                yard.world.step(CAPITAL, Tick::new(yard.step)).unwrap();
            }
            if command == RideCommand::Dismount {
                let region = yard.world.region(CAPITAL).unwrap();
                let explorer = region.entity_view(yard.handle).unwrap();
                assert_eq!(explorer.content.key, rider.key());
                let parked = region.entity_view(explorer.parked_mount.unwrap()).unwrap();
                assert_eq!(parked.content.key, key);
                assert_eq!(parked.pose.position, mounted_position);
                let placed = |key, pose: tbg_world_core::MovePose| {
                    physics
                        .profile(key)
                        .unwrap()
                        .body
                        .placed(pose.position, pose.facing)
                };
                assert!(
                    separation(
                        &placed(key, parked.pose),
                        &placed(rider.key(), explorer.pose)
                    )
                    .gap_cm
                        >= i64::from(BODY_MARGIN_CM)
                );
            }
        }
        assert_eq!(at(&yard), mounted_position);
        assert_eq!(yard.ridden(), (key.to_owned(), 1_750, coat.max_hp()));
    }
}

#[test]
fn adr0031_rehydration_and_passage_carry_every_mounts_experience() {
    let catalog = catalog();
    let mut world = regions::world(&catalog, 1, 0x5442_4732);
    let expected = pairs(&[(STARTER, 120), (CARNOTAURUS, 45)]);

    // C018 rehydration replaces a detached lifetime without losing a mount's value.
    let (waiting, detached, lease) = resident(
        &mut world,
        7,
        Position::new(0, 0),
        120,
        &[(CARNOTAURUS, 45)],
    );
    world.detach_control(lease).unwrap();
    let recovered = world
        .rehydrate_character(
            detached,
            waiting,
            CharacterRevision::FIRST,
            Position::new(150, 0),
        )
        .unwrap();
    assert_ne!(recovered.generation, detached.generation);
    assert_eq!(mounts(&world, recovered), expected);

    // C017 passage moves the same values to the destination region.
    let capital = catalog.region("capital").unwrap();
    let edge = capital.road_seam_goal(&capital.passages()[0]).unwrap();
    let start = Position::new(edge.x_cm - 1, edge.z_cm);
    let (traveller, source, lease) = resident(&mut world, 8, start, 120, &[(CARNOTAURUS, 45)]);
    world
        .enqueue_movement(lease, ClientSeq::FIRST, Direction::new(1, 0).unwrap())
        .unwrap();
    let step = world.step(CAPITAL, Tick::new(1)).unwrap();
    assert_eq!(step.passage_entries.len(), 1);
    let passage = step.passage_entries[0];
    let destination = world.passage_destination(passage).unwrap();
    let reserved = world
        .reserve_character(destination.region, traveller)
        .unwrap();
    world.fence_passage(passage).unwrap();
    let (arrived, _) = world
        .move_reserved_character(
            source,
            reserved,
            CharacterRevision::FIRST.checked_next().unwrap(),
            destination.position,
        )
        .unwrap();
    assert_eq!(arrived.region, destination.region);
    assert_eq!(mounts(&world, arrived), expected);
}

#[test]
fn adr0031_handoff_image_keeps_stabled_experience_and_refuses_the_older_format() {
    let catalog = catalog();
    let mut yard = stable(120, &[(CARNOTAURUS, 45)]);
    yard.select(CARNOTAURUS);
    let bytes = yard.world.checkpoint_image().unwrap();
    assert!(
        bytes.starts_with(b"TBGWH002"),
        "ADR-0031 changed the character record inside the image"
    );

    let mut candidate = regions::world(&catalog, 900, 77);
    candidate.restore_checkpoint_image(&bytes).unwrap();
    assert_eq!(
        mounts(&candidate, yard.handle),
        pairs(&[(CARNOTAURUS, 45), (STARTER, 120)])
    );
    assert_eq!(candidate.checkpoint_image().unwrap(), bytes);

    // An authority that still shares one value per character writes format 001.
    let mut older = bytes.clone();
    older[7] = b'1';
    let untouched = candidate.checkpoint_image().unwrap();
    assert!(candidate.restore_checkpoint_image(&older).is_err());
    assert_eq!(candidate.checkpoint_image().unwrap(), untouched);
}
