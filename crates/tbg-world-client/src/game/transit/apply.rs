//! Put a traveller's meshes into their dissolve variants while an effect plays, and back.
//!
//! The effect lives on the avatar root as [`Transit`]. Every mesh under the root — plus any
//! mounted attachments (`saddle`, `armor`, `seat`, `rider_human`, `weapon`) before or after
//! socket parenting — that wears a standard, human-skin or wear material is given the matching
//! dissolve variant and the root's mesh tag. When the effect ends the materials the meshes
//! should wear by then return: a surface style or a look applied meanwhile is not lost.

use bevy::{ecs::system::SystemParam, mesh::MeshTag, prelude::*};

use super::dissolve::{DissolveStd, Variants, pack};
use crate::{
    appearance::{SkinMaterial, SkinTransitMaterial, WearMaterial, WearTransitMaterial},
    assets::DisplacedSurface,
    game::riders::Equipped,
};

/// The state of one traveller's effect, written by the drivers each frame.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(super) struct Transit {
    /// Dissolve progress (0 whole .. 1 gone), or charge sweep progress when `charging` is true.
    pub amount: f32,
    /// True during `Preparing`: plays the cyan activation scan across the silhouette without discard.
    pub charging: bool,
    pub seed: u32,
    pub palette: u8,
    /// Height of the traveller's feet, the origin of the sweep.
    pub feet_y: f32,
    /// The effect is over: restore the original materials and drop this component.
    pub release: bool,
}

/// What a mesh wore before its dissolve variant. A standard original is parked in
/// [`DisplacedSurface`], where surface styles keep writing; this remembers which one the
/// variant in use was made from.
#[derive(Component)]
pub(super) enum Worn {
    Standard(AssetId<StandardMaterial>),
    Skin(Handle<SkinMaterial>),
    Wear(Handle<WearMaterial>),
}

/// Meshes the effect never touches: the local selection ring is not part of the traveller.
#[derive(Component)]
pub(in crate::game) struct Untouched;

/// Every material a traveller's mesh can show while an effect plays: only one may remain.
type Dissolving = (
    MeshMaterial3d<DissolveStd>,
    MeshMaterial3d<SkinTransitMaterial>,
    MeshMaterial3d<WearTransitMaterial>,
);

/// Collect the root and any equipped attachments (saddle, armor, seat, seated human, weapon) so
/// attachments are caught even on the frame they spawn before `bind_attachments` parents them.
pub(super) fn traveller_roots(root: Entity, equipped: Option<&Equipped>) -> [Option<Entity>; 6] {
    match equipped {
        Some(eq) => [
            Some(root),
            eq.saddle,
            eq.armor,
            eq.seat,
            eq.rider_human,
            eq.weapon,
        ],
        None => [Some(root), None, None, None, None, None],
    }
}

/// The originals a variant is made from and the stores the variants live in.
#[derive(SystemParam)]
pub(super) struct Wardrobe<'w> {
    variants: ResMut<'w, Variants>,
    standards: Res<'w, Assets<StandardMaterial>>,
    skins: Res<'w, Assets<SkinMaterial>>,
    wears: Res<'w, Assets<WearMaterial>>,
    dissolves: ResMut<'w, Assets<DissolveStd>>,
    transit_skins: ResMut<'w, Assets<SkinTransitMaterial>>,
    transit_wears: ResMut<'w, Assets<WearTransitMaterial>>,
}

type Shown = (
    Option<&'static MeshMaterial3d<StandardMaterial>>,
    Option<&'static MeshMaterial3d<SkinMaterial>>,
    Option<&'static MeshMaterial3d<WearMaterial>>,
    Option<&'static DisplacedSurface>,
    Option<&'static Worn>,
    Option<&'static MeshTag>,
);

