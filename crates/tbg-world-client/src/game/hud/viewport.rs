//! Keep the field HUD, including its pointer hit areas, in proportion to the desktop viewport.

use bevy::{ecs::system::SystemParam, prelude::*, window::PrimaryWindow};

#[derive(Component, Clone, Copy)]
pub(in crate::game) enum HudDock {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomCentre,
}

#[derive(SystemParam)]
pub(in crate::game) struct HudViewport<'w, 's> {
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    panels: Query<'w, 's, (&'static HudDock, &'static mut UiTransform)>,
    last_scale: Local<'s, f32>,
}

impl HudViewport<'_, '_> {
    pub(super) fn resize(&mut self) {
        let Ok(window) = self.windows.single() else {
            return;
        };
        let scale = (window.width() / 1500.)
            .min(window.height() / 835.)
            .clamp(0.85, 1.55);
        if *self.last_scale == scale {
            return;
        }
        *self.last_scale = scale;
        for (dock, mut transform) in &mut self.panels {
            // Bevy scales around the centre. Move it by half of its growth to retain the pin.
            let half = (scale - 1.) * 50.;
            let (x, y) = match dock {
                HudDock::TopLeft => (half, half),
                HudDock::TopRight => (-half, half),
                HudDock::BottomLeft => (half, -half),
                HudDock::BottomCentre => (0., -half),
            };
            *transform = UiTransform {
                scale: Vec2::splat(scale),
                translation: Val2::new(percent(x), percent(y)),
                ..default()
            };
        }
    }
}

/// Bevy draws ImageNode inside the content rectangle. A separate, unpadded child
/// keeps the stamped frame behind the entire panel, including its text padding.
pub(in crate::game) fn metal_frame(
    commands: &mut Commands,
    root: Entity,
    assets: &AssetServer,
    texture: &'static str,
) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
            bottom: px(0),
            ..default()
        },
        ZIndex(-1),
        ImageNode::new(assets.load(texture)),
        ChildOf(root),
    ));
}
