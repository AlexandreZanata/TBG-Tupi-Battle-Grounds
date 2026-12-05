//! Shared dialog layout and controls for the city counters.
use crate::{
    frontier_ui as theme,
    game::{
        city::CounterButton,
        hunter_bag::{item_icon, item_title, tr},
        i18n::{self, Locale, UiFont},
        map::TacticalMap,
        roster::RosterState,
        settings::SettingsState,
    },
};
use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    prelude::*,
    ui::{ComputedStackIndex, RelativeCursorPosition},
};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};

pub(in crate::game) const INK: Color = theme::SURFACE;
pub(in crate::game) const CARD: Color = theme::CARD;
pub(in crate::game) const GOLD: Color = theme::GOLD;
pub(in crate::game) const PAPER: Color = theme::IVORY;
pub(in crate::game) const MUTED: Color = theme::SECONDARY;
pub(in crate::game) const GOOD: Color = theme::SUCCESS;
pub(in crate::game) const BAD: Color = theme::DANGER;

#[derive(Component)]
pub(in crate::game) struct CounterScroll(Entity);

#[derive(Component)]
struct CounterScrollOffset(f32);

pub(in crate::game) fn scroll(
    mut commands: Commands,
    mut wheel: MessageReader<MouseWheel>,
    settings: Res<SettingsState>,
    map: Res<TacticalMap>,
    roster: Res<RosterState>,
    areas: Query<(
        Entity,
        &RelativeCursorPosition,
        &ComputedStackIndex,
        &InheritedVisibility,
        &ComputedNode,
        &CounterScroll,
    )>,
    mut positions: Query<&mut ScrollPosition, With<CounterScroll>>,
) {
    let delta: f32 = wheel
        .read()
        .map(|event| match event.unit {
            MouseScrollUnit::Line => event.y * 30.,
            MouseScrollUnit::Pixel => event.y,
        })
        .sum();
    if delta == 0. || settings.open || map.open || roster.open {
        return;
    }
    let Some((entity, _, _, _, node, owner)) = areas
        .iter()
        .filter(|(_, cursor, _, visibility, node, _)| {
            visibility.get() && !node.is_empty() && cursor.cursor_over()
        })
        .max_by_key(|(_, _, index, ..)| index.0)
    else {
        return;
    };
    if let Ok(mut position) = positions.get_mut(entity) {
        let limit = ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.);
        let offset = (position.y - delta).clamp(0., limit);
        if offset != position.y {
            position.y = offset;
            commands.entity(owner.0).insert(CounterScrollOffset(offset));
        }
    }
}

