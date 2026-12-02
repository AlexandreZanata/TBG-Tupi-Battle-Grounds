//! Click-to-move navigation shared by the client and its tests (ADR-0026):
//! static route planning, animal bodies as soft obstacles, and the pilot
//! that follows a route without ever trembling. The server never runs it;
//! it only integrates the steering vectors the pilot chooses.

mod body;
mod grid;
mod pilot;
mod walk;

pub use body::Body;
pub use grid::NavGrid;
pub use pilot::{Pilot, PilotRequest, PilotStep, arrive_cm};

#[cfg(test)]
pub(crate) mod tests {
    use std::{fs, path::Path};

    use crate::content::{Catalog, ContentFile};

    /// The checked-in catalog, for unit tests.
    pub(crate) fn catalog() -> Catalog {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let manifest = fs::read(root.join("catalog.json")).unwrap();
        let paths = Catalog::all_definition_paths(&manifest).unwrap();
        let bytes = paths
            .iter()
            .map(|path| fs::read(root.join(path)).unwrap())
            .collect::<Vec<_>>();
        let files = paths
            .iter()
            .zip(&bytes)
            .map(|(path, bytes)| ContentFile { path, bytes })
            .collect::<Vec<_>>();
        Catalog::load(&manifest, &files).unwrap()
    }
}
