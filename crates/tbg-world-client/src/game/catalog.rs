//! Embed the authoritative catalog shared by the native and web clients.

use tbg_world_core::content::{Catalog, CatalogError, DefinitionKind, EvolutionStage};

pub(crate) fn load() -> Result<Catalog, CatalogError> {
    Catalog::shipped()
}

/// The footprint half extent of a public definition: a mount, an Evolution
/// form, the first creature or a herd species.
pub(crate) fn footprint(catalog: &Catalog, content_ref: u16) -> Option<i32> {
    let id = catalog.definition_id(content_ref)?;
    let mount = catalog.mount();
    match id.kind {
        DefinitionKind::Mount if id.key == mount.key() => Some(mount.footprint_half_extent_cm()),
        DefinitionKind::Mount => mount
            .stable_mount(id.key)
            .map(|stable| stable.footprint_half_extent_cm())
            .or_else(|| match mount_line(catalog, content_ref)? {
                (stages, form @ 1..) => Some(stages[form - 1].footprint_half_extent_cm()),
                _ => None,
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
            // Casa da Montaria lines are authored at exact 1:1 scale, one model per form (ADR-0049);
            // only the Raptor scales its one model.
            if id.key != mount.key() && mount.evolution().iter().all(|stage| stage.key() != id.key)
            {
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
            } else if id.key.starts_with("bandit-") && id.key.ends_with("-alpha") {
                // ADR-0066: Alpha Bandit bosses ride slightly larger alpha mounts.
                1.18
            } else {
                1.0
            }
        }
        _ => 1.0,
    }
}

/// The Evolution form index of a mount definition (0 is the base form); `None` for a line that
/// keeps its species.
pub(crate) fn form_index(catalog: &Catalog, content_ref: u16) -> Option<usize> {
    mount_line(catalog, content_ref)
        .filter(|(stages, _)| !stages.is_empty())
        .map(|(_, form)| form)
}

/// The Evolution forms of a mount line by its base key: the Raptor's, a Casa da Montaria
/// line's (ADR-0049), or none.
pub(crate) fn line_forms<'a>(catalog: &'a Catalog, line: &str) -> &'a [EvolutionStage] {
    let mount = catalog.mount();
    if line == mount.key() {
        return mount.evolution();
    }
    mount
        .stable_mount(line)
        .map_or(&[], |line| line.evolution())
}

/// The Evolution stages of the line a mount definition belongs to (the Raptor's or a Casa da
/// Montaria line's, ADR-0049) and its form index in them, 0 being the line's base form.
pub(crate) fn mount_line(
    catalog: &Catalog,
    content_ref: u16,
) -> Option<(&[EvolutionStage], usize)> {
    let id = catalog.definition_id(content_ref)?;
    if id.kind != DefinitionKind::Mount {
        return None;
    }
    let mount = catalog.mount();
    std::iter::once((mount.key(), mount.evolution()))
        .chain(
            mount
                .stable_mounts()
                .iter()
                .map(|line| (line.key(), line.evolution())),
        )
        .find_map(|(base, stages)| {
            let form = if base == id.key {
                Some(0)
            } else {
                stages
                    .iter()
                    .position(|stage| stage.key() == id.key)
                    .map(|i| i + 1)
            };
            form.map(|form| (stages, form))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_core::content::ContentId;

    fn mount(catalog: &Catalog, key: &str) -> u16 {
        catalog
            .content_ref(ContentId {
                kind: DefinitionKind::Mount,
                key,
            })
            .unwrap()
    }

    /// ADR-0049: a Casa da Montaria line with forms climbs its own stages, keeps its authored
    /// 1:1 model per form, and a line without forms keeps its species.
    #[test]
    fn starter_lines_resolve_their_own_forms_at_authored_scale() {
        let catalog = load().unwrap();
        let adult = mount(&catalog, "parasaurolophus-adult");
        assert_eq!(form_index(&catalog, adult), Some(1));
        assert_eq!(footprint(&catalog, adult), Some(50));
        assert_eq!(presentation_scale(&catalog, adult), 1.0);
        let alpha = mount(&catalog, "triceratops-alpha");
        assert_eq!(form_index(&catalog, alpha), Some(2));
        assert_eq!(footprint(&catalog, alpha), Some(60));
        assert_eq!(presentation_scale(&catalog, alpha), 1.0);
        assert_eq!(
            form_index(&catalog, mount(&catalog, "carnotaurus-forest")),
            None
        );
        let raptor_alpha = catalog.mount().evolution()[1].key().to_owned();
        let raptor_alpha = mount(&catalog, &raptor_alpha);
        assert_eq!(form_index(&catalog, raptor_alpha), Some(2));
        assert!(presentation_scale(&catalog, raptor_alpha) > 1.2);
    }
}
