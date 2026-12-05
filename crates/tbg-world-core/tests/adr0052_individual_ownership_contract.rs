//! ADR-0052 contract: a character may own several individuals of one coat. Each keeps its
//! own genes and experience; selection names an individual; a dinosaur acquired while the
//! explorer plays joins the live roster unselected; and checkpoints name individuals.

#[path = "support/regions.rs"]
mod regions;

use tbg_world_core::content::Catalog;
use tbg_world_core::genetics::CreatureGenetics;
use tbg_world_core::{
    CharacterId, CharacterRevision, ClientSeq, ControlLease, EntityHandle, LoadoutCommand,
    MountIndividual, MountLedger, Position, RegionId, RosterEntry, Tick, WorldState,
};

const CAPITAL: RegionId = RegionId::FIRST;
const STARTER: &str = "starter-mount";

fn entry(instance: u64, genes: u8, experience: u32) -> RosterEntry {
    RosterEntry {
        coat: STARTER.to_owned(),
        individual: MountIndividual {
            instance,
            genetics: CreatureGenetics::new(genes, genes, genes, genes).unwrap(),
            generation_version: 1,
            saddled: false,
        },
        experience,
        primary: false,
    }
}

/// The coat's individual from before ADR-0052, as the server names it.
fn primary(instance: u64, genes: u8, experience: u32) -> RosterEntry {
    RosterEntry {
        primary: true,
        ..entry(instance, genes, experience)
    }
}

struct Yard {
    world: WorldState,
    handle: EntityHandle,
    lease: ControlLease,
    step: u64,
}

impl Yard {
    fn new(roster: &[RosterEntry]) -> Self {
        let catalog = Catalog::shipped().unwrap();
        let mut world = regions::world(&catalog, 1, 0x5442_4752);
        let zone = catalog.region("capital").unwrap().stable().unwrap();
        let yard = Position::new(
            (zone.min().x_cm + zone.max().x_cm) / 2,
            (zone.min().z_cm + zone.max().z_cm) / 2,
        );
        let character = CharacterId::new(52).unwrap();
        let reservation = world.reserve_character(CAPITAL, character).unwrap();
        let handle = world
            .spawn_reserved_with_roster(reservation, CharacterRevision::FIRST, yard, 0, &[], roster)
            .unwrap();
        let lease = world.attach_control(handle).unwrap();
        Self {
            world,
            handle,
            lease,
            step: 0,
        }
    }

    fn choose(&mut self, command: LoadoutCommand) {
        self.step += 1;
        self.world
            .enqueue_loadout(self.lease, ClientSeq::new(self.step).unwrap(), command)
            .unwrap();
        self.world.step(CAPITAL, Tick::new(self.step)).unwrap();
    }

    /// (instance, experience, active) of every owned individual, in instance order.
    fn roster(&self) -> Vec<(u64, u32, bool)> {
        let mut rows: Vec<_> = self
            .world
            .region(CAPITAL)
            .unwrap()
            .owned_mounts(self.handle)
            .unwrap()
            .into_iter()
            .map(|view| (view.individual.instance, view.experience, view.active))
            .collect();
        rows.sort();
        rows
    }

    fn ledgers(&self) -> Vec<(MountLedger, u32)> {
        self.world
            .region(CAPITAL)
            .unwrap()
            .character_mount_experience(self.handle)
            .unwrap()
    }
}

#[test]
fn adr0052_two_individuals_of_one_coat_keep_their_own_genes_and_experience() {
    let mut yard = Yard::new(&[primary(7, 40, 120), entry(9, 90, 30)]);
    // The spawn coat's primary is selected; both are listed.
    assert_eq!(yard.roster(), vec![(7, 120, true), (9, 30, false)]);

    yard.choose(LoadoutCommand::SelectIndividual(9));
    assert_eq!(yard.roster(), vec![(7, 120, false), (9, 30, true)]);
    let views = yard
        .world
        .region(CAPITAL)
        .unwrap()
        .owned_mounts(yard.handle)
        .unwrap();
    let genes = |id| {
        views
            .iter()
            .find(|v| v.individual.instance == id)
            .unwrap()
            .individual
            .genetics
    };
    assert_eq!(genes(7), CreatureGenetics::new(40, 40, 40, 40).unwrap());
    assert_eq!(genes(9), CreatureGenetics::new(90, 90, 90, 90).unwrap());

    // A coat-level choice keeps the selected individual of that coat.
    yard.choose(LoadoutCommand::SelectMount(STARTER.to_owned()));
    assert_eq!(yard.roster(), vec![(7, 120, false), (9, 30, true)]);
    // An individual the character does not own is refused and changes nothing.
    yard.choose(LoadoutCommand::SelectIndividual(8));
    assert_eq!(yard.roster(), vec![(7, 120, false), (9, 30, true)]);

    // Checkpoints name individuals; only the coat's primary keeps the coat row.
    assert_eq!(
        yard.ledgers(),
        vec![
            (
                MountLedger::Instance {
                    id: 9,
                    coat: STARTER.to_owned(),
                    primary: false
                },
                30
            ),
            (
                MountLedger::Instance {
                    id: 7,
                    coat: STARTER.to_owned(),
                    primary: true
                },
                120
            ),
        ]
    );
}

#[test]
fn adr0052_an_acquired_individual_joins_the_live_roster_unselected() {
    let mut yard = Yard::new(&[primary(7, 40, 120)]);
    yard.world
        .admit_individual(yard.handle, &entry(11, 70, 0))
        .unwrap();
    // Admitting the same individual twice is harmless; an unknown coat is refused.
    yard.world
        .admit_individual(yard.handle, &entry(11, 70, 0))
        .unwrap();
    let mut alien = entry(12, 70, 0);
    alien.coat = "no-such-coat".to_owned();
    assert!(yard.world.admit_individual(yard.handle, &alien).is_err());
    assert_eq!(yard.roster(), vec![(7, 120, true), (11, 0, false)]);

    yard.choose(LoadoutCommand::SelectIndividual(11));
    assert_eq!(yard.roster(), vec![(7, 120, false), (11, 0, true)]);
}

#[test]
fn adr0052_a_bought_raptor_numbered_below_the_starter_never_takes_its_place() {
    // Ranch stock is numbered when bred, often before a new explorer's starter.
    let yard = Yard::new(&[entry(3, 70, 60), primary(7, 40, 120)]);
    assert_eq!(yard.roster(), vec![(3, 60, false), (7, 120, true)]);
    assert_eq!(
        yard.ledgers(),
        vec![
            (
                MountLedger::Instance {
                    id: 7,
                    coat: STARTER.to_owned(),
                    primary: true
                },
                120
            ),
            (
                MountLedger::Instance {
                    id: 3,
                    coat: STARTER.to_owned(),
                    primary: false
                },
                60
            ),
        ]
    );
}
