//! ADR-0031 contract: experience belongs to each mount of a character. The
//! selected mount's value drives Evolution and the public view; the others wait
//! at the stable and survive swaps, passages, rehydration and a live handoff.

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::content::Catalog;
use tbg_world_core::{
    CharacterId, CharacterRevision, ClientSeq, ControlLease, Direction, EntityHandle,
    LoadoutCommand, Position, RegionId, Tick, WorldState,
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
    let trigger = catalog.region("capital").unwrap().passages()[0].trigger();
    let start = Position::new(trigger.min().x_cm - 1, 0);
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
