//! Switch only the world surface samplers when the player selects a detail preset.

use std::sync::{
    Arc,
    atomic::{AtomicU16, Ordering},
};

use crate::{
    game::settings::{SettingsState, quality::Detail},
    scenery::wind::Foliage,
};
use bevy::{
    asset::{AssetEvent, AssetEventSystems},
    image::{ImageSampler, ImageSamplerDescriptor},
    platform::collections::HashMap,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        erased_render_asset::prepare_erased_assets,
        render_asset::{AssetExtractionSystems, ExtractedAssets, RenderAssets, prepare_assets},
        renderer::RenderDevice,
        texture::GpuImage,
    },
};

#[derive(Clone, Resource)]
pub(super) struct FilterQuality(Arc<AtomicU16>);

impl FilterQuality {
    pub(super) fn clamp(&self) -> u16 {
        self.0.load(Ordering::Relaxed)
    }
}

pub(super) fn install(app: &mut App) -> FilterQuality {
    let quality = FilterQuality(Arc::new(AtomicU16::new(8)));
    app.insert_resource(quality.clone())
        .add_systems(PreStartup, select)
        .add_systems(
            PostUpdate,
            (
                select.before(AssetEventSystems),
                normalize_added_images.after(AssetEventSystems),
            ),
        );
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .init_resource::<QueuedSamplers>()
            .add_systems(
                ExtractSchedule,
                (update_gpu_samplers, track_queued_images).after(AssetExtractionSystems),
            )
            .add_systems(
                Render,
                apply_queued_samplers
                    .in_set(RenderSystems::PrepareAssets)
                    .after(prepare_assets::<GpuImage>)
                    .before(prepare_erased_assets::<MeshMaterial3d<StandardMaterial>>)
                    .before(prepare_erased_assets::<MeshMaterial3d<Foliage>>),
            );
    }
    quality
}

fn world_image(image: &Image) -> bool {
    image
        .texture_descriptor
        .label
        .is_some_and(|name| name.starts_with("Origins glTF "))
}

fn select(
    settings: Option<Res<SettingsState>>,
    quality: Res<FilterQuality>,
    mut images: ResMut<Assets<Image>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut foliage: Option<ResMut<Assets<Foliage>>>,
) {
    let Some(settings) = settings else { return };
    let clamp = match settings.detail {
        Detail::Low => 2,
        Detail::Medium => 4,
        Detail::High => 8,
        Detail::Ultra => 16,
    };
    if quality.clamp() == clamp {
        return;
    }
    quality.0.store(clamp, Ordering::Relaxed);
    let ids: bevy::platform::collections::HashSet<_> = images
        .iter()
        .filter(|(_, img)| world_image(img))
        .map(|(id, _)| id)
        .collect();
    for id in &ids {
        if let Some(img) = images.get_mut_untracked(*id) {
            img.sampler
                .get_or_init_descriptor()
                .set_anisotropic_filter(clamp);
        }
    }
    // Bevy materials retain their sampler bind group. Reprepare only PBR materials using
    // one of these GLB images; there is no image upload or mesh work on a quality change.
    let references_surface = |mat: &StandardMaterial| {
        [
            &mat.base_color_texture,
            &mat.normal_map_texture,
            &mat.metallic_roughness_texture,
            &mat.emissive_texture,
            &mat.occlusion_texture,
        ]
        .into_iter()
        .flatten()
        .any(|image| ids.contains(&image.id()))
    };
    if let Some(materials) = materials.as_mut() {
        let changed: Vec<_> = materials
            .iter()
            .filter(|(_, m)| references_surface(m))
            .map(|(id, _)| id)
            .collect();
        for id in changed {
            if let Some(mat) = materials.get_mut(id) {
                mat.into_inner();
            }
        }
    }
    if let Some(foliage) = foliage.as_mut() {
        let changed: Vec<_> = foliage
            .iter()
            .filter(|(_, m)| references_surface(&m.base))
            .map(|(id, _)| id)
            .collect();
        for id in changed {
            if let Some(mat) = foliage.get_mut(id) {
                mat.into_inner();
            }
        }
    }
}

/// A loader may finish with the previous preset after the main world selected a new one.
fn normalize_added_images(
    quality: Res<FilterQuality>,
    mut events: MessageReader<AssetEvent<Image>>,
    mut images: ResMut<Assets<Image>>,
) {
    let clamp = quality.clamp();
    for event in events.read() {
        if let AssetEvent::Added { id } = *event
            && let Some(image) = images
                .get_mut_untracked(id)
                .filter(|image| world_image(image))
        {
            // This image is already queued for its first extraction. Change metadata only.
            image
                .sampler
                .get_or_init_descriptor()
                .set_anisotropic_filter(clamp);
        }
    }
}

/// Only images whose extracted GPU upload has not yet been observed.
#[derive(Default, Resource)]
struct QueuedSamplers {
    clamp: u16,
    images: HashMap<AssetId<Image>, ImageSamplerDescriptor>,
}

fn track_queued_images(
    quality: Extract<Res<FilterQuality>>,
    mut extracted: ResMut<ExtractedAssets<GpuImage>>,
    mut queued: ResMut<QueuedSamplers>,
) {
    let clamp = quality.clamp();
    if queued.clamp != clamp || !extracted.extracted.is_empty() || !extracted.removed.is_empty() {
        queued.track(clamp, &mut extracted);
    }
}

