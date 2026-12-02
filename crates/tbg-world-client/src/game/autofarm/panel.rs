//! Compact Auto-Farm species strip docked above the bottom-left Hunter's Bag (`ADR-0030`).

use bevy::{
    ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow,
};

use super::{AutoFarmState, MAX_SPECIES_CARDS, radar::SPECIES_ICON_PATHS};
use crate::game::{
    GameFrame, hunter_bag::HunterBagState, i18n, orders::Orders, settings::SettingsState,
};

const PANEL_BG: Color = crate::game::hud::theme::PANEL_BG;
const CARD_BG: Color = crate::game::hud::theme::CARD_BG;
const BORDER_BRASS: Color = crate::game::hud::theme::PANEL_BORDER;
const BORDER_ACTIVE: Color = crate::game::hud::theme::TEXT_GOLD;
const TEXT_IVORY: Color = crate::game::hud::theme::TEXT_IVORY;
const TEXT_MUTED: Color = crate::game::hud::theme::TEXT_MUTED;
const TEXT_GOLD: Color = crate::game::hud::theme::TEXT_GOLD;

#[derive(Resource)]
pub(in crate::game) struct AutoFarmIcons(Vec<Handle<Image>>);

#[derive(Component)]
pub(in crate::game) struct AutoFarmPanel;

#[derive(Component)]
pub(in crate::game) struct AutoFarmTitleLabel;

#[derive(Component)]
pub(in crate::game) struct AutoFarmCancelButton;

#[derive(Component)]
pub(in crate::game) struct AutoFarmSlotButton(usize);

#[derive(Component)]
pub(in crate::game) struct AutoFarmSlotIcon(usize);

#[derive(Component)]
pub(in crate::game) struct AutoFarmSlotName(usize);

#[derive(Component)]
pub(in crate::game) struct AutoFarmSlotDist(usize);

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::game) struct PanelNodes<'w, 's> {
    panel: Single<'w, 's, &'static mut Node, With<AutoFarmPanel>>,
    title: Single<
        'w,
        's,
        (&'static mut Text, &'static mut TextColor),
        (
            With<AutoFarmTitleLabel>,
            Without<AutoFarmSlotName>,
            Without<AutoFarmSlotDist>,
        ),
    >,
    cancel_node: Single<
        'w,
        's,
        (&'static RelativeCursorPosition, &'static mut Node),
        (With<AutoFarmCancelButton>, Without<AutoFarmPanel>),
    >,
    slots: Query<
        'w,
        's,
        (
            &'static AutoFarmSlotButton,
            &'static RelativeCursorPosition,
            &'static mut Node,
            &'static mut BorderColor,
        ),
        (Without<AutoFarmPanel>, Without<AutoFarmCancelButton>),
    >,
    slot_icons: Query<'w, 's, (&'static AutoFarmSlotIcon, &'static mut ImageNode)>,
    slot_names: Query<
        'w,
        's,
        (&'static AutoFarmSlotName, &'static mut Text),
        (Without<AutoFarmTitleLabel>, Without<AutoFarmSlotDist>),
    >,
    slot_dists: Query<
        'w,
        's,
        (&'static AutoFarmSlotDist, &'static mut Text),
        (Without<AutoFarmTitleLabel>, Without<AutoFarmSlotName>),
    >,
}

pub(in crate::game) fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.init_resource::<AutoFarmState>();
    let icons: Vec<Handle<Image>> = SPECIES_ICON_PATHS
        .iter()
        .map(|path| asset_server.load(*path))
        .collect();
    let default_icon = icons[0].clone();
    commands.insert_resource(AutoFarmIcons(icons));

    let root = commands
        .spawn((
            AutoFarmPanel,
            crate::game::map::GameplayHud,
            GlobalZIndex(10),
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                bottom: px(102),
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                padding: UiRect::all(px(7)),
                border: UiRect::all(px(1.6)),
                border_radius: BorderRadius::all(px(8)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL_BG),
            crate::game::hud::theme::panel_finish(),
            BorderColor::all(BORDER_BRASS),
        ))
        .id();

    let header = commands
        .spawn((
            Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            },
            ChildOf(root),
        ))
        .id();

    commands.spawn((
        AutoFarmTitleLabel,
        Text::new("AUTO FARM"),
        TextFont::from_font_size(10.5),
        TextColor(TEXT_MUTED),
        ChildOf(header),
    ));

    let cancel_btn = commands
        .spawn((
            AutoFarmCancelButton,
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(5), px(1)),
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_ACTIVE),
            ChildOf(header),
        ))
        .id();
    commands.spawn((
        Text::new("X"),
        TextFont::from_font_size(10.0),
        TextColor(TEXT_GOLD),
        ChildOf(cancel_btn),
    ));

    let row = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: px(6),
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(root),
        ))
        .id();

    for index in 0..MAX_SPECIES_CARDS {
        let card = commands
            .spawn((
                AutoFarmSlotButton(index),
                crate::game::hud::selector::Choice::Farm(index),
                RelativeCursorPosition::default(),
                Node {
                    width: px(75),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(2),
                    padding: UiRect::all(px(4)),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(6)),
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(CARD_BG),
                BorderColor::all(BORDER_BRASS),
                ChildOf(row),
            ))
            .id();
        commands.spawn((
            AutoFarmSlotIcon(index),
            ImageNode::new(default_icon.clone()),
            Node {
                width: px(42),
                height: px(42),
                ..default()
            },
            ChildOf(card),
        ));
        commands.spawn((
            AutoFarmSlotName(index),
            Text::new(""),
            TextFont::from_font_size(10.5),
            TextColor(TEXT_IVORY),
            ChildOf(card),
        ));
        commands.spawn((
            AutoFarmSlotDist(index),
            Text::new(""),
            TextFont::from_font_size(10.),
            TextColor(TEXT_MUTED),
            ChildOf(card),
        ));
    }
}

