//! ADR-0035 contract: an owned dinosaur is an individual whose genes never change, whose
//! level follows its own experience without a ceiling, and an explorer without one walks.

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::content::{Catalog, DefinitionKind};
use tbg_world_core::genetics::CreatureGenetics;
use tbg_world_core::{
    CharacterId, CharacterRevision, ClientSeq, Direction, EntityHandle, MountIndividual, Position,
    RegionId, RideCommand, RosterEntry, Tick, WorldState,
};

const CAPITAL: RegionId = RegionId::FIRST;

fn individual(instance: u64, genes: u8) -> MountIndividual {
    MountIndividual {
        instance,
        genetics: CreatureGenetics::new(genes, genes, genes, genes).unwrap(),
        generation_version: 1,
        saddled: true,
    }
}

fn admit(
    world: &mut WorldState,
    catalog: &Catalog,
    id: u64,
    experience: u32,
    roster: &[(String, MountIndividual)],
) -> EntityHandle {
    let pads = [
        "plaza-spawn-n",
        "plaza-spawn-nw",
        "plaza-spawn-ne",
        "plaza-spawn-sw",
    ];
    let pad: Position = catalog
        .region("capital")
        .unwrap()
        .spawn_pad_position(pads[usize::try_from(id).unwrap() % pads.len()])
        .unwrap();
    let character = CharacterId::new(id).unwrap();
    let reservation = world.reserve_character(CAPITAL, character).unwrap();
    // ADR-0052: each individual brings its own experience; the first one's is `experience`.
    let entries: Vec<RosterEntry> = roster
        .iter()
        .enumerate()
        .map(|(n, (coat, individual))| RosterEntry {
            coat: coat.clone(),
            individual: *individual,
            experience: if n == 0 { experience } else { 0 },
            primary: true,
        })
        .collect();
    world
        .spawn_reserved_with_roster(
            reservation,
            CharacterRevision::FIRST,
            pad,
            experience,
            &[],
            &entries,
        )
        .expect("the explorer is admitted with the server's roster")
}

#[test]
fn adr0035_owned_dinosaurs_are_individuals_with_their_own_level() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = regions::world(&catalog, 1, 0x5442_4735);
    let ladder = catalog.genetics().unwrap().mounts().ladder();
    let starter = |instance, genes| vec![("starter-mount".to_owned(), individual(instance, genes))];

    let weak = admit(&mut world, &catalog, 1, 500, &starter(41, 10));
    let strong = admit(&mut world, &catalog, 2, 500, &starter(42, 95));
    let region = world.region(CAPITAL).unwrap();
    let (weak_view, strong_view) = (
        region.owned_mounts(weak).unwrap().remove(0),
        region.owned_mounts(strong).unwrap().remove(0),
    );
    // Same experience, same level; the genes and rarity make the difference.
    assert_eq!(weak_view.level, ladder.level_for(500).0);
    assert_eq!(strong_view.level, weak_view.level);
    assert!(weak_view.level > 1);
    assert!(strong_view.stats.max_hp > weak_view.stats.max_hp);
    assert!(strong_view.stats.damage >= weak_view.stats.damage);
    // 500 experience has reached the Alpha form; the genes and identity are unchanged.
    let shown = region.entity_view(strong).unwrap();
    assert_eq!(shown.content.key, "starter-mount-alpha");
    assert_eq!(shown.level, strong_view.level, "the ridden level is public");
    assert_eq!(shown.max_hp, strong_view.stats.max_hp);
    assert_eq!(strong_view.individual, individual(42, 95));
    assert!(strong_view.active);
    // Deep experience keeps raising the level: there is no final level.
    let veteran = admit(&mut world, &catalog, 3, 4_000_000, &starter(43, 50));
    let deep = world
        .region(CAPITAL)
        .unwrap()
        .owned_mounts(veteran)
        .unwrap()[0]
        .level;
    assert!(deep > 300, "level {deep}");
}

#[test]
fn adr0035_an_explorer_without_a_dinosaur_walks_and_earns_nothing_for_an_animal() {
    let catalog = Catalog::shipped().unwrap();
    let mut world = regions::world(&catalog, 1, 0x5442_4736);
    let walker = admit(&mut world, &catalog, 7, 0, &[]);
    let lease = world.attach_control(walker).unwrap();
    let region = world.region(CAPITAL).unwrap();
    let view = region.entity_view(walker).unwrap();
    assert_eq!(view.content.kind, DefinitionKind::Rider);
    assert_eq!(view.level, 0);
    assert!(region.owned_mounts(walker).unwrap().is_empty());
    let start = view.pose.position;

    // There is no dinosaur to climb on; walking still works.
    world
        .enqueue_ride(lease, ClientSeq::new(1).unwrap(), RideCommand::Mount)
        .unwrap();
    world
        .enqueue_movement(
            lease,
            ClientSeq::new(2).unwrap(),
            Direction::new(1, 0).unwrap(),
        )
        .unwrap();
    for tick in 1..=10 {
        world.step(CAPITAL, Tick::new(tick)).unwrap();
    }
    let after = world.region(CAPITAL).unwrap().entity_view(walker).unwrap();
    assert_eq!(after.content.kind, DefinitionKind::Rider, "still on foot");
    assert_ne!(after.pose.position, start, "the explorer walks");
    assert_eq!(
        world.region(CAPITAL).unwrap().character_experience(walker),
        Ok(0)
    );
}