/// The margin reserves the service capabilities above counters that have them.
pub(in crate::game) fn dialog(
    cmd: &mut Commands,
    parent: Entity,
    width: f32,
    margin: f32,
) -> Entity {
    cmd.spawn((
        Node {
            width: px(width),
            max_width: vw(94.),
            max_height: vh(76.),
            margin: UiRect::top(px(margin)),
            padding: UiRect::all(px(18.)),
            row_gap: px(12.),
            border: UiRect::all(px(1.)),
            border_radius: theme::radius(),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        BackgroundColor(INK),
        BorderColor::all(theme::BRONZE),
        RelativeCursorPosition::default(),
        ChildOf(parent),
    ))
    .id()
}

pub(in crate::game) fn dialog_body(cmd: &mut Commands, root: Entity, panel: Entity) -> Entity {
    let viewport = cmd
        .spawn((
            Node {
                width: percent(100.),
                min_height: px(0.),
                overflow: Overflow::scroll_y(),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            CounterScroll(root),
            RelativeCursorPosition::default(),
            ScrollPosition::default(),
            ChildOf(panel),
        ))
        .id();

    // The authoritative view can repaint the contents while a player is reading.
    cmd.queue(move |world: &mut World| {
        let offset = world
            .get::<CounterScrollOffset>(root)
            .map_or(0., |offset| offset.0);
        if let Some(mut position) = world.get_mut::<ScrollPosition>(viewport) {
            position.y = offset;
        }
    });
    cmd.spawn((
        Node {
            width: percent(100.),
            flex_direction: FlexDirection::Column,
            row_gap: px(9.),
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(viewport),
    ))
    .id()
}

pub(in crate::game) fn header_node() -> Node {
    Node {
        width: percent(100.),
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        column_gap: px(10.),
        padding: UiRect::bottom(px(10.)),
        border: UiRect::bottom(px(1.)),
        flex_shrink: 0.,
        ..default()
    }
}

/// White backing for actual exchange items, with the service frame around it.
pub(in crate::game) fn trade_image(
    commands: &mut Commands,
    parent: Entity,
    assets: &AssetServer,
    path: impl Into<String>,
    size: f32,
    inset: f32,
) -> Entity {
    trade_image_rect(commands, parent, assets, path, Vec2::splat(size), inset)
}

pub(in crate::game) fn trade_image_rect(
    commands: &mut Commands,
    parent: Entity,
    assets: &AssetServer,
    path: impl Into<String>,
    size: Vec2,
    inset: f32,
) -> Entity {
    commands
        .spawn((
            Node {
                width: px(size.x),
                height: px(size.y),
                flex_shrink: 0.,
                padding: UiRect::all(px(inset)),
                border: UiRect::all(px(1.)),
                border_radius: theme::small_radius(),
                ..default()
            },
            BackgroundColor(Color::WHITE),
            BorderColor::all(theme::BRONZE),
            ImageNode::new(assets.load(path.into())),
            ChildOf(parent),
        ))
        .id()
}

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
    pub(in crate::game) fn node(&mut self, parent: Entity, mut node: Node, bg: Color) -> Entity {
        node.border_radius = theme::small_radius();
        self.cmd
            .spawn((
                ChildOf(parent),
                node,
                BackgroundColor(bg),
                BorderColor::all(theme::BORDER),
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
    pub(in crate::game) fn header(&mut self, parent: Entity) -> Entity {
        self.node(parent, header_node(), Color::NONE)
    }
    pub(in crate::game) fn title(&mut self, parent: Entity, title: impl Into<String>) {
        self.cmd.spawn((
            Text::new(title),
            TextFont::from_font_size(theme::TITLE_SIZE).with_font(theme::title_font(self.assets)),
            TextColor(PAPER),
            ChildOf(parent),
        ));
    }
    pub(in crate::game) fn close(&mut self, parent: Entity) {
        let caption = tr(self.l, "Fechar [Esc]", "Close [Esc]");
        self.button(parent, caption, Some(CounterButton::Close), false);
    }
    pub(in crate::game) fn image(&mut self, parent: Entity, path: impl Into<String>, size: f32) {
        self.image_rect(parent, path, size, size);
    }
    pub(in crate::game) fn image_rect(
        &mut self,
        parent: Entity,
        path: impl Into<String>,
        width: f32,
        height: f32,
    ) {
        self.cmd.spawn((
            ChildOf(parent),
            ImageNode::new(self.assets.load(path.into())),
            Node {
                width: px(width),
                height: px(height),
                flex_shrink: 0.,
                ..default()
            },
        ));
    }
    pub(in crate::game) fn trade_image(
        &mut self,
        parent: Entity,
        path: impl Into<String>,
        size: f32,
        inset: f32,
    ) {
        trade_image(self.cmd, parent, self.assets, path, size, inset);
    }

    pub(in crate::game) fn trade_image_rect(
        &mut self,
        parent: Entity,
        path: impl Into<String>,
        width: f32,
        height: f32,
        inset: f32,
    ) {
        trade_image_rect(
            self.cmd,
            parent,
            self.assets,
            path,
            Vec2::new(width, height),
            inset,
        );
    }

    pub(in crate::game) fn button<B: Component>(
        &mut self,
        parent: Entity,
        caption: &str,
        action: Option<B>,
        on: bool,
    ) {
        let node = Node {
            padding: UiRect::axes(px(12), px(6)),
            border: UiRect::all(px(1)),
            align_items: AlignItems::Center,
            ..default()
        };
        let id = self.selectable(parent, node, on);
        let color = match (action.is_some(), on) {
            (false, _) => MUTED,
            (true, true) => theme::GOLD_BRIGHT,
            (true, false) => PAPER,
        };
        if let Some(action) = action {
            self.cmd
                .entity(id)
                .insert((action, RelativeCursorPosition::default()));
        }
        self.label(id, caption, theme::TEXT_SIZE, color);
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
        let id = self.selectable(parent, node, on);
        self.cmd
            .entity(id)
            .insert((action, RelativeCursorPosition::default()));
        id
    }
    fn selectable(&mut self, parent: Entity, node: Node, selected: bool) -> Entity {
        let id = self.node(parent, node, if selected { theme::SELECTED } else { CARD });
        if selected {
            self.cmd.entity(id).insert(BorderColor::all(theme::GOLD));
        }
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
        let row = self.node(
            parent,
            Node {
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(5.),
                row_gap: px(5.),
                ..default()
            },
            Color::NONE,
        );
        for (item, _) in &goods {
            self.trade_image(row, item_icon(item), 34., 2.);
        }
        names.join(" + ")
    }
}
