//! Keep the field HUD, including its pointer hit areas, in proportion to the desktop viewport.

use bevy::{ecs::system::SystemParam, prelude::*, window::PrimaryWindow};

#[derive(Component, Clone, Copy)]
pub(in crate::game) enum HudDock {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
    /// A modal pinned by its top edge; it never shrinks below its authored size.
    ModalTop,
    /// A modal centred by its parent; it never shrinks below its authored size.
    ModalCentre,
}

impl HudDock {
    /// The transform that scales a panel by `scale` and keeps its pin in place. `resize`
    /// writes it when the scale changes; a panel spawned later asks for it as it is built.
    pub(in crate::game) fn transform(self, scale: f32) -> UiTransform {
        // Dense dialogs keep their authored size on small windows and grow with the HUD.
        let scale = match self {
            Self::ModalTop | Self::ModalCentre => scale.max(1.),
            _ => scale,
        };
        // Bevy scales around the centre. Move it by half of its growth to retain the pin.
        let half = (scale - 1.) * 50.;
        let (x, y) = match self {
            Self::TopLeft => (half, half),
            Self::TopRight => (-half, half),
            Self::BottomLeft => (half, -half),
            Self::BottomCenter => (0., -half),
            Self::BottomRight => (-half, -half),
            Self::ModalTop => (0., half),
            Self::ModalCentre => (0., 0.),
        };
        UiTransform {
            scale: Vec2::splat(scale),
            translation: Val2::new(percent(x), percent(y)),
            ..default()
        }
    }
}

/// The HUD scale for a window of this size.
pub(in crate::game) fn scale(window: &Window) -> f32 {
    (window.width() / 1500.)
        .min(window.height() / 835.)
        .clamp(0.85, 1.55)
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
        let scale = scale(window);
        if *self.last_scale == scale {
            return;
        }
        *self.last_scale = scale;
        for (dock, mut transform) in &mut self.panels {
            *transform = dock.transform(scale);
        }
    }
}

/// One line of text inside its own clipping slot: a long name is cut at the slot
/// edge and never wraps onto the next row or over the frame.
pub(in crate::game) fn line(
    commands: &mut Commands,
    parent: Entity,
    slot: Node,
    marker: impl Bundle,
    value: &str,
    font: TextFont,
    color: Color,
) -> Entity {
    let clip = commands
        .spawn((
            Node {
                overflow: Overflow::clip(),
                min_width: px(0),
                ..slot
            },
            ChildOf(parent),
        ))
        .id();
    commands.spawn((
        marker,
        Text::new(value),
        font,
        TextColor(color),
        TextLayout::default().with_no_wrap(),
        ChildOf(clip),
    ));
    clip
}
