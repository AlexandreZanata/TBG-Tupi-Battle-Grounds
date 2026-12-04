//! Refuse to start when an available crafting counter has no bound station, so a tab never
//! offers work the authority cannot settle.
use crate::persistence::{StorageError, ground::rules::Hunting};
use tbg_world_core::content::{Catalog, ServiceAvailability};

pub(crate) fn check_bindings(catalog: &Catalog, hunting: &Hunting) -> Result<(), StorageError> {
    let crafting = [
        "refine",
        "components",
        "recipes",
        "craft",
        "upgrade",
        "repair",
        "gear",
    ];
    for region in catalog.regions() {
        for service in region.settlement_services() {
            let open = service.capabilities.iter().any(|c| {
                crafting.contains(&c.id.as_str())
                    && c.availability == ServiceAvailability::Available
            });
            let bound = hunting.catalog.stations.values().any(|s| {
                s.region_id == region.key() && s.service_id.as_deref() == Some(service.id.as_str())
            });
            if open && !bound {
                tracing::error!(service = %service.id, "a crafting counter has no station");
                return Err(StorageError::Incompatible);
            }
        }
    }
    Ok(())
}
