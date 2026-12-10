//! Renders the world below the window's resolution on the profiles that ask for it and
//! stretches it over the window, beneath an interface still drawn at full resolution.
//!
//! The offscreen target's scale factor keeps its logical size equal to the window's, so
//! cursor rays, nameplates and markers project exactly as they do at full resolution. At a
//! scale of 1 the world camera draws to the window directly, with no extra pass.

use bevy::{
    camera::{ImageRenderTarget, RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureFormat},
    ui::{UiTargetCamera, widget::NodeImageMode},
    window::PrimaryWindow,
};

use super::WorldCamera;
use crate::game::settings::SettingsState;

/// The offscreen world image and the camera that presents it with the interface.
#[derive(Resource)]
pub(in crate::game) struct ScaledWorld {
    image: Handle<Image>,
    presenter: Entity,
    canvas: Entity,
    size: UVec2,
    logical_width: f32,
    active_camera: Option<Entity>,
}

fn size(window: &Window, scale: f32) -> UVec2 {
    (window.physical_size().as_vec2() * scale)
        .round()
        .as_uvec2()
        .max(UVec2::ONE)
}

fn target(image: Handle<Image>, size: UVec2, logical_width: f32) -> RenderTarget {
    // Logical size is physical size over the scale factor: this one matches the window's.
    let scale_factor = size.x as f32 / logical_width.max(1.0);
    RenderTarget::Image(ImageRenderTarget {
        handle: image,
        scale_factor,
    })
}

pub(in crate::game) fn apply(
    settings: Res<SettingsState>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Query<(Entity, &mut Projection, Has<IsDefaultUiCamera>), With<WorldCamera>>,
    mut presenters: Query<&mut Camera, Without<WorldCamera>>,
    scaled: Option<ResMut<ScaledWorld>>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let Ok((camera, mut projection, default_ui)) = camera.single_mut() else {
        return;
    };
    let scale = settings.detail.budget().render_scale;
    if scale >= 1.0 && !default_ui {
        commands.entity(camera).insert(IsDefaultUiCamera);
    }
    match (scale < 1.0, scaled) {
        (false, None) => (),
        (false, Some(mut scaled)) => {
            if let Some(previous) = scaled.active_camera {
                scaled.active_camera = None;
                scaled.set_visible(&mut commands, &mut presenters, false);
                if previous == camera {
                    change_target(
                        &mut commands,
                        camera,
                        &mut projection,
                        RenderTarget::default(),
                    );
                }
            }
        }
        (true, None) => {
            let scaled = present(
                &mut commands,
                &mut images,
                size(&window, scale),
                window.width(),
                camera,
            );
            commands.entity(camera).remove::<IsDefaultUiCamera>();
            change_target(&mut commands, camera, &mut projection, scaled.target());
            commands.insert_resource(scaled);
        }
        // `Window` also changes with every cursor move, so compare what the target depends on.
        (true, Some(mut scaled)) => {
            let wanted = size(&window, scale);
            let switching = scaled.active_camera != Some(camera);
            if !switching && scaled.size == wanted && scaled.logical_width == window.width() {
                return;
            }
            if scaled.size != wanted
                && let Some(mut image) = images.get_mut(&scaled.image)
            {
                image.resize(Extent3d {
                    width: wanted.x,
                    height: wanted.y,
                    depth_or_array_layers: 1,
                });
            }
            scaled.size = wanted;
            scaled.logical_width = window.width();
            if switching {
                scaled.active_camera = Some(camera);
                commands.entity(camera).remove::<IsDefaultUiCamera>();
                scaled.set_visible(&mut commands, &mut presenters, true);
            }
            change_target(&mut commands, camera, &mut projection, scaled.target());
        }
    }
}

fn change_target(
    commands: &mut Commands,
    camera: Entity,
    projection: &mut Mut<Projection>,
    target: RenderTarget,
) {
    commands.entity(camera).insert(target);
    // Bevy 0.20 only refreshes cached target size and projection after image/window events
    // or a changed projection. An existing target can be rebound without producing an event.
    projection.set_changed();
}

impl ScaledWorld {
    fn target(&self) -> RenderTarget {
        target(self.image.clone(), self.size, self.logical_width)
    }

    fn set_visible(
        &self,
        commands: &mut Commands,
        presenters: &mut Query<&mut Camera, Without<WorldCamera>>,
        visible: bool,
    ) {
        // Keep the image alive across a profile switch. A frame already sent to the
        // render world may still reference it. Inactive cameras submit no extra pass.
        if let Ok(mut presenter) = presenters.get_mut(self.presenter) {
            presenter.is_active = visible;
        }
        let mut presenter = commands.entity(self.presenter);
        let visibility = if visible {
            presenter.insert(IsDefaultUiCamera);
            Visibility::Inherited
        } else {
            presenter.remove::<IsDefaultUiCamera>();
            Visibility::Hidden
        };
        commands.entity(self.canvas).insert(visibility);
    }
}

fn present(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    size: UVec2,
    logical_width: f32,
    camera: Entity,
) -> ScaledWorld {
    let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    image.sampler = ImageSampler::linear();
    let image = images.add(image);
    // The world camera already tonemapped and dithered this image.
    let presenter = commands
        .spawn((
            Camera2d,
            Camera {
                order: 1,
                ..default()
            },
            IsDefaultUiCamera,
            RenderLayers::none(),
            Msaa::Off,
            Tonemapping::None,
            DebandDither::Disabled,
        ))
        .id();
    // Bound to its camera, photo mode leaves it in place while it hides the interface.
    let canvas = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            ImageNode::new(image.clone()).with_mode(NodeImageMode::Stretch),
            UiTargetCamera(presenter),
            GlobalZIndex(i32::MIN),
        ))
        .id();
    ScaledWorld {
        image,
        presenter,
        canvas,
        size,
        logical_width,
        active_camera: Some(camera),
    }
}
