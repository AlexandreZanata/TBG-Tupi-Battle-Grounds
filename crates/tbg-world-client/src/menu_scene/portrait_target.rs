//! Composite only the explorer's side of the stage through a transparent color attachment.

use bevy::{
    prelude::*,
    render::render_resource::{Extent3d, TextureFormat},
    ui::widget::NodeImageMode,
    window::PrimaryWindow,
};

const WIDTH_FRACTION: f32 = 0.53;

#[derive(Resource)]
pub(super) struct PortraitTarget(Handle<Image>);

fn extent(window: &Window) -> Extent3d {
    Extent3d {
        width: ((window.physical_width() as f32 * WIDTH_FRACTION).round() as u32).max(1),
        height: window.physical_height().max(1),
        depth_or_array_layers: 1,
    }
}

pub(super) fn create(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    window: &Window,
) -> Handle<Image> {
    let size = extent(window);
    let target = images.add(Image::new_target_texture(
        size.width,
        size.height,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(WIDTH_FRACTION * 100.0),
            height: percent(100),
            ..default()
        },
        ImageNode::new(target.clone()).with_mode(NodeImageMode::Stretch),
        GlobalZIndex(-1),
    ));
    commands.insert_resource(PortraitTarget(target.clone()));
    target
}

pub(super) fn resize(
    window: Single<Ref<Window>, With<PrimaryWindow>>,
    target: Res<PortraitTarget>,
    mut images: ResMut<Assets<Image>>,
) {
    if !window.is_changed() {
        return;
    }
    let size = extent(&window);
    if images
        .get(&target.0)
        .is_some_and(|image| image.texture_descriptor.size != size)
        && let Some(mut image) = images.get_mut(&target.0)
    {
        image.resize(size);
    }
}
