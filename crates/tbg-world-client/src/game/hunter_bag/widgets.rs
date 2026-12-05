//! Shared satchel controls, item slots and equipment readouts.

use super::{Action, Locale};
use crate::{
    frontier_ui as theme,
    game::{
        hud::selector::Choice,
        i18n::{UiFont, ui_text_font},
    },
};
use bevy::{prelude::*, ui::RelativeCursorPosition};

pub(super) const NAVIGATION: Color = theme::GOLD;
pub(super) const AMBER: Color = theme::GOLD_BRIGHT;
pub(super) const PAPER: Color = theme::IVORY;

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
    pub fn slot(&mut self, parent: Entity, n: Node) -> Entity {
        self.cmds
            .spawn((
                Node {
                    border: UiRect::all(px(1.)),
                    border_radius: theme::small_radius(),
                    ..n
                },
                BackgroundColor(theme::CARD),
                BorderColor::all(theme::BORDER),
                RelativeCursorPosition::default(),
                ChildOf(parent),
            ))
            .id()
    }
    pub fn frame(&mut self, parent: Entity, n: Node) -> Entity {
        self.cmds
            .spawn((
                Node {
                    border: UiRect::all(px(1.)),
                    border_radius: theme::radius(),
                    ..n
                },
                BackgroundColor(theme::SURFACE),
                BorderColor::all(theme::BRONZE),
                RelativeCursorPosition::default(),
                ChildOf(parent),
            ))
            .id()
    }
    pub fn title(&mut self, parent: Entity, value: impl Into<String>, size: f32, slot: Node) {
        let clip = self.node(
            parent,
            Node {
                overflow: Overflow::clip(),
                ..slot
            },
        );
        self.cmds.spawn((
            Text::new(value),
            TextFont::from_font_size(size).with_font(theme::title_font(self.assets)),
            TextColor(PAPER),
            TextLayout::default().with_no_wrap(),
            ChildOf(clip),
        ));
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
    ) -> Entity {
        let clip = self.node(
            parent,
            Node {
                overflow: Overflow::clip(),
                ..slot
            },
        );
        self.cmds
            .spawn((
                Text::new(value),
                ui_text_font(self.font, size),
                TextColor(color),
                TextLayout::default().with_no_wrap(),
                ChildOf(clip),
            ))
            .id()
    }
    /// A selection ring and a distinct inset fill keep ownership and focus visible.
    pub fn select(&mut self, slot: Entity) {
        self.cmds
            .entity(slot)
            .insert((BorderColor::all(AMBER), BackgroundColor(theme::SELECTED)));
    }
    pub fn keycap(&mut self, parent: Entity, label: &str, selected: bool, node: Node) {
        let cap = self
            .cmds
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(px(1.)),
                    border_radius: theme::small_radius(),
                    ..node
                },
                BackgroundColor(if selected { AMBER } else { theme::DEEP }),
                BorderColor::all(if selected { AMBER } else { theme::BRONZE }),
                ChildOf(parent),
            ))
            .id();
        self.text(
            cap,
            label,
            13.,
            if selected { theme::DEEP } else { PAPER },
            Node::default(),
        );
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
                    border_radius: theme::small_radius(),
                    ..default()
                },
                BackgroundColor(if selected {
                    theme::SELECTED
                } else {
                    theme::CARD
                }),
                BorderColor::all(if selected { AMBER } else { theme::BORDER }),
                ChildOf(parent),
            ))
            .id();
        self.target(id, action);
        self.text(
            id,
            label,
            13.,
            if selected { AMBER } else { PAPER },
            Node::default(),
        );
        id
    }
    /// A track and its fill; the fill is returned so a live readout can resize it in place.
    pub fn bar(
        &mut self,
        parent: Entity,
        width: f32,
        height: f32,
        fraction: f32,
        fill: Color,
    ) -> Entity {
        let track = self
            .cmds
            .spawn((
                Node {
                    width: px(width),
                    height: px(height),
                    border_radius: theme::small_radius(),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(theme::ELEVATED),
                ChildOf(parent),
            ))
            .id();
        self.cmds
            .spawn((
                Node {
                    width: percent(100. * fraction.clamp(0., 1.)),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(fill),
                ChildOf(track),
            ))
            .id()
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
