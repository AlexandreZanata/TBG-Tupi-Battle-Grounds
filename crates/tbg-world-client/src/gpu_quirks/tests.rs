//! The driver workaround list and the camera marker it leads to (C022-I01).

use super::*;

const NVIDIA: u32 = 0x10de;
const AMD: u32 = 0x1002;

fn adapter(vendor: u32, integrated: bool) -> Adapter {
    Adapter { vendor, integrated }
}

#[test]
fn c022_i01_intel_integrated_graphics_on_windows_draw_directly() {
    assert_eq!(
        indirect_draws(adapter(INTEL, true), true, None),
        IndirectDraws::Off(Reason::IntelIntegratedOnWindows)
    );
}

#[test]
fn c022_i01_other_adapters_and_linux_keep_indirect_draws() {
    let kept = [
        // The Linux driver (Mesa) is a different implementation: measured there with them on.
        (adapter(INTEL, true), false),
        // Intel Arc cards are not in the article.
        (adapter(INTEL, false), true),
        (adapter(AMD, true), true),
        (adapter(NVIDIA, false), true),
    ];
    for (adapter, windows) in kept {
        assert_eq!(
            indirect_draws(adapter, windows, None),
            IndirectDraws::Kept,
            "{adapter:?} windows={windows}"
        );
    }
}

#[test]
fn c022_i01_the_override_decides_first_and_unknown_values_are_ignored() {
    assert_eq!(
        indirect_draws(adapter(NVIDIA, false), false, Some(" OFF ")),
        IndirectDraws::Off(Reason::Requested)
    );
    assert_eq!(
        indirect_draws(adapter(INTEL, true), true, Some("on")),
        IndirectDraws::Kept
    );
    assert_eq!(
        indirect_draws(adapter(INTEL, true), true, Some("maybe")),
        IndirectDraws::Off(Reason::IntelIntegratedOnWindows)
    );
    assert_eq!(
        indirect_draws(adapter(NVIDIA, false), false, Some("")),
        IndirectDraws::Kept
    );
}

fn app(choice: Option<IndirectDraws>) -> App {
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
    let mut app = app(Some(IndirectDraws::Off(Reason::IntelIntegratedOnWindows)));
    assert_eq!(marked(&mut app), (true, true));
}

#[test]
fn c022_i01_cameras_are_untouched_otherwise() {
    assert_eq!(marked(&mut app(Some(IndirectDraws::Kept))), (false, false));
    // No renderer (headless tools): nothing is decided, nothing is marked.
    assert_eq!(marked(&mut app(None)), (false, false));
}
