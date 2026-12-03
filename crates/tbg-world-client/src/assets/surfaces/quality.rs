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
    image::ImageSampler,
    prelude::*,
    render::{
        Extract, ExtractSchedule, RenderApp, render_asset::RenderAssets, renderer::RenderDevice,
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
        .add_systems(PostUpdate, select);
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.add_systems(ExtractSchedule, update_gpu_samplers);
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
