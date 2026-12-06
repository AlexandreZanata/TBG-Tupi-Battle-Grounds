//! UI node tree for Casa da Montaria: the modal frame at startup, and one card per owned
//! individual rebuilt whenever the authority's roster, the page or the language changes.

use crate::frontier_ui as theme;
use bevy::{prelude::*, ui::RelativeCursorPosition};
use tbg_world_protocol::{INSTANCE_ACTIVE, MountInstanceRow};

use super::super::{GameCatalog, GameFrame, i18n, ranch::stock, settings::SettingsState};
use super::{
    BORDER_ACTIVE, BORDER_BRASS, CARD_BG, PAGE, StableAppearanceStrip, StableCloseButton,
    StableGrid, StableLabel, StableModal, StableMountButton, StablePageButton, StableUiState,
    TEXT_GOLD, TEXT_IVORY, TEXT_MUTED, ledger,
};

pub(in crate::game) fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    settings: Res<SettingsState>,
    font: Res<i18n::UiFont>,
) {
    commands.init_resource::<StableUiState>();
    let locale = settings.active_locale();

    let modal = commands
        .spawn((
            StableModal,
            crate::game::hud::viewport::HudDock::ModalTop,
            crate::game::map::GameplayHud,
            GlobalZIndex(25),
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                top: px(124),
                left: percent(50),
                margin: UiRect::left(px(-378)),
                width: px(756),
                max_height: vh(78.),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                padding: UiRect::all(px(18)),
                border: UiRect::all(px(1.)),
                border_radius: theme::radius(),
                display: Display::None,
                ..default()
            },
            BackgroundColor(theme::SURFACE),
            BorderColor::all(theme::BRONZE),
        ))
        .id();

    let header = commands
        .spawn((
            crate::game::counter_kit::header_node(),
            BorderColor::all(theme::BORDER),
            ChildOf(modal),
        ))
        .id();

    let title_col = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                ..default()
            },
            ChildOf(header),
        ))
        .id();
    commands.spawn((
        StableLabel::Fixed(i18n::TextKey::StableTitle),
        Text::new(i18n::tr(locale, i18n::TextKey::StableTitle)),
        TextFont::from_font_size(theme::TITLE_SIZE).with_font(theme::title_font(&asset_server)),
        TextColor(TEXT_IVORY),
        ChildOf(title_col),
    ));
    commands.spawn((
        StableLabel::Fixed(i18n::TextKey::StableSubtitle),
        Text::new(i18n::tr(locale, i18n::TextKey::StableSubtitle)),
        i18n::ui_text_font(&font, 13.),
        TextColor(TEXT_MUTED),
        ChildOf(title_col),
    ));

    let close_btn = commands
        .spawn((
            StableCloseButton,
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(12), px(6)),
                border: UiRect::all(px(1.2)),
                border_radius: theme::small_radius(),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_BRASS),
            ChildOf(header),
        ))
        .id();
    commands.spawn((
        StableLabel::Fixed(i18n::TextKey::StableCloseButton),
        Text::new(i18n::tr(locale, i18n::TextKey::StableCloseButton)),
        i18n::ui_text_font(&font, 13.),
        TextColor(TEXT_IVORY),
        ChildOf(close_btn),
    ));

    commands.spawn((
        StableGrid,
        Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(8),
            row_gap: px(8),
            justify_content: JustifyContent::Center,
            ..default()
        },
        ChildOf(modal),
    ));

    commands.spawn((
        StableAppearanceStrip,
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            padding: UiRect::top(px(10)),
            border: UiRect::top(px(1.)),
            display: Display::None,
            ..default()
        },
        BorderColor::all(theme::BORDER),
        ChildOf(modal),
    ));
}

fn text(parent: &mut ChildSpawnerCommands, value: String, font: TextFont, color: Color) {
    parent.spawn((
        Text::new(value),
        font,
        TextColor(color),
        TextLayout::default().with_no_wrap(),
    ));
}

