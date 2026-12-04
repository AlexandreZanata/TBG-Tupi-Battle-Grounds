//! Lower camera pass for a screen-covering landscape with a centered crop.

use super::IllustratedLogin;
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
    illustration: Option<Res<IllustratedLogin>>,
    #[cfg(not(target_arch = "wasm32"))] form: Option<Res<crate::launcher::form::Form>>,
    mut backdrop: Single<&mut ImageNode, With<Backdrop>>,
    mut previous: Local<Option<(UVec2, bool)>>,
) {
    let size = window.physical_size();
    let illustrated = illustration.is_some();
    #[cfg(not(target_arch = "wasm32"))]
    let illustrated = illustrated
        && form
            .as_deref()
            .and_then(|form| form.preview_appearance())
            .is_none();
    if *previous == Some((size, illustrated)) || size.min_element() == 0 {
        return;
    }
    *previous = Some((size, illustrated));
    let (path, source) = if illustrated {
        (IllustratedLogin::IMAGE, Vec2::new(1920.0, 1080.0))
    } else if size.x <= 1280 && size.y <= 720 {
        ("ui/main_menu/frontier_1280.png", Vec2::new(1280.0, 720.0))
    } else {
        ("ui/main_menu/frontier.png", Vec2::new(1672.0, 941.0))
    };
    let scale = (size.as_vec2() / source).max_element();
    backdrop.image = server.load(path);
    backdrop.rect = Some(Rect::from_center_size(source * 0.5, size.as_vec2() / scale));
}