pub(super) fn apply(
    mut commands: Commands,
    mut wardrobe: Wardrobe,
    roots: Query<(Entity, &Transit, Option<&Equipped>)>,
    children: Query<&Children>,
    meshes: Query<Shown, (With<Mesh3d>, Without<Untouched>)>,
) {
    let Wardrobe {
        variants,
        standards,
        skins,
        wears,
        dissolves,
        transit_skins,
        transit_wears,
    } = &mut wardrobe;
    for (root, fx, equipped) in &roots {
        if fx.release {
            continue;
        }
        let tag = pack(fx.amount, fx.seed, fx.palette, fx.feet_y, fx.charging);
        for subroot in traveller_roots(root, equipped).into_iter().flatten() {
            for entity in std::iter::once(subroot).chain(children.iter_descendants(subroot)) {
                let Ok((standard, skin, wear, parked, worn, current)) = meshes.get(entity) else {
                    continue;
                };
                // A live original is wrapped whenever one shows — on first sight, and again when
                // a look or a piece replaces it mid-effect — so no part ever flashes solid.
                if let Some(original) = standard {
                    if let Some(variant) = variants.standard(&original.0, standards, dissolves) {
                        commands
                            .entity(entity)
                            .remove::<(MeshMaterial3d<StandardMaterial>, Dissolving)>()
                            .insert((
                                MeshMaterial3d(variant),
                                DisplacedSurface(original.0.clone()),
                                Worn::Standard(original.0.id()),
                            ));
                    }
                } else if let Some(original) = skin {
                    if let Some(variant) = variants.skin(&original.0, skins, transit_skins) {
                        commands
                            .entity(entity)
                            .remove::<(MeshMaterial3d<SkinMaterial>, Dissolving, DisplacedSurface)>(
                            )
                            .insert((MeshMaterial3d(variant), Worn::Skin(original.0.clone())));
                    }
                } else if let Some(original) = wear {
                    if let Some(variant) = variants.wear(&original.0, wears, transit_wears) {
                        commands
                            .entity(entity)
                            .remove::<(MeshMaterial3d<WearMaterial>, Dissolving, DisplacedSurface)>(
                            )
                            .insert((MeshMaterial3d(variant), Worn::Wear(original.0.clone())));
                    }
                } else if let (Some(parked), Some(Worn::Standard(made_from))) = (parked, worn)
                    && parked.0.id() != *made_from
                    && let Some(variant) = variants.standard(&parked.0, standards, dissolves)
                {
                    // A surface style changed the parked material: the variant follows it.
                    commands
                        .entity(entity)
                        .insert((MeshMaterial3d(variant), Worn::Standard(parked.0.id())));
                }
                if current.is_none_or(|current| current.value != tag) {
                    commands.entity(entity).insert(MeshTag::new(tag));
                }
            }
        }
    }
}

type Returning = (
    &'static Worn,
    Option<&'static DisplacedSurface>,
    Has<MeshMaterial3d<StandardMaterial>>,
    Has<MeshMaterial3d<SkinMaterial>>,
    Has<MeshMaterial3d<WearMaterial>>,
);

/// Return the originals when an effect ends, then drop the component.
pub(super) fn release(
    mut commands: Commands,
    roots: Query<(Entity, &Transit, Option<&Equipped>)>,
    children: Query<&Children>,
    worn: Query<Returning>,
) {
    for (root, fx, equipped) in &roots {
        if !fx.release {
            continue;
        }
        for subroot in traveller_roots(root, equipped).into_iter().flatten() {
            for entity in std::iter::once(subroot).chain(children.iter_descendants(subroot)) {
                let Ok((worn, parked, standard, skin, wear)) = worn.get(entity) else {
                    continue;
                };
                let mut mesh = commands.entity(entity);
                mesh.remove::<(Worn, MeshTag, DisplacedSurface, Dissolving)>();
                // A material applied on this very frame is newer than the one remembered.
                if standard || skin || wear {
                    continue;
                }
                match worn {
                    Worn::Standard(_) => {
                        if let Some(parked) = parked {
                            mesh.insert(MeshMaterial3d(parked.0.clone()));
                        }
                    }
                    Worn::Skin(original) => {
                        mesh.insert(MeshMaterial3d(original.clone()));
                    }
                    Worn::Wear(original) => {
                        mesh.insert(MeshMaterial3d(original.clone()));
                    }
                }
            }
        }
        commands.entity(root).remove::<Transit>();
    }
}
