//! Load bounded, manifest-selected files from the local gameplay bundle.

use std::{fs::File, io::Read, path::Path};

use tbg_world_core::content::{
    Catalog, ContentFile, MANIFEST_PATH, MAX_DEFINITION_BYTES, MAX_MANIFEST_BYTES, RegionDefinition,
};

use crate::ServerError;

pub fn load_catalog(root: &Path) -> Result<Catalog, ServerError> {
    read_catalog(root, false)
}
pub fn load_catalog_for_migration(root: &Path) -> Result<Catalog, ServerError> {
    read_catalog(root, true)
}
fn read_catalog(root: &Path, historical_migration: bool) -> Result<Catalog, ServerError> {
    let root = root.canonicalize().map_err(|_| ServerError::Catalog)?;
    let manifest = read_file(&root, MANIFEST_PATH, MAX_MANIFEST_BYTES)?;
    let paths = Catalog::all_definition_paths(&manifest).map_err(|_| ServerError::Catalog)?;
    let mut definitions = Vec::with_capacity(paths.len());
    for path in &paths {
        definitions.push(read_file(&root, path, MAX_DEFINITION_BYTES)?);
    }
    let files: Vec<_> = paths
        .iter()
        .zip(&definitions)
        .map(|(path, bytes)| ContentFile { path, bytes })
        .collect();
    let result = if historical_migration {
        Catalog::load_for_migration(&manifest, &files)
    } else {
        Catalog::load(&manifest, &files)
    };
    result.map_err(|_| ServerError::Catalog)
}

/// Deterministic `RegionId` ordering: `capital` is always region 1,
/// `outer-forest` (when present) stays region 2, and any additional catalog
/// regions follow in manifest order (`3..=N`).
pub(crate) fn ordered_regions(catalog: &Catalog) -> Option<Vec<&RegionDefinition>> {
    let capital = catalog.region("capital")?;
    let mut ordered = Vec::with_capacity(catalog.regions().len());
    ordered.push(capital);
    if let Some(forest) = catalog.region("outer-forest") {
        ordered.push(forest);
    }
    for region in catalog.regions() {
        if region.key() != "capital" && region.key() != "outer-forest" {
            ordered.push(region);
        }
    }
    Some(ordered)
}

fn read_file(root: &Path, path: &str, limit: usize) -> Result<Vec<u8>, ServerError> {
    let path = root
        .join(path)
        .canonicalize()
        .map_err(|_| ServerError::Catalog)?;
    // C014-I02. Resolve the candidate before opening to reject a symlink escape.
    if !path.starts_with(root) || !path.is_file() {
        return Err(ServerError::Catalog);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|_| ServerError::Catalog)?
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| ServerError::Catalog)?;
    if bytes.len() > limit {
        return Err(ServerError::Catalog);
    }
    Ok(bytes)
}
