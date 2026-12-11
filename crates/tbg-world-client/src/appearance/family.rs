//! The loaded parametric family (ART-016): shape sidecar, tint mask and overlay layer array.

use bevy::{
    asset::RenderAssetUsages,
    image::ImageLoaderSettings,
    prelude::*,
    render::render_resource::{TextureViewDescriptor, TextureViewDimension},
};

use super::sidecar::Sidecar;

/// Registry id of the canonical body every customized explorer instances.
pub const BODY_ASSET: &str = "identity_human";
const ROOT: &str = "characters/identity_human";

#[derive(Resource)]
pub struct IdentityFamily {
    pub sidecar: Handle<Sidecar>,
    pub mask: Handle<Image>,
    pub layers: Handle<Image>,
    layers_state: LayerState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LayerState {
    Loading,
    /// Reinterpreted as a texture array; safe to bind.
    Array,
    /// Malformed strip: looks render without overlays rather than not at all.
    Invalid,
}

impl IdentityFamily {
    pub fn sidecar<'a>(&self, sidecars: &'a Assets<Sidecar>) -> Option<&'a Sidecar> {
        sidecars.get(&self.sidecar)
    }

    /// Sidecar parsed and layer array stacked: looks can be dressed.
    pub fn ready(&self, sidecars: &Assets<Sidecar>) -> bool {
        self.layers_state != LayerState::Loading && sidecars.contains(&self.sidecar)
    }

    /// The overlay array, once it can be bound as one.
    pub fn layer_array(&self) -> Option<Handle<Image>> {
        (self.layers_state == LayerState::Array).then(|| self.layers.clone())
    }
}

fn linear(settings: &mut ImageLoaderSettings) {
    // Masks are data, not colour: no sRGB decode.
    settings.is_srgb = false;
}

fn overlay_strip(settings: &mut ImageLoaderSettings) {
    linear(settings);
    // ART-016 stores one grayscale mask per layer. The skin shader reads only red.
    settings.expand_grayscale = false;
    // The oversized strip is CPU input until it has an array view.
    settings.asset_usage = RenderAssetUsages::MAIN_WORLD;
}

pub(super) fn load(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(IdentityFamily {
        sidecar: server.load(format!("{ROOT}/identity.bin")),
        mask: server
            .load_builder()
            .with_settings(linear)
            .load(format!("{ROOT}/mask.png")),
        layers: server
            .load_builder()
            .with_settings(overlay_strip)
            .load(format!("{ROOT}/layers.png")),
        layers_state: LayerState::Loading,
    });
}

/// Stacks the `width × width·N` overlay strip into an `N`-layer array once it has loaded. The
/// view is forced to `D2Array` so a single-layer strip still matches the shader's binding.
pub(super) fn stack_layers(
    mut family: ResMut<IdentityFamily>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
) {
    if family.layers_state != LayerState::Loading {
        return;
    }
    if server.load_state(&family.layers).is_failed() {
        family.layers_state = LayerState::Invalid;
        return;
    }
    let Some(mut image) = images.get_mut(&family.layers) else {
        return;
    };
    if !prepare_layer_array(&mut image) {
        warn!(
            "identity layers: {}×{} is not a square-layer strip",
            image.width(),
            image.height()
        );
        family.layers_state = LayerState::Invalid;
        return;
    }
    family.layers_state = LayerState::Array;
}

