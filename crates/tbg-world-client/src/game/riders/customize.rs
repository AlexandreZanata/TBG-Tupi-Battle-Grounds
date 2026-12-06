//! Apply per-individual cosmetic body skins and saddle finishes to visible mounts and
//! ECO05 saddles (`ADR-0055`). Presentation only; never modifies functional equipment.

use bevy::prelude::*;
use tbg_world_core::content::{Catalog, DefinitionKind, MountSkinTarget};

use super::Equipped;
use crate::assets::{AssetId, SurfaceStyle};
use crate::game::{GameCatalog, scene::Pooled};

/// Public or locally previewed cosmetic style bound to a visible mount avatar.
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::game) struct MountStyleTarget {
    pub content_ref: u16,
    pub skin: u16,
    pub saddle_skin: u16,
}

pub(super) fn resolve_surface(
    catalog: &Catalog,
    content_ref: u16,
    ordinal: u16,
    target: MountSkinTarget,
) -> Option<SurfaceStyle> {
    if ordinal == 0 {
        return None;
    }
    let id = catalog.definition_id(content_ref)?;
    if id.kind != DefinitionKind::Mount {
        return None;
    }
    let customization = catalog.mount().customization();
    let skin = customization.skin(ordinal)?;
    if skin.target != target || !customization.skin_fits(skin, id.key) {
        return None;
    }
    let donor = skin
        .material_sources
        .get(id.key)
        .and_then(|asset| AssetId::parse(asset));
    if skin.tint_rgb.is_none() && donor.is_none() {
        return None;
    }
    Some(SurfaceStyle {
        tint_rgb: skin.tint_rgb,
        donor,
    })
}

fn sync_surface(
    commands: &mut Commands,
    entity: Entity,
    current: Option<&SurfaceStyle>,
    wanted: Option<SurfaceStyle>,
) {
    if current == wanted.as_ref() {
        return;
    }
    match wanted {
        Some(style) => {
            commands.entity(entity).insert(style);
        }
        None => {
            commands.entity(entity).remove::<SurfaceStyle>();
        }
    }
}

/// Apply body skins to mount roots and saddle finishes to ECO05's attached saddle entity.
pub(in crate::game) fn customize(
    mut commands: Commands,
    catalog: Res<GameCatalog>,
    mounts: Query<
        (
            Entity,
            &MountStyleTarget,
            Option<&Equipped>,
            Option<&SurfaceStyle>,
        ),
        Without<Pooled>,
    >,
    saddle_styles: Query<Option<&SurfaceStyle>, Without<MountStyleTarget>>,
) {
    for (entity, target, equipped, current_body) in &mounts {
        let wanted_body = resolve_surface(
            &catalog.0,
            target.content_ref,
            target.skin,
            MountSkinTarget::Body,
        );
        sync_surface(&mut commands, entity, current_body, wanted_body);

        if let Some(saddle) = equipped.and_then(|e| e.saddle)
            && let Ok(current_saddle) = saddle_styles.get(saddle)
        {
            let wanted_saddle = resolve_surface(
                &catalog.0,
                target.content_ref,
                target.saddle_skin,
                MountSkinTarget::Saddle,
            );
            sync_surface(&mut commands, saddle, current_saddle, wanted_saddle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_core::content::ContentId;

    #[test]
    fn adr0055_resolve_surface_enforces_species_family_and_skin_target() {
        let catalog = crate::game::catalog::load().unwrap();
        let raptor_ref = catalog
            .content_ref(ContentId {
                kind: DefinitionKind::Mount,
                key: "starter-mount",
            })
            .unwrap();
        let carno_ref = catalog
            .content_ref(ContentId {
                kind: DefinitionKind::Mount,
                key: "carnotaurus-forest",
            })
            .unwrap();
        let customization = catalog.mount().customization();
        let ember = customization
            .skins
            .iter()
            .find(|s| s.id == "raptor_ember")
            .unwrap();
        let sun = customization
            .skins
            .iter()
            .find(|s| s.id == "raptor_saddle_sun")
            .unwrap();

        let body = resolve_surface(&catalog, raptor_ref, ember.ordinal, MountSkinTarget::Body);
        assert_eq!(body.and_then(|s| s.tint_rgb), ember.tint_rgb);

        let saddle = resolve_surface(&catalog, raptor_ref, sun.ordinal, MountSkinTarget::Saddle);
        assert_eq!(saddle.and_then(|s| s.tint_rgb), sun.tint_rgb);

        // Wrong target or incompatible species yields None.
        assert!(
            resolve_surface(&catalog, raptor_ref, sun.ordinal, MountSkinTarget::Body).is_none()
        );
        assert!(
            resolve_surface(&catalog, raptor_ref, ember.ordinal, MountSkinTarget::Saddle).is_none()
        );
        assert!(
            resolve_surface(&catalog, carno_ref, ember.ordinal, MountSkinTarget::Body).is_none()
        );
    }
}
