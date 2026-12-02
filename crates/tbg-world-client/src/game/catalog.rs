//! Embed the authoritative catalog shared by the native and web clients.

use tbg_world_core::content::{Catalog, CatalogError, ContentFile, DefinitionKind};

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

/// The footprint half extent of a public definition: a mount, an Evolution
/// form, the first creature or a herd species.
pub(crate) fn footprint(catalog: &Catalog, content_ref: u16) -> Option<i32> {
    let id = catalog.definition_id(content_ref)?;
    let mount = catalog.mount();
    match id.kind {
        DefinitionKind::Mount if id.key == mount.key() => Some(mount.footprint_half_extent_cm()),
        DefinitionKind::Mount => mount
            .evolution()
            .iter()
            .find(|stage| stage.key() == id.key)
            .map(|stage| stage.footprint_half_extent_cm())
            .or_else(|| {
                mount
                    .stable_mount(id.key)
                    .map(|stable| stable.footprint_half_extent_cm())
            }),
        DefinitionKind::Creature if id.key == catalog.creature().key() => {
            Some(catalog.creature().footprint_half_extent_cm())
        }
        DefinitionKind::Creature => catalog
            .species(id.key)
            .map(|(_, species)| species.footprint_half_extent_cm()),
        DefinitionKind::Farmer => Some(25),
        DefinitionKind::Rider => Some(mount.rider().footprint_half_extent_cm()),
        _ => None,
    }
}

/// Evolution forms and juvenile variants scale the shared model by their
/// authoritative footprint ratio (ADR-0024, ADR-0029).
pub(crate) fn presentation_scale(catalog: &Catalog, content_ref: u16) -> f32 {
    let mount = catalog.mount();
    match catalog.definition_id(content_ref) {
        Some(id) if id.kind == DefinitionKind::Mount => {
            // Stable mounts (Carnotaurus, Ankylosaurus) are authored at exact 1:1 scale.
            if mount.stable_mount(id.key).is_some() {
                return 1.0;
            }
            footprint(catalog, content_ref).map_or(1.0, |extent| {
                extent as f32 / mount.footprint_half_extent_cm() as f32
            })
        }
        Some(id) if id.kind == DefinitionKind::Creature => {
            if let Some((_, variant)) = catalog.species(id.key)
                && let Some(base_key) = id.key.strip_suffix("-juvenile")
                && let Some((_, adult)) = catalog.species(base_key)
            {
                variant.footprint_half_extent_cm() as f32 / adult.footprint_half_extent_cm() as f32
            } else {
                1.0
            }
        }
        _ => 1.0,
    }
}

/// The Evolution form index of a mount definition (0 is the base form).
pub(crate) fn form_index(catalog: &Catalog, content_ref: u16) -> Option<usize> {
    let id = catalog.definition_id(content_ref)?;
    let mount = catalog.mount();
    if id.kind != DefinitionKind::Mount {
        return None;
    }
    if id.key == mount.key() {
        return Some(0);
    }
    mount
        .evolution()
        .iter()
        .position(|stage| stage.key() == id.key)
        .map(|index| index + 1)
}
