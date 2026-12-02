//! Activate every authored sector with reproducible test-only run identities.

use tbg_world_core::{RegionActivation, RegionRunId, WorldId, WorldState, content::Catalog};
pub(super) fn world(catalog: &Catalog, first_run: u64, seed: u64) -> WorldState {
    let activations: Vec<_> = catalog
        .ordered_regions()
        .iter()
        .map(|definition| {
            let region = catalog.region_id(definition.key()).unwrap();
            RegionActivation {
                region,
                catalog_key: definition.key(),
                run: RegionRunId::new(u128::from(first_run + region.get() - 1)).unwrap(),
            }
        })
        .collect();
    WorldState::with_regions(WorldId::FIRST, catalog, &activations, seed).unwrap()
}
