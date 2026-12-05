//! ADR-0031 rule check that needs the region's own experience grant.

use crate::content::{Catalog, DefinitionKind};
use crate::{
    CharacterId, CharacterRevision, ClientSeq, ControlLease, EntityHandle, LoadoutCommand,
    Position, RegionActivation, RegionId, RegionRunId, RideCommand, Tick, WorldId, WorldState,
};

const CAPITAL: RegionId = RegionId::FIRST;

fn world(catalog: &Catalog) -> WorldState {
    let activations: Vec<_> = catalog
        .ordered_regions()
        .iter()
        .map(|definition| {
            let region = catalog.region_id(definition.key()).unwrap();
            RegionActivation {
                region,
                catalog_key: definition.key(),
                run: RegionRunId::new(u128::from(region.get())).unwrap(),
            }
        })
        .collect();
    WorldState::with_regions(WorldId::FIRST, catalog, &activations, 0x5442_4733).unwrap()
}

struct Yard {
    world: WorldState,
    handle: EntityHandle,
    lease: ControlLease,
    step: u64,
}

impl Yard {
    fn tick(&mut self) {
        self.step += 1;
        self.world.step(CAPITAL, Tick::new(self.step)).unwrap();
    }

    fn select(&mut self, mount: &str) {
        let seq = ClientSeq::new(self.step + 1).unwrap();
        let command = LoadoutCommand::SelectMount(mount.to_owned());
        self.world
            .enqueue_loadout(self.lease, seq, command)
            .unwrap();
        self.tick();
    }

    fn mounts(&self) -> Vec<(String, u32)> {
        self.world
            .region(CAPITAL)
            .unwrap()
            .character_mount_experience(self.handle)
            .unwrap()
            .into_iter()
            .map(|(ledger, experience)| match ledger {
                crate::MountLedger::Coat(key) => (key, experience),
                crate::MountLedger::Instance { coat, .. } => (coat, experience),
            })
            .collect()
    }

    fn on_foot(&self) -> bool {
        let region = self.world.region(CAPITAL).unwrap();
        region.entity_view(self.handle).unwrap().content.kind == DefinitionKind::Rider
    }
}

#[test]
fn adr0031_experience_earned_on_foot_goes_to_the_dismounted_mount() {
    let catalog = Catalog::shipped().unwrap();
    let zone = catalog.region("capital").unwrap().stable().unwrap();
    let centre = Position::new(
        (zone.min().x_cm + zone.max().x_cm) / 2,
        (zone.min().z_cm + zone.max().z_cm) / 2,
    );
    let mut world = world(&catalog);
    let reservation = world
        .reserve_character(CAPITAL, CharacterId::FIRST)
        .unwrap();
    let handle = world
        .spawn_reserved_with_mounts(
            reservation,
            CharacterRevision::FIRST,
            centre,
            0,
            &[("carnotaurus-forest".into(), 0)],
        )
        .unwrap();
    let lease = world.attach_control(handle).unwrap();
    let mut yard = Yard {
        world,
        handle,
        lease,
        step: 0,
    };

    yard.select("carnotaurus-forest");
    let seq = ClientSeq::new(yard.step + 1).unwrap();
    yard.world
        .enqueue_ride(yard.lease, seq, RideCommand::Dismount)
        .unwrap();
    for _ in 0..120 {
        yard.tick();
        if yard.on_foot() {
            break;
        }
    }
    assert!(yard.on_foot(), "the rider climbs down inside the yard");

    yard.world
        .owning_region(handle)
        .unwrap()
        .grant_experience(handle, 8);
    assert_eq!(
        yard.mounts(),
        [("carnotaurus-forest".to_owned(), 8)],
        "the parked Carnotaurus earns what its rider hunts on foot"
    );

    yard.select("starter-mount");
    assert!(!yard.on_foot(), "choosing a mount at the stable mounts it");
    assert_eq!(
        yard.mounts(),
        [
            ("starter-mount".to_owned(), 0),
            ("carnotaurus-forest".to_owned(), 8)
        ],
        "the starter did not receive the Carnotaurus's experience"
    );
}
