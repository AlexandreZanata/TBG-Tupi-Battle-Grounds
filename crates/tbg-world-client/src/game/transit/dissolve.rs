//! The standard-material dissolve and the per-instance tag that drives every dissolve variant.
//!
//! A shared material is never written. Each traveller's meshes are given a *variant* of their
//! original material, cached per original and shared by every traveller, and keep their own
//! progress, seed and palette in the mesh tag. The variants discard in the main pass, the
//! depth/motion/normal prepass and the shadow pass with the same noise.

use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use std::collections::HashMap;

use super::apply::Transit;
use crate::appearance::{
    SkinMaterial, SkinTransitMaterial, WearMaterial, WearTransitMaterial,
    transit::{DISSOLVE_MASK, HumanSkinTransit, WearDyeTransit},
};

pub(super) type DissolveStd = ExtendedMaterial<StandardMaterial, Dissolve>;

/// The extension carries no per-material data; the uniform keeps it on the plain bind-group
/// path on every platform (see `scenery::wind` for why mixing bindless modes is unsafe).
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, Default)]
pub(super) struct Dissolve {
    #[uniform(100)]
    spare: Vec4,
}

impl MaterialExtension for Dissolve {
    fn fragment_shader() -> ShaderRef {
        "shaders/transit_dissolve.wesl".into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        "shaders/transit_dissolve.wesl".into()
    }

    /// An opaque original would skip the fragment stage in the depth-only prepass and in the
    /// shadow pass; see [`DISSOLVE_MASK`].
    fn alpha_mode() -> Option<AlphaMode> {
        Some(DISSOLVE_MASK)
    }
}

/// Palette index in the tag: the biome look of the gateway the traveller uses.
pub(crate) fn palette(look: &str) -> u8 {
    match look {
        "city" => 1,
        "forest" => 2,
        "basin" => 3,
        "highlands" => 4,
        _ => 0,
    }
}

/// The bright end of a palette's blue/cyan ramp (the same as `palette` in the shaders).
pub(crate) fn bright(palette: u8) -> Vec3 {
    match palette {
        1 => Vec3::new(0.38, 0.97, 0.86),
        2 => Vec3::new(0.36, 0.98, 0.78),
        3 => Vec3::new(0.42, 0.88, 1.00),
        4 => Vec3::new(0.72, 0.97, 1.00),
        _ => Vec3::new(0.40, 0.92, 1.00),
    }
}

/// The shaded end of a palette's ramp, as the gateways' own `palette.deep`.
pub(crate) fn deep(palette: u8) -> Vec3 {
    match palette {
        2 => Vec3::new(0.02, 0.36, 0.34),
        3 => Vec3::new(0.02, 0.22, 0.50),
        4 => Vec3::new(0.05, 0.36, 0.52),
        _ => Vec3::new(0.022, 0.34, 0.43),
    }
}

/// Bits 0-7 amount (or charge sweep while bit 20 is set), 8-15 seed, 16-19 palette,
/// bit 20 charging flag (`Preparing`), 21-31 feet height (`transit_dissolve.wesl`).
pub(crate) fn pack(amount: f32, seed: u32, palette: u8, feet_y: f32, charging: bool) -> u32 {
    let amount = (amount.clamp(0.0, 1.0) * 255.0).round() as u32;
    let feet = ((feet_y + 20.0) / 0.05).round().clamp(0.0, 2047.0) as u32;
    amount
        | ((seed & 0xff) << 8)
        | (u32::from(palette & 0xf) << 16)
        | (u32::from(charging) << 20)
        | (feet << 21)
}

/// Variants of the materials travellers wear, one per original material. The cache lives only
/// while an effect plays ([`forget`]), so it never outgrows the travellers on screen.
#[derive(Resource, Default)]
pub(super) struct Variants {
    standard: HashMap<AssetId<StandardMaterial>, Handle<DissolveStd>>,
    skin: HashMap<AssetId<SkinMaterial>, Handle<SkinTransitMaterial>>,
    wear: HashMap<AssetId<WearMaterial>, Handle<WearTransitMaterial>>,
}

