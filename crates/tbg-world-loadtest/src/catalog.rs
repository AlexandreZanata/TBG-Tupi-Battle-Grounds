//! Embed the same verified gameplay bundle as the standalone Origins client.

use tbg_world_core::content::Catalog;

use crate::RunError;

pub(crate) fn load() -> Result<Catalog, RunError> {
    Catalog::shipped().map_err(|_| RunError::Catalog)
}
