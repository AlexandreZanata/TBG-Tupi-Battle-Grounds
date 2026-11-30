//! Embed the authoritative catalog shared by the native and web clients.

use tbg_world_core::content::{Catalog, CatalogError, ContentFile};

macro_rules! source {
    ($path:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/",
            $path
        ))
    };
}

macro_rules! definition {
    ($path:literal) => {
        ContentFile {
            path: $path,
            bytes: source!($path),
        }
    };
}

pub(crate) fn load() -> Result<Catalog, CatalogError> {
    Catalog::load(
        source!("catalog.json"),
        &[
            definition!("attacks/contact-strike.json"),
            definition!("creatures/forest-creature.json"),
            definition!("mounts/starter-mount.json"),
            definition!("regions/capital.json"),
            definition!("regions/outer-forest.json"),
            definition!("rewards/forest-encounter-reward.json"),
        ],
    )
}
