//! The driver workaround list, the camera marker and the clustering fallback it leads to
//! (C022-I01).

use super::*;
use bevy::light::cluster::GlobalClusterGpuSettings;

const NVIDIA: u32 = 0x10de;
const AMD: u32 = 0x1002;

fn adapter(vendor: u32, integrated: bool) -> Adapter {
    Adapter { vendor, integrated }
}

#[test]
fn c022_i01_linux_only_opts_out_of_the_unused_cooperative_matrix_feature() {
    let RenderCreation::Automatic(defaults) = RenderPlugin::default().render_creation else {
        panic!("expected automatic renderer defaults");
    };
    let RenderCreation::Automatic(settings) = render_plugin().render_creation else {
        panic!("expected automatic renderer selection");
    };
    let expected_disabled = if cfg!(target_os = "linux") {
        Some(
            defaults.disabled_features.unwrap_or_default()
                | WgpuFeatures::EXPERIMENTAL_COOPERATIVE_MATRIX,
        )
    } else {
        defaults.disabled_features
    };
    assert_eq!(settings.disabled_features, expected_disabled);
    assert_eq!(settings.features, defaults.features);
    assert!(
        !settings
            .features
            .contains(WgpuFeatures::EXPERIMENTAL_COOPERATIVE_MATRIX)
    );
}

#[test]
fn c022_i01_intel_integrated_graphics_use_the_safe_path() {
    assert_eq!(
        gpu_safe_mode(adapter(INTEL, true), None),
        GpuSafeMode::Safe(Reason::IntelIntegrated)
    );
}

#[test]
fn c022_i01_other_adapters_keep_the_fast_path() {
    for adapter in [
        // Intel Arc cards are discrete and not in the article.
        adapter(INTEL, false),
        adapter(AMD, true),
        adapter(NVIDIA, false),
    ] {
        assert_eq!(
            gpu_safe_mode(adapter, None),
            GpuSafeMode::Kept,
            "{adapter:?}"
        );
    }
}

#[test]
fn c022_i01_the_override_decides_first_and_unknown_values_are_ignored() {
    assert_eq!(
        gpu_safe_mode(adapter(NVIDIA, false), Some(" ON ")),
        GpuSafeMode::Safe(Reason::Requested)
    );
    assert_eq!(
        gpu_safe_mode(adapter(INTEL, true), Some("off")),
        GpuSafeMode::Kept
    );
    assert_eq!(
        gpu_safe_mode(adapter(INTEL, true), Some("maybe")),
        GpuSafeMode::Safe(Reason::IntelIntegrated)
    );
    assert_eq!(
        gpu_safe_mode(adapter(NVIDIA, false), Some("")),
        GpuSafeMode::Kept
    );
}

fn cluster_settings(gpu_clustering: Option<GlobalClusterGpuSettings>) -> GlobalClusterSettings {
    GlobalClusterSettings {
        supports_storage_buffers: true,
        clustered_decals_are_usable: true,
        gpu_clustering,
        max_uniform_buffer_clusterable_objects: 3,
        view_cluster_bindings_max_indices: 4,
    }
}

#[test]
fn c022_i01_safe_mode_clusters_lights_on_the_cpu_and_keeps_the_other_settings() {
    let gpu = GlobalClusterGpuSettings {
        initial_z_slice_list_capacity: 1,
        initial_index_list_capacity: 2,
    };
    let mut world = World::new();
    world.insert_resource(cluster_settings(Some(gpu)));
    disable_gpu_clustering(&mut world);
    let settings = world.resource::<GlobalClusterSettings>();
    assert!(settings.gpu_clustering.is_none());
    assert!(settings.supports_storage_buffers);
    assert!(settings.clustered_decals_are_usable);
    assert_eq!(settings.max_uniform_buffer_clusterable_objects, 3);
    assert_eq!(settings.view_cluster_bindings_max_indices, 4);

    // No renderer or no cluster settings (headless tools): nothing to change, no panic.
    let mut bare = World::new();
    disable_gpu_clustering(&mut bare);
}

fn app(choice: Option<GpuSafeMode>) -> App {
    let mut app = App::new();
    // Spawned before the plugin: only the PreStartup pass can mark it.
    let early = app.world_mut().spawn(Camera::default()).id();
    app.add_plugins(Plugin);
    if let Some(choice) = choice {
        app.insert_resource(choice);
    }
    app.insert_resource(Early(early));
    app
}

#[derive(Resource)]
struct Early(Entity);

fn marked(app: &mut App) -> (bool, bool) {
    let early = app.world().resource::<Early>().0;
    let late = app.world_mut().spawn(Camera::default()).id();
    app.update();
    let world = app.world();
    (
        world.entity(early).contains::<NoIndirectDrawing>(),
        world.entity(late).contains::<NoIndirectDrawing>(),
    )
}

#[test]
fn c022_i01_every_camera_draws_directly_when_the_workaround_applies() {
    let mut app = app(Some(GpuSafeMode::Safe(Reason::IntelIntegrated)));
    assert_eq!(marked(&mut app), (true, true));
}

#[test]
fn c022_i01_cameras_are_untouched_otherwise() {
    assert_eq!(marked(&mut app(Some(GpuSafeMode::Kept))), (false, false));
    // No renderer (headless tools): nothing is decided, nothing is marked.
    assert_eq!(marked(&mut app(None)), (false, false));
}