#[derive(Default)]
pub(in crate::game) struct PanelLabels {
    locale: Option<i18n::Locale>,
    active_species: Option<String>,
    distances: [Option<u32>; MAX_SPECIES_CARDS],
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn update_panel(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    frame: Res<GameFrame>,
    bag: Res<HunterBagState>,
    settings: Res<SettingsState>,
    icons: Res<AutoFarmIcons>,
    stable: Res<crate::game::stable::StableUiState>,
    mut state: ResMut<AutoFarmState>,
    mut orders: ResMut<Orders>,
    mut ui: PanelNodes,
    mut labels: Local<PanelLabels>,
) {
    let clicked = window.single().is_ok_and(|w| w.focused) && mouse.just_pressed(MouseButton::Left);
    if clicked {
        if ui.cancel_node.1.display != Display::None && ui.cancel_node.0.cursor_over() {
            state.cancel();
            orders.cancel();
        } else {
            let clicked_idx = ui
                .slots
                .iter()
                .find(|(_, cursor, node, _)| node.display != Display::None && cursor.cursor_over())
                .map(|(slot, _, _, _)| slot.0);
            if let Some(idx) = clicked_idx
                && let Some(player) = frame.entities.iter().find(|e| e.local)
                && let Some(species) = state.nearby.get(idx).map(|s| s.key.clone())
            {
                let pos = Vec3::new(player.draw_x_cm, 0.0, player.draw_z_cm) * 0.01;
                orders.cancel_travel();
                if !state.toggle(&species, pos) {
                    orders.cancel();
                }
            }
        }
    }

    let show_panel = !stable.open
        && !settings.open
        && (!state.nearby.is_empty() || state.active_species.is_some());
    let display = if show_panel {
        Display::Flex
    } else {
        Display::None
    };
    if ui.panel.display != display {
        ui.panel.display = display;
    }
    if !show_panel {
        return;
    }
    let left = if bag.open { px(448) } else { px(16) };
    if ui.panel.left != left {
        ui.panel.left = left;
    }

    let locale = settings.active_locale();
    let active_key = state.active_species.as_deref();
    if labels.locale != Some(locale)
        || labels.active_species.as_deref() != active_key
        || ui.title.0.is_added()
    {
        ui.title.0.0 = match active_key {
            Some(key) => format!(
                "{} {}",
                i18n::tr(locale, i18n::TextKey::AutoFarmActivePrefix),
                i18n::short_species_label(locale, key),
            ),
            None => i18n::tr(locale, i18n::TextKey::AutoFarmHeader).to_owned(),
        };
        ui.title.1.set_if_neq(TextColor(if active_key.is_some() {
            TEXT_GOLD
        } else {
            TEXT_MUTED
        }));
        labels.locale = Some(locale);
        labels.active_species = active_key.map(str::to_owned);
    }
    let cancel_display = if active_key.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if ui.cancel_node.1.display != cancel_display {
        ui.cancel_node.1.display = cancel_display;
    }

    for (slot, cursor, mut node, mut border) in &mut ui.slots {
        let entry = state.nearby.get(slot.0);
        let display = if entry.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if let Some(entry) = entry {
            let selected = active_key == Some(entry.key.as_str());
            border.set_if_neq(BorderColor::all(if selected || cursor.cursor_over() {
                BORDER_ACTIVE
            } else {
                BORDER_BRASS
            }));
        }
    }
    for (slot, mut image) in &mut ui.slot_icons {
        if let Some(entry) = state.nearby.get(slot.0)
            && let Some(handle) = icons.0.get(entry.icon_index)
            && &image.image != handle
        {
            image.image = handle.clone();
        }
    }
    for (slot, mut text) in &mut ui.slot_names {
        let label = state
            .nearby
            .get(slot.0)
            .map_or("", |e| i18n::short_species_label(locale, &e.key));
        if text.0 != label {
            label.clone_into(&mut text.0);
        }
    }
    for (slot, mut text) in &mut ui.slot_dists {
        let distance = state
            .nearby
            .get(slot.0)
            .map(|e| e.nearest_dist_m.round_ties_even() as u32);
        if labels.distances[slot.0] != distance || text.is_added() {
            text.0 = distance.map_or_else(String::new, |metres| format!("{metres}m"));
            labels.distances[slot.0] = distance;
        }
    }
}