impl QueuedSamplers {
    fn track(&mut self, clamp: u16, extracted: &mut ExtractedAssets<GpuImage>) {
        self.clamp = clamp;
        for id in &extracted.removed {
            self.images.remove(id);
        }
        for (id, image) in &mut extracted.extracted {
            if world_image(image) {
                let sampler = image
                    .sampler
                    .get_or_init_descriptor()
                    .set_anisotropic_filter(clamp);
                self.images.insert(*id, sampler.clone());
            } else {
                self.images.remove(id);
            }
        }
    }
}

fn apply_queued_samplers(
    device: Res<RenderDevice>,
    mut queued: ResMut<QueuedSamplers>,
    mut resident: ResMut<RenderAssets<GpuImage>>,
) {
    if queued.images.is_empty() {
        return;
    }

    let clamp = queued.clamp;
    queued.images.retain(|id, sampler| {
        let Some(gpu) = resident.get_mut(*id) else {
            return true;
        };
        // The upload budget may have deferred an extracted Image through a preset change.
        // Replacing only its sampler keeps the uploaded pixels and precedes material preparation.
        if sampler.anisotropy_clamp != clamp {
            sampler.set_anisotropic_filter(clamp);
            gpu.sampler = device.create_sampler(&sampler.as_wgpu());
        }
        false
    });
}

fn update_gpu_samplers(
    quality: Extract<Res<FilterQuality>>,
    images: Extract<Res<Assets<Image>>>,
    device: Option<Res<RenderDevice>>,
    mut resident: ResMut<RenderAssets<GpuImage>>,
    mut previous: Local<u16>,
) {
    let clamp = quality.clamp();
    if *previous == clamp {
        return;
    }
    let Some(device) = device else { return };
    for (id, image) in images.iter().filter(|(_, image)| world_image(image)) {
        if let ImageSampler::Descriptor(desc) = &image.sampler
            && let Some(gpu) = resident.get_mut(id)
        {
            gpu.sampler = device.create_sampler(&desc.as_wgpu());
        }
    }
    *previous = clamp;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        app::TaskPoolPlugin,
        asset::{AssetApp, AssetPlugin, RenderAssetUsages},
    };

    #[test]
    fn extracted_world_images_keep_their_upload_clamp_until_prepared_or_removed() {
        let mut images = Assets::<Image>::default();
        let mut world = Image::default();
        world.texture_descriptor.label = Some("Origins glTF alpha-tested albedo");
        let ordinary = Image::default();
        let world_handle = images.add(world.clone());
        let ordinary_handle = images.add(ordinary.clone());
        let mut extracted = ExtractedAssets::<GpuImage>::default();
        extracted.extracted = vec![(world_handle.id(), world), (ordinary_handle.id(), ordinary)];

        let mut queued = QueuedSamplers::default();
        queued.track(16, &mut extracted);
        assert_eq!(queued.images.len(), 1);
        let ImageSampler::Descriptor(sampler) = &extracted.extracted[0].1.sampler else {
            panic!("the extracting system should set a descriptor");
        };
        assert_eq!(sampler.anisotropy_clamp, 16);

        extracted.extracted.clear();
        queued.track(2, &mut extracted);
        assert_eq!(queued.clamp, 2);
        assert_eq!(queued.images[&world_handle.id()].anisotropy_clamp, 16);

        extracted.removed.insert(world_handle.id());
        queued.track(2, &mut extracted);
        assert!(queued.images.is_empty());
    }

    #[test]
    fn an_image_registered_after_a_profile_switch_uses_the_current_filter() {
        let mut app = App::new();
        let mut settings = SettingsState::default();
        settings.detail = Detail::Ultra;
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(settings);
        let quality = install(&mut app);
        app.update();

        let mut late = Image::default();
        late.asset_usage = RenderAssetUsages::RENDER_WORLD;
        late.sampler
            .get_or_init_descriptor()
            .set_anisotropic_filter(quality.clamp());
        let ordinary = late.clone();
        late.texture_descriptor.label = Some("Origins glTF alpha-tested albedo");
        assert_eq!(quality.clamp(), 16);

        app.world_mut().resource_mut::<SettingsState>().detail = Detail::Low;
        app.update();
        assert_eq!(quality.clamp(), 2);

        let server = app.world().resource::<AssetServer>();
        let world_handle = server.add(late);
        let ordinary_handle = server.add(ordinary);
        assert!(
            app.world()
                .resource::<Assets<Image>>()
                .get(world_handle.id())
                .is_none()
        );
        app.update();

        let images = app.world().resource::<Assets<Image>>();
        let clamp = |handle: &Handle<Image>| match &images.get(handle.id()).unwrap().sampler {
            ImageSampler::Descriptor(descriptor) => descriptor.anisotropy_clamp,
            ImageSampler::Default => panic!("the loader supplied a sampler descriptor"),
        };
        assert_eq!(clamp(&world_handle), 2);
        assert_eq!(clamp(&ordinary_handle), 16);
    }
}
