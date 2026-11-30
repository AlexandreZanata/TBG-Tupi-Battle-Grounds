//! Embed the same verified gameplay bundle as the standalone Origins client.

use tbg_world_core::content::{Catalog, ContentFile};

use crate::RunError;

const MANIFEST: &[u8] = include_bytes!("../../../content/catalog.json");

macro_rules! definition {
    ($path:literal) => {
        ContentFile {
            path: $path,
            bytes: include_bytes!(concat!("../../../content/", $path)),
        }
    };
}

pub(crate) fn load() -> Result<Catalog, RunError> {
    let definitions = [
        definition!("attacks/contact-strike.json"),
        definition!("creatures/forest-creature.json"),
        definition!("mounts/starter-mount.json"),
        definition!("regions/capital.json"),
        definition!("regions/outer-forest.json"),
        definition!("rewards/forest-encounter-reward.json"),
    ];
    Catalog::load(MANIFEST, &definitions).map_err(|_| RunError::Catalog)
}
