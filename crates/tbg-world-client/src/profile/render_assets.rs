//! Count prepared image allocations and extracted mesh materials at the end of a run.

use std::{
    collections::{BTreeMap, HashSet},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use bevy::{
    pbr::RenderMaterialInstances,
    prelude::*,
    render::{Render, RenderApp, RenderSystems, render_asset::RenderAssets, texture::GpuImage},
};
use serde::Serialize;

#[derive(Clone, Resource, Default)]
pub(super) struct AssetProbe(Arc<Probe>);
#[derive(Default)]
struct Probe {
    requested: AtomicBool,
    result: OnceLock<RenderSnapshot>,
}

#[derive(Default)]
pub(super) struct RenderSnapshot {
    pub(super) images: ImageBudget,
    pub(super) material_ids: usize,
    pub(super) material_instances: usize,
}

#[derive(Default, Serialize)]
pub(super) struct ImageBudget {
    unique_textures: usize,
    descriptor_bytes: u64,
    textures_with_unknown_layout: usize,
    formats: BTreeMap<String, FormatBudget>,
    representative_surfaces: Vec<SurfaceAllocation>,
    /// Every counted allocation, largest first, so the total can be attributed.
    resident_images: Vec<SurfaceAllocation>,
}

#[derive(Serialize)]
struct SurfaceAllocation {
    source: String,
    role: String,
    format: String,
    width: u32,
    height: u32,
    layers: u32,
    mip_levels: u32,
    descriptor_bytes: u64,
}
#[derive(Default, Serialize)]
struct FormatBudget {
    textures: usize,
    mip_levels: u64,
    bytes: u64,
}

pub(super) fn install(app: &mut App) {
    let probe = AssetProbe::default();
    app.insert_resource(probe.clone());
    let asset_server = app.world().resource::<AssetServer>().clone();
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .insert_resource(ProfilePaths(asset_server))
            .insert_resource(probe)
            .add_systems(Render, measure.in_set(RenderSystems::Cleanup));
    } else {
        probe.0.result.set(RenderSnapshot::default()).ok();
    }
}
impl AssetProbe {
    pub(super) fn requested(&self) -> bool {
        self.0.requested.load(Ordering::Relaxed)
    }
    pub(super) fn result(&self) -> Option<&RenderSnapshot> {
        self.0.requested.store(true, Ordering::Relaxed);
        self.0.result.get()
    }
}

#[derive(Resource)]
struct ProfilePaths(AssetServer);

fn representative(path: Option<&str>, label: Option<&str>) -> Option<(String, String)> {
    let label = label.unwrap_or_default();
    if let Some(role) = label.strip_prefix("Origins terrain ") {
        return Some(("terrain array".to_owned(), role.to_owned()));
    }
    let path = path?;
    let source = path.split_once("#Texture")?.0;
    let family = source.split('/').nth(1)?;
    let interesting = matches!(
        family,
        "outpost_stable_a"
            | "forest_tree_a"
            | "forest_tree_b"
            | "forest_cecropia_a"
            | "forest_fern_a"
            | "human_base"
            | "frontier_soldier"
            | "relic_scout"
            | "farmer_grower"
            | "farmer_storekeeper"
            | "farmer_carter"
    ) || family.starts_with("raptor_forest");
    interesting.then(|| {
        (
            path.to_owned(),
            label
                .strip_prefix("Origins glTF ")
                .unwrap_or("unlabeled GLB image")
                .to_owned(),
        )
    })
}

fn measure(
    paths: Res<ProfilePaths>,
    probe: Res<AssetProbe>,
    images: Res<RenderAssets<GpuImage>>,
    materials: Option<Res<RenderMaterialInstances>>,
) {
    if !probe.requested() || probe.0.result.get().is_some() {
        return;
    }
    let mut report = ImageBudget::default();
    let mut seen = HashSet::new();
    for (id, image) in images.iter() {
        if !seen.insert(image.texture.id()) {
            continue;
        }
        report.unique_textures += 1;
        let d = &image.texture_descriptor;
        let group = report.formats.entry(format!("{:?}", d.format)).or_default();
        group.textures += 1;
        group.mip_levels += u64::from(d.mip_level_count);
        let Some(block_bytes) = d.format.block_copy_size(None) else {
            report.textures_with_unknown_layout += 1;
            continue;
        };
        let (block_w, block_h) = d.format.block_dimensions();
        let mut allocated = 0;
        for mip in 0..d.mip_level_count {
            let size = d.size.mip_level_size(mip, d.dimension);
            let bytes = u64::from(size.width.div_ceil(block_w))
                * u64::from(size.height.div_ceil(block_h))
                * u64::from(size.depth_or_array_layers)
                * u64::from(block_bytes)
                * u64::from(d.sample_count);
            group.bytes += bytes;
            allocated += bytes;
        }
        report.descriptor_bytes += allocated;
        let path = paths
            .0
            .get_path(id)
            .map(|p| p.to_string().replace('\\', "/"));
        let allocation = |source: String, role: String| SurfaceAllocation {
            source,
            role,
            format: format!("{:?}", d.format),
            width: d.size.width,
            height: d.size.height,
            layers: d.size.depth_or_array_layers,
            mip_levels: d.mip_level_count,
            descriptor_bytes: allocated,
        };
        if let Some((source, role)) = representative(path.as_deref(), d.label) {
            report
                .representative_surfaces
                .push(allocation(source, role));
        }
        report.resident_images.push(allocation(
            path.unwrap_or_else(|| "runtime image".to_owned()),
            d.label.unwrap_or("unlabeled").to_owned(),
        ));
    }
    report
        .representative_surfaces
        .sort_by(|a, b| (&a.source, &a.role).cmp(&(&b.source, &b.role)));
    report.resident_images.sort_by(|a, b| {
        (b.descriptor_bytes, &a.source, &a.role).cmp(&(a.descriptor_bytes, &b.source, &b.role))
    });
    let mut ids = HashSet::new();
    let instances = materials.map_or(0, |materials| {
        ids.extend(
            materials
                .instances
                .values()
                .map(|instance| instance.asset_id),
        );
        materials.instances.len()
    });
    let _ = probe.0.result.set(RenderSnapshot {
        images: report,
        material_ids: ids.len(),
        material_instances: instances,
    });
}
