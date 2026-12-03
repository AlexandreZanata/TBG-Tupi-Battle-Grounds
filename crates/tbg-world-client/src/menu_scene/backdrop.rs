//! Lower camera pass for a screen-covering landscape with a centered crop.

use bevy::{
    camera::visibility::RenderLayers, prelude::*, ui::widget::NodeImageMode, window::PrimaryWindow,
};

#[derive(Component)]
pub(super) struct Backdrop;

pub(super) fn setup(mut commands: Commands) {
    commands.spawn((Camera2d, IsDefaultUiCamera, RenderLayers::none(), Msaa::Off));
    commands.spawn((
        Backdrop,
        GlobalZIndex(-2),
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode::default().with_mode(NodeImageMode::Stretch),
    ));
}

pub(super) fn fit(
    window: Single<&Window, With<PrimaryWindow>>,
    server: Res<AssetServer>,
    mut backdrop: Single<&mut ImageNode, With<Backdrop>>,
    mut previous: Local<UVec2>,
) {
    let size = window.physical_size();
    if *previous == size || size.min_element() == 0 {
        return;
    }
    *previous = size;
    let (path, source) = if size.x <= 1280 && size.y <= 720 {
        ("ui/main_menu/frontier_1280.png", Vec2::new(1280.0, 720.0))
    } else {
        ("ui/main_menu/frontier.png", Vec2::new(1672.0, 941.0))
    };
    let scale = (size.as_vec2() / source).max_element();
    backdrop.image = server.load(path);
    backdrop.rect = Some(Rect::from_center_size(source * 0.5, size.as_vec2() / scale));
}
