//! Shared drawing kit for city counter panels (market, workshop): the Explorer City palette,
//! rows, labels, icons and buttons that carry a panel's own button component.
use crate::game::{
    hunter_bag::{item_icon, item_title},
    i18n::{self, Locale, UiFont},
};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};

pub(in crate::game) const INK: Color = Color::srgb(0.052, 0.077, 0.066);
pub(in crate::game) const CARD: Color = Color::srgb(0.09, 0.13, 0.105);
pub(in crate::game) const PICK: Color = Color::srgb(0.17, 0.23, 0.17);
pub(in crate::game) const GOLD: Color = Color::srgb(0.89, 0.72, 0.44);
pub(in crate::game) const EDGE: Color = Color::srgb(0.41, 0.34, 0.23);
pub(in crate::game) const PAPER: Color = Color::srgb(0.95, 0.92, 0.83);
pub(in crate::game) const MUTED: Color = Color::srgb(0.73, 0.76, 0.66);
pub(in crate::game) const GOOD: Color = Color::srgb(0.55, 0.82, 0.52);
pub(in crate::game) const BAD: Color = Color::srgb(0.92, 0.52, 0.42);

#[derive(Deserialize)]
struct Loot {
    rarity: BTreeMap<String, u8>,
}

/// The same rarity table the authority uses for ground drops.
static RARITY: LazyLock<BTreeMap<String, u8>> = LazyLock::new(|| {
    serde_json::from_str::<Loot>(include_str!("../../../../content/ground-loot.json"))
        .map(|l| l.rarity)
        .unwrap_or_default()
});

/// The ground-drop rarity of an item, else the catalog's.
pub(in crate::game) fn rarity(id: &str) -> u8 {
    RARITY
        .get(id)
        .copied()
        .unwrap_or_else(|| crate::game::hunter_bag::item_notes(Locale::EnUs, id).1)
}

pub(in crate::game) struct Ui<'a, 'w, 's> {
    pub cmd: &'a mut Commands<'w, 's>,
    pub font: &'a UiFont,
    pub assets: &'a AssetServer,
    pub l: Locale,
}

impl Ui<'_, '_, '_> {
    pub(in crate::game) fn node(&mut self, parent: Entity, node: Node, bg: Color) -> Entity {
        self.cmd
            .spawn((
                ChildOf(parent),
                node,
                BackgroundColor(bg),
                BorderColor::all(EDGE),
            ))
            .id()
    }
    pub(in crate::game) fn row(&mut self, parent: Entity, gap: f32) -> Entity {
        let node = Node {
            column_gap: px(gap),
            align_items: AlignItems::Center,
            ..default()
        };
        self.node(parent, node, Color::NONE)
    }
    pub(in crate::game) fn col(&mut self, parent: Entity, gap: f32, width: Val) -> Entity {
        let node = Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(gap),
            width,
            min_width: px(0),
            ..default()
        };
        self.node(parent, node, Color::NONE)
    }
    pub(in crate::game) fn label(
        &mut self,
        parent: Entity,
        value: impl Into<String>,
        size: f32,
        color: Color,
    ) {
        self.cmd.spawn((
            ChildOf(parent),
            Text::new(value),
            i18n::ui_text_font(self.font, size),
            TextColor(color),
        ));
    }
    pub(in crate::game) fn image(&mut self, parent: Entity, path: &'static str, size: f32) {
        self.cmd.spawn((
            ChildOf(parent),
            ImageNode::new(self.assets.load(path)),
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.,
                ..default()
            },
        ));
    }
    pub(in crate::game) fn button<B: Component>(
        &mut self,
        parent: Entity,
        caption: &str,
        action: Option<B>,
        on: bool,
    ) {
        let node = Node {
            padding: UiRect::axes(px(10), px(5)),
            border: UiRect::all(px(1)),
            align_items: AlignItems::Center,
            ..default()
        };
        let id = self.node(parent, node, if on { PICK } else { CARD });
        let color = match (action.is_some(), on) {
            (false, _) => MUTED,
            (true, true) => GOLD,
            (true, false) => PAPER,
        };
        if let Some(action) = action {
            self.cmd
                .entity(id)
                .insert((action, RelativeCursorPosition::default()));
        }
        self.label(id, caption, 13., color);
    }
    /// A full-width selectable line.
    pub(in crate::game) fn line<B: Component>(
        &mut self,
        parent: Entity,
        action: B,
        on: bool,
    ) -> Entity {
        let node = Node {
            width: percent(100),
            padding: UiRect::axes(px(8), px(4)),
            column_gap: px(8),
            border: UiRect::all(px(1)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        };
        let id = self.node(parent, node, if on { PICK } else { CARD });
        self.cmd
            .entity(id)
            .insert((action, RelativeCursorPosition::default()));
        id
    }
    pub(in crate::game) fn goods<'g>(
        &mut self,
        parent: Entity,
        goods: impl IntoIterator<Item = (&'g str, u16)>,
    ) -> String {
        let l = self.l;
        let goods: Vec<(&str, u16)> = goods.into_iter().collect();
        let names: Vec<String> = goods
            .iter()
            .map(|(item, qty)| format!("{qty}× {}", item_title(l, item)))
            .collect();
        let row = self.row(parent, 4.);
        for (item, _) in &goods {
            self.image(row, item_icon(item), 22.);
        }
        names.join(" + ")
    }
}