fn card(
    grid: &mut ChildSpawnerCommands,
    (catalog, locale): (&GameCatalog, i18n::Locale),
    (font, assets): (&i18n::UiFont, &AssetServer),
    (index, row): (usize, &MountInstanceRow),
) {
    let active = row.flags & INSTANCE_ACTIVE != 0;
    let icon = ledger::coat(catalog, row).map_or("ui/icons/raptor_forest.png", stock::coat_icon);
    let [name, registry, progress, stats, saddle] = ledger::lines(catalog, locale, row);
    grid.spawn((
        StableMountButton(row.instance_id),
        crate::game::hud::selector::Choice::Mount(index),
        RelativeCursorPosition::default(),
        Node {
            width: px(170),
            height: px(204),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            padding: UiRect::all(px(8)),
            border: UiRect::all(px(1.)),
            border_radius: theme::small_radius(),
            ..default()
        },
        BackgroundColor(if active { theme::SELECTED } else { CARD_BG }),
        BorderColor::all(if active { BORDER_ACTIVE } else { BORDER_BRASS }),
    ))
    .with_children(|card| {
        card.spawn((
            ImageNode::new(assets.load(icon)),
            Node {
                width: px(78),
                height: px(78),
                ..default()
            },
        ));
        let title = TextFont::from_font_size(15.).with_font(theme::title_font(assets));
        text(card, name, title, TEXT_IVORY);
        let small = i18n::ui_text_font(font, 12.);
        text(card, registry, small.clone(), TEXT_MUTED);
        text(card, progress, small.clone(), TEXT_IVORY);
        text(card, stats, small.clone(), TEXT_IVORY);
        text(card, saddle, small, TEXT_GOLD);
    });
}

fn pager(grid: &mut ChildSpawnerCommands, font: &i18n::UiFont, page: usize, pages: usize) {
    grid.spawn(Node {
        width: percent(100),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        column_gap: px(12),
        ..default()
    })
    .with_children(|row| {
        for (step, caption) in [(-1, "<"), (1, ">")] {
            row.spawn((
                StablePageButton(step),
                RelativeCursorPosition::default(),
                Node {
                    padding: UiRect::axes(px(12), px(4)),
                    border: UiRect::all(px(1.)),
                    border_radius: theme::small_radius(),
                    ..default()
                },
                BackgroundColor(CARD_BG),
                BorderColor::all(BORDER_BRASS),
            ))
            .with_child((
                Text::new(caption),
                i18n::ui_text_font(font, 13.),
                TextColor(TEXT_IVORY),
            ));
            if step < 0 {
                row.spawn((
                    Text::new(format!("{}/{pages}", page + 1)),
                    i18n::ui_text_font(font, 13.),
                    TextColor(TEXT_MUTED),
                ));
            }
        }
    });
}

/// Rebuild the cards when the roster, the page or the language changes.
#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn cards(
    mut commands: Commands,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    assets: Res<AssetServer>,
    font: Res<i18n::UiFont>,
    mut state: ResMut<StableUiState>,
    grid: Single<Entity, With<StableGrid>>,
    mut painted: Local<Option<(Vec<MountInstanceRow>, i18n::Locale, usize)>>,
) {
    let locale = settings.active_locale();
    let rows = &frame.mount_individuals;
    let pages = rows.len().div_ceil(PAGE).max(1);
    let page = state.page.min(pages - 1);
    if painted
        .as_ref()
        .is_some_and(|(r, l, p)| r == rows && *l == locale && *p == page)
    {
        return;
    }
    *painted = Some((rows.clone(), locale, page));
    state.page = page;
    state.cards = rows
        .iter()
        .skip(page * PAGE)
        .take(PAGE)
        .map(|r| r.instance_id)
        .collect();
    commands.entity(*grid).despawn_related::<Children>();
    commands.entity(*grid).with_children(|grid| {
        for (index, row) in rows.iter().skip(page * PAGE).take(PAGE).enumerate() {
            card(grid, (&catalog, locale), (&font, &assets), (index, row));
        }
        if pages > 1 {
            pager(grid, &font, page, pages);
        }
    });
}
