//! Compact Bevy nodes for stamped brass controls, labeled slots and the drawn metal panels.

use super::{Action, Locale};
use crate::game::{
    hud::{selector::Choice, theme},
    i18n::{UiFont, ui_text_font},
};
use bevy::{prelude::*, ui::RelativeCursorPosition};

pub(super) const LINE: Color = Color::srgb(0.34, 0.34, 0.28);
pub(super) const CYAN: Color = Color::srgb(0.36, 0.85, 0.81);
pub(super) const AMBER: Color = Color::srgb(0.93, 0.69, 0.32);
pub(super) const PAPER: Color = theme::TEXT_IVORY;

pub(super) struct Kit<'a, 'w, 's> {
    pub cmds: &'a mut Commands<'w, 's>,
    pub assets: &'a AssetServer,
    pub font: &'a UiFont,
    pub lang: Locale,
    pub order: usize,
}
impl Kit<'_, '_, '_> {
    pub fn node(&mut self, parent: Entity, n: Node) -> Entity {
        self.cmds.spawn((n, ChildOf(parent))).id()
    }
    /// A flat colored box, such as a durability bar.
    pub fn fill(&mut self, parent: Entity, n: Node, color: Color) -> Entity {
        self.cmds
            .spawn((n, BackgroundColor(color), ChildOf(parent)))
            .id()
    }
    /// An item slot whose frame spans the whole slot. Bevy keeps an image's aspect ratio, so an
    /// unsliced 82 × 68 skin would shrink to a small box that wide weapon renders overflow.
    pub fn slot(&mut self, parent: Entity, n: Node) -> Entity {
        let skin = ImageNode::new(self.assets.load("ui/field-kit/slot.png")).with_mode(
            bevy::ui::widget::NodeImageMode::Sliced(TextureSlicer {
                border: BorderRect::all(12.),
                center_scale_mode: SliceScaleMode::Stretch,
                sides_scale_mode: SliceScaleMode::Stretch,
                max_corner_scale: 1.,
            }),
        );
        self.cmds
            .spawn((n, skin, RelativeCursorPosition::default(), ChildOf(parent)))
            .id()
    }
    /// A stamped panel whose corners keep their drawn size at any panel size.
    pub fn frame(&mut self, parent: Entity, n: Node, skin: &'static str) -> Entity {
        self.cmds
            .spawn((
                n,
                crate::game::hud::viewport::sliced_skin(self.assets, skin),
                RelativeCursorPosition::default(),
                ChildOf(parent),
            ))
            .id()
    }
    pub fn text(
        &mut self,
        parent: Entity,
        value: impl Into<String>,
        size: f32,
        color: Color,
        n: Node,
    ) -> Entity {
        self.cmds
            .spawn((
                n,
                Text::new(value),
                ui_text_font(self.font, size),
                TextColor(color),
                ChildOf(parent),
            ))
            .id()
    }
    /// One clipped line: a long title is cut at its slot and never wraps over a neighbour.
    pub fn line(
        &mut self,
        parent: Entity,
        value: impl Into<String>,
        size: f32,
        color: Color,
        slot: Node,
    ) {
        let clip = self.node(
            parent,
            Node {
                overflow: Overflow::clip(),
                ..slot
            },
        );
        self.cmds.spawn((
            Text::new(value),
            ui_text_font(self.font, size),
            TextColor(color),
            TextLayout::default().with_no_wrap(),
            ChildOf(clip),
        ));
    }
    /// A selection ring drawn over the slot, leaving the stamped slot art where it is.
    pub fn ring(&mut self, slot: Entity, color: Color, width: f32) {
        self.cmds.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                bottom: px(0),
                border: UiRect::all(px(width)),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BorderColor::all(color),
            ChildOf(slot),
        ));
    }
    pub fn image(&mut self, parent: Entity, path: &'static str, n: Node) {
        self.cmds
            .spawn((n, ImageNode::new(self.assets.load(path)), ChildOf(parent)));
    }
    pub fn target(&mut self, id: Entity, action: Action) {
        self.cmds.entity(id).insert((
            action,
            Choice::Satchel(self.order, action),
            RelativeCursorPosition::default(),
        ));
        self.order += 1;
    }
    pub fn button(
        &mut self,
        parent: Entity,
        label: impl Into<String>,
        action: Action,
        selected: bool,
        width: f32,
    ) -> Entity {
        let id = self
            .cmds
            .spawn((
                Node {
                    width: px(width),
                    height: px(27),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BackgroundColor(if selected {
                    Color::srgb(0.10, 0.22, 0.23)
                } else {
                    Color::srgb(0.11, 0.13, 0.13)
                }),
                BorderColor::all(if selected { CYAN } else { LINE }),
                ChildOf(parent),
            ))
            .id();
        self.target(id, action);
        self.text(
            id,
            label,
            11.,
            if selected { Color::WHITE } else { PAPER },
            Node::default(),
        );
        id
    }
    pub fn bar(&mut self, parent: Entity, width: f32, height: f32, fraction: f32, fill: Color) {
        let track = self
            .cmds
            .spawn((
                Node {
                    width: px(width),
                    height: px(height),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.035, 0.05, 0.05)),
                ChildOf(parent),
            ))
            .id();
        self.cmds.spawn((
            Node {
                width: percent(100. * fraction.clamp(0., 1.)),
                height: percent(100),
                ..default()
            },
            BackgroundColor(fill),
            ChildOf(track),
        ));
    }
}
/// Shorten a caption to `max` characters, ending in an ellipsis when it was cut.
pub(super) fn ellipsis(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(max.saturating_sub(1)).collect();
    cut.truncate(cut.trim_end().len());
    cut.push('…');
    cut
}
pub(super) fn abs(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(x),
        top: px(y),
        width: px(w),
        height: px(h),
        ..default()
    }
}
pub(super) fn anchor(x: f32, bottom: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(x),
        bottom: px(bottom),
        width: px(w),
        height: px(h),
        ..default()
    }
}
pub(super) fn row() -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: px(5),
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::ellipsis;

    #[test]
    fn captions_are_cut_on_character_boundaries_with_an_ellipsis() {
        assert_eq!(ellipsis("Besta Tupi", 15), "Besta Tupi");
        assert_eq!(ellipsis("Sela de anquilossauro", 15), "Sela de anquil…");
        // Accented letters count as one character and are never split.
        assert_eq!(ellipsis("Mochila de Explorador é", 9), "Mochila…");
        assert_eq!(ellipsis("Criação", 7), "Criação");
        assert_eq!(ellipsis("Criações", 7), "Criaçõ…");
    }
}