fn prepare_layer_array(image: &mut Image) -> bool {
    let layers = image.height() / image.width().max(1);
    if layers == 0 || image.reinterpret_stacked_2d_as_array(layers).is_err() {
        return false;
    }
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    // Extraction moves the pixels and keeps the descriptor on the same image handle.
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    true
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use bevy::{
        app::TaskPoolPlugin,
        asset::{
            AssetApp, AssetMetaCheck, AssetPlugin,
            io::{
                AssetSourceBuilder, AssetSourceId,
                memory::{Dir, MemoryAssetReader},
            },
        },
        image::{CompressedImageFormats, ImageLoader},
        render::{
            render_asset::RenderAsset,
            render_resource::{Extent3d, TextureDimension, TextureFormat, TextureSampleType},
            texture::GpuImage,
        },
        tasks::block_on,
    };

    use super::*;

    // A lossless 2 × 4 grayscale PNG, with two 2 × 2 layer masks.
    const STRIP: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00, 0x81,
        0x84, 0xb1, 0xe5, 0x00, 0x00, 0x00, 0x14, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x60,
        0x60, 0x64, 0x70, 0xa8, 0x67, 0x68, 0x38, 0xc9, 0xf0, 0xef, 0x3f, 0x00, 0x0e, 0x2e, 0x04,
        0x07, 0xba, 0x5f, 0xec, 0xdf, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42,
        0x60, 0x82,
    ];

    // C022-I01: every normalized red sample must match the expanded texture.
    #[test]
    fn art016_overlay_r8_matches_the_original_linear_red_texels() {
        let root = Dir::default();
        root.insert_asset(Path::new("expanded.png"), STRIP.to_vec());
        root.insert_asset(Path::new("overlay.png"), STRIP.to_vec());
        let mut app = App::new();
        app.register_asset_source(
            AssetSourceId::Default,
            AssetSourceBuilder::new(move || Box::new(MemoryAssetReader { root: root.clone() })),
        )
        .add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin {
                meta_check: AssetMetaCheck::Never,
                watch_for_changes_override: Some(false),
                use_asset_processor_override: Some(false),
                ..default()
            },
        ))
        .init_asset::<Image>()
        .register_asset_loader(ImageLoader::new(CompressedImageFormats::empty()));
        let assets = app.world().resource::<AssetServer>().clone();
        let expanded = block_on(
            assets
                .load_builder()
                .with_settings(linear)
                .load_untyped_async("expanded.png"),
        )
        .expect("expanded overlay fixture")
        .typed::<Image>();
        let overlay = block_on(
            assets
                .load_builder()
                .with_settings(overlay_strip)
                .load_untyped_async("overlay.png"),
        )
        .expect("single-channel overlay fixture")
        .typed::<Image>();
        app.update();

        let images = app.world().resource::<Assets<Image>>();
        let mut expanded = images.get(&expanded).expect("expanded image").clone();
        let mut overlay = images.get(&overlay).expect("single-channel image").clone();
        assert_eq!(
            expanded.texture_descriptor.format,
            TextureFormat::Rgba8Unorm
        );
        assert_eq!(overlay.texture_descriptor.format, TextureFormat::R8Unorm);
        assert_eq!(overlay.sampler, expanded.sampler);
        assert_eq!(overlay.asset_usage, RenderAssetUsages::MAIN_WORLD);
        expanded
            .reinterpret_stacked_2d_as_array(2)
            .expect("two reference layers");
        assert!(prepare_layer_array(&mut overlay));
        assert_eq!(overlay.asset_usage, RenderAssetUsages::RENDER_WORLD);
        assert_eq!(
            overlay.texture_descriptor.size,
            Extent3d {
                width: 2,
                height: 2,
                depth_or_array_layers: 2,
            }
        );
        assert_eq!(
            overlay.texture_descriptor.size,
            expanded.texture_descriptor.size
        );
        let red = expanded
            .data
            .as_deref()
            .unwrap()
            .chunks_exact(4)
            .map(|rgba| rgba[0]);
        let samples = overlay.data.as_deref().unwrap();
        assert_eq!(samples, &[0, 1, 64, 127, 128, 201, 254, 255]);
        assert!(samples.iter().copied().eq(red));
        let original_pixels = samples.as_ptr();
        let uploaded = GpuImage::take_gpu_data(&mut overlay, None).expect("pixel handoff");
        assert!(overlay.data.is_none());
        assert_eq!(uploaded.data.as_deref().unwrap().as_ptr(), original_pixels);
        assert_eq!(uploaded.texture_descriptor, overlay.texture_descriptor);
        assert_eq!(uploaded.sampler, overlay.sampler);
        assert_eq!(
            uploaded.texture_view_descriptor,
            overlay.texture_view_descriptor
        );
        assert_eq!(
            TextureFormat::R8Unorm.sample_type(None, None),
            Some(TextureSampleType::Float { filterable: true }),
        );
    }

    #[test]
    fn art016_only_a_valid_identity_strip_becomes_render_only() {
        let image = |height: u32| {
            Image::new(
                Extent3d {
                    width: 2,
                    height,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                vec![0; (2 * height) as usize],
                TextureFormat::R8Unorm,
                RenderAssetUsages::MAIN_WORLD,
            )
        };

        for height in [1, 2] {
            let mut unstacked = image(height);
            assert!(!prepare_layer_array(&mut unstacked));
            assert_eq!(unstacked.asset_usage, RenderAssetUsages::MAIN_WORLD);
            assert_eq!(unstacked.height(), height);
            assert_eq!(
                unstacked.data.as_deref().unwrap(),
                vec![0; 2 * height as usize]
            );
            assert!(unstacked.texture_view_descriptor.is_none());
        }

        let mut stacked = image(4);
        assert!(prepare_layer_array(&mut stacked));
        assert_eq!(stacked.asset_usage, RenderAssetUsages::RENDER_WORLD);
        assert_eq!(stacked.texture_descriptor.size.depth_or_array_layers, 2);
        assert_eq!(
            stacked.texture_view_descriptor.unwrap().dimension,
            Some(TextureViewDimension::D2Array)
        );
    }
}