impl Variants {
    pub(super) fn standard(
        &mut self,
        original: &Handle<StandardMaterial>,
        sources: &Assets<StandardMaterial>,
        store: &mut Assets<DissolveStd>,
    ) -> Option<Handle<DissolveStd>> {
        if let Some(found) = self.standard.get(&original.id()) {
            return Some(found.clone());
        }
        let base = sources.get(original)?.clone();
        let handle = store.add(ExtendedMaterial {
            base,
            extension: Dissolve::default(),
        });
        self.standard.insert(original.id(), handle.clone());
        Some(handle)
    }

    pub(super) fn skin(
        &mut self,
        original: &Handle<SkinMaterial>,
        sources: &Assets<SkinMaterial>,
        store: &mut Assets<SkinTransitMaterial>,
    ) -> Option<Handle<SkinTransitMaterial>> {
        if let Some(found) = self.skin.get(&original.id()) {
            return Some(found.clone());
        }
        let source = sources.get(original)?;
        let handle = store.add(ExtendedMaterial {
            base: source.base.clone(),
            extension: HumanSkinTransit::from(&source.extension),
        });
        self.skin.insert(original.id(), handle.clone());
        Some(handle)
    }

    /// ADR-0056 wear modules keep their dye while they dissolve.
    pub(super) fn wear(
        &mut self,
        original: &Handle<WearMaterial>,
        sources: &Assets<WearMaterial>,
        store: &mut Assets<WearTransitMaterial>,
    ) -> Option<Handle<WearTransitMaterial>> {
        if let Some(found) = self.wear.get(&original.id()) {
            return Some(found.clone());
        }
        let source = sources.get(original)?;
        let handle = store.add(ExtendedMaterial {
            base: source.base.clone(),
            extension: WearDyeTransit::from(&source.extension),
        });
        self.wear.insert(original.id(), handle.clone());
        Some(handle)
    }

    fn is_empty(&self) -> bool {
        self.standard.is_empty() && self.skin.is_empty() && self.wear.is_empty()
    }
}

/// Run condition: no effect plays and the cache still holds the variants of the last one.
pub(super) fn stale(variants: Res<Variants>, effects: Query<(), With<Transit>>) -> bool {
    effects.is_empty() && !variants.is_empty()
}

/// Drop every variant once no effect plays; the next traveller builds the few it needs again.
pub(super) fn forget(mut variants: ResMut<Variants>) {
    variants.standard.clear();
    variants.skin.clear();
    variants.wear.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tag_round_trips_amount_seed_palette_and_feet() {
        let tag = pack(0.5, 0x1_a7, 3, 12.25, false);
        assert_eq!(tag & 0xff, 128);
        assert_eq!((tag >> 8) & 0xff, 0xa7);
        assert_eq!((tag >> 16) & 0xf, 3);
        assert_eq!((tag >> 20) & 1, 0);
        let feet = f32::from(u16::try_from(tag >> 21).unwrap()) * 0.05 - 20.0;
        assert!((feet - 12.25).abs() < 0.03, "{feet}");
        assert_eq!(
            pack(0.0, 0, 0, 0.0, false) & 0xff,
            0,
            "a whole traveller has amount zero"
        );
        assert_eq!((pack(0.6, 5, 2, 1.0, true) >> 20) & 1, 1);
        assert_eq!(pack(1.0, 0, 0, 0.0, false) & 0xff, 255);
        assert_eq!(pack(2.0, 0, 0, -99.0, false) & 0xff, 255, "clamped");
    }

    #[test]
    fn every_gateway_look_has_its_own_palette() {
        let mut seen = vec![
            palette("city"),
            palette("forest"),
            palette("basin"),
            palette("highlands"),
        ];
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen, [1, 2, 3, 4]);
        assert_eq!(palette("unknown"), 0);
    }

    #[test]
    fn the_variant_cache_shares_one_dissolve_per_original_and_empties_between_effects() {
        let mut sources = Assets::<StandardMaterial>::default();
        let mut store = Assets::<DissolveStd>::default();
        let mut variants = Variants::default();
        let hide = sources.add(StandardMaterial::default());
        let horn = sources.add(StandardMaterial::default());
        let first = variants.standard(&hide, &sources, &mut store).unwrap();
        let again = variants.standard(&hide, &sources, &mut store).unwrap();
        let other = variants.standard(&horn, &sources, &mut store).unwrap();
        assert_eq!(first.id(), again.id(), "travellers share a variant");
        assert_ne!(first.id(), other.id());
        assert!(!variants.is_empty());
        variants.standard.clear();
        assert!(variants.is_empty());
    }
}
