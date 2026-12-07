//! Compact Auto-Farm pod (`AUTO FARM [F6]`) expanding cleanly into nearby species cards (`ADR-0030`,
//! `ADR-0049`) in both 3rd-person (`TP-1`) and 1st-person (`FP-3`).

use crate::frontier_ui as theme;
use bevy::{
    ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow,
};

use super::{AutoFarmState, MAX_SPECIES_CARDS, radar::SPECIES_ICON_PATHS};
use crate::game::{
    ClientStatus, GameFrame,
    camera_mode::Look,
    hud::viewport::{self, HudDock},
    hunter_bag::HunterBagState,
    i18n,
    orders::Orders,
    settings::SettingsState,
};

const CARD_BG: Color = theme::CARD;
const BORDER_BRASS: Color = theme::BORDER;
const BORDER_ACTIVE: Color = theme::GOLD;
const TEXT_IVORY: Color = theme::IVORY;
const TEXT_MUTED: Color = theme::SECONDARY;
const TEXT_GOLD: Color = theme::GOLD;

#[derive(Resource)]
pub(in crate::game) struct AutoFarmIcons(Vec<Handle<Image>>);

#[derive(Component)]
pub(in crate::game) struct AutoFarmPanel;

#[derive(Component)]
pub(in crate::game) struct AutoFarmCardsBody;

#[derive(Component)]
pub(in crate::game) struct AutoFarmExpandButton;

#[derive(Component)]
pub(in crate::game) struct AutoFarmSwitchTrack;

#[derive(Component)]
pub(in crate::game) struct AutoFarmSwitchKnob;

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

/// The "Collect items" toggle and its check mark.
#[derive(Component)]
pub(in crate::game) struct AutoFarmCollectButton;

#[derive(Component)]
pub(in crate::game) struct AutoFarmCollectMark;

#[derive(Component)]
pub(in crate::game) struct AutoFarmCollectLabel;

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::game) struct PanelNodes<'w, 's> {
    panel: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<AutoFarmPanel>,
            Without<AutoFarmCardsBody>,
            Without<AutoFarmCancelButton>,
            Without<AutoFarmSlotButton>,
            Without<AutoFarmCollectMark>,
            Without<AutoFarmSwitchKnob>,
        ),
    >,
    cards_body: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<AutoFarmCardsBody>,
            Without<AutoFarmPanel>,
            Without<AutoFarmCancelButton>,
            Without<AutoFarmSlotButton>,
            Without<AutoFarmCollectMark>,
            Without<AutoFarmSwitchKnob>,
        ),
    >,
    expand_btn: Single<
        'w,
        's,
        (&'static RelativeCursorPosition, &'static mut BorderColor),
        (
            With<AutoFarmExpandButton>,
            Without<AutoFarmCollectButton>,
            Without<AutoFarmSlotButton>,
            Without<AutoFarmSwitchTrack>,
        ),
    >,
    switch_track: Single<
        'w,
        's,
        (&'static mut BackgroundColor, &'static mut BorderColor),
        (
            With<AutoFarmSwitchTrack>,
            Without<AutoFarmExpandButton>,
            Without<AutoFarmCollectButton>,
            Without<AutoFarmSlotButton>,
        ),
    >,
    switch_knob: Single<
        'w,
        's,
        (&'static mut Node, &'static mut BackgroundColor),
        (
            With<AutoFarmSwitchKnob>,
            Without<AutoFarmPanel>,
            Without<AutoFarmCardsBody>,
            Without<AutoFarmCancelButton>,
            Without<AutoFarmSlotButton>,
            Without<AutoFarmCollectMark>,
            Without<AutoFarmSwitchTrack>,
        ),
    >,
    title: Single<
        'w,
        's,
        (&'static mut Text, &'static mut TextColor),
        (
            With<AutoFarmTitleLabel>,
            Without<AutoFarmSlotName>,
            Without<AutoFarmSlotDist>,
            Without<AutoFarmCollectLabel>,
        ),
    >,
    cancel_node: Single<
        'w,
        's,
        (&'static RelativeCursorPosition, &'static mut Node),
        (
            With<AutoFarmCancelButton>,
            Without<AutoFarmPanel>,
            Without<AutoFarmCardsBody>,
            Without<AutoFarmSlotButton>,
            Without<AutoFarmCollectMark>,
            Without<AutoFarmSwitchKnob>,
        ),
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
        (
            Without<AutoFarmPanel>,
            Without<AutoFarmCardsBody>,
            Without<AutoFarmCancelButton>,
            Without<AutoFarmCollectMark>,
            Without<AutoFarmSwitchKnob>,
            Without<AutoFarmExpandButton>,
            Without<AutoFarmSwitchTrack>,
            Without<AutoFarmCollectButton>,
        ),
    >,
    slot_icons: Query<'w, 's, (&'static AutoFarmSlotIcon, &'static mut ImageNode)>,
    slot_names: Query<
        'w,
        's,
        (&'static AutoFarmSlotName, &'static mut Text),
        (
            Without<AutoFarmTitleLabel>,
            Without<AutoFarmSlotDist>,
            Without<AutoFarmCollectLabel>,
        ),
    >,
    slot_dists: Query<
        'w,
        's,
        (&'static AutoFarmSlotDist, &'static mut Text),
        (
            Without<AutoFarmTitleLabel>,
            Without<AutoFarmSlotName>,
            Without<AutoFarmCollectLabel>,
        ),
    >,
    collect: Single<
        'w,
        's,
        (&'static RelativeCursorPosition, &'static mut BorderColor),
        (
            With<AutoFarmCollectButton>,
            Without<AutoFarmPanel>,
            Without<AutoFarmCancelButton>,
            Without<AutoFarmSlotButton>,
            Without<AutoFarmExpandButton>,
            Without<AutoFarmSwitchTrack>,
        ),
    >,
    collect_mark: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<AutoFarmCollectMark>,
            Without<AutoFarmPanel>,
            Without<AutoFarmCardsBody>,
            Without<AutoFarmCancelButton>,
            Without<AutoFarmSlotButton>,
            Without<AutoFarmSwitchKnob>,
        ),
    >,
    collect_label: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<AutoFarmCollectLabel>,
            Without<AutoFarmTitleLabel>,
            Without<AutoFarmSlotName>,
            Without<AutoFarmSlotDist>,
        ),
    >,
}

pub(in crate::game) fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    font: Res<i18n::UiFont>,
) {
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
            HudDock::BottomLeft,
            crate::game::map::GameplayHud,
            GlobalZIndex(10),
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                bottom: px(12),
                width: px(236),
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                padding: UiRect::axes(px(8), px(6)),
                border: UiRect::all(px(1.3)),
                border_radius: BorderRadius::all(px(9)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(theme::SURFACE),
            BorderColor::all(theme::BRONZE),
        ))
        .id();

    // Expandable species strip + collect items toggle (hidden at rest, F8).
    let cards_body = commands
        .spawn((
            AutoFarmCardsBody,
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(5),
                row_gap: px(5),
                align_items: AlignItems::Center,
                display: Display::None,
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
                    width: px(68),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(2),
                    padding: UiRect::all(px(4)),
                    border: UiRect::all(px(1.3)),
                    border_radius: theme::small_radius(),
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(CARD_BG),
                BorderColor::all(BORDER_BRASS),
                ChildOf(cards_body),
            ))
            .id();
        commands.spawn((
            AutoFarmSlotIcon(index),
            ImageNode::new(default_icon.clone()),
            Node {
                width: px(36),
                height: px(36),
                ..default()
            },
            ChildOf(card),
        ));
        commands.spawn((
            AutoFarmSlotName(index),
            Text::new(""),
            i18n::ui_text_font(&font, 10.5),
            TextColor(TEXT_IVORY),
            TextLayout::default().with_no_wrap(),
            ChildOf(card),
        ));
        commands.spawn((
            AutoFarmSlotDist(index),
            Text::new(""),
            TextFont::from_font_size(9.5),
            TextColor(TEXT_MUTED),
            ChildOf(card),
        ));
    }
    collect_toggle(&mut commands, &font, cards_body);

    // Sleek compact bottom bar header (always cleanly visible in active play).
    let bar = commands
        .spawn((
            AutoFarmExpandButton,
            RelativeCursorPosition::default(),
            Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(6),
                padding: UiRect::axes(px(5), px(3)),
                border: UiRect::all(px(1.0)),
                border_radius: theme::small_radius(),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_BRASS),
            ChildOf(root),
        ))
        .id();

    let title_wrap = commands
        .spawn((
            Node {
                flex_grow: 1.,
                flex_basis: px(0),
                min_width: px(0),
                overflow: Overflow::clip(),
                align_items: AlignItems::Center,
                column_gap: px(5),
                ..default()
            },
            ChildOf(bar),
        ))
        .id();
    commands.spawn((
        ImageNode::new(asset_server.load("ui/icons/dino_claw.png")),
        Node {
            width: px(16),
            height: px(16),
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(title_wrap),
    ));
    commands.spawn((
        AutoFarmTitleLabel,
        Text::new("AUTO FARM"),
        i18n::ui_text_font(&font, 11.5),
        TextColor(TEXT_GOLD),
        TextLayout::default().with_no_wrap(),
        ChildOf(title_wrap),
    ));

    let right_controls = commands
        .spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(5),
                flex_shrink: 0.,
                ..default()
            },
            ChildOf(bar),
        ))
        .id();

    let cancel_btn = commands
        .spawn((
            AutoFarmCancelButton,
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(5), px(1)),
                border: UiRect::all(px(1.0)),
                border_radius: theme::small_radius(),
                display: Display::None,
                ..default()
            },
            BackgroundColor(theme::DEEP),
            BorderColor::all(BORDER_ACTIVE),
            ChildOf(right_controls),
        ))
        .id();
    commands.spawn((
        Text::new("×"),
        i18n::ui_text_font(&font, 11.),
        TextColor(TEXT_GOLD),
        ChildOf(cancel_btn),
    ));

    let switch = commands
        .spawn((
            AutoFarmSwitchTrack,
            Node {
                width: px(30),
                height: px(16),
                padding: UiRect::horizontal(px(2)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexStart,
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(theme::DEEP),
            BorderColor::all(BORDER_BRASS),
            ChildOf(right_controls),
        ))
        .id();
    commands.spawn((
        AutoFarmSwitchKnob,
        Node {
            width: px(10),
            height: px(10),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(TEXT_MUTED),
        ChildOf(switch),
    ));
}

/// A check box card at the end of the strip: when marked, each kill's drops are collected.
fn collect_toggle(commands: &mut Commands, font: &i18n::UiFont, row: Entity) {
    let toggle = commands
        .spawn((
            AutoFarmCollectButton,
            RelativeCursorPosition::default(),
            Node {
                width: px(68),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(4),
                padding: UiRect::all(px(4)),
                border: UiRect::all(px(1.3)),
                border_radius: theme::small_radius(),
                align_self: AlignSelf::Stretch,
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_BRASS),
            ChildOf(row),
        ))
        .id();
    let check = commands
        .spawn((
            Node {
                width: px(18),
                height: px(18),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.3)),
                border_radius: theme::small_radius(),
                ..default()
            },
            BackgroundColor(theme::DEEP),
            BorderColor::all(BORDER_ACTIVE),
            ChildOf(toggle),
        ))
        .id();
    commands.spawn((
        AutoFarmCollectMark,
        Node {
            width: px(10),
            height: px(10),
            border_radius: theme::small_radius(),
            display: Display::None,
            ..default()
        },
        BackgroundColor(BORDER_ACTIVE),
        ChildOf(check),
    ));
    commands.spawn((
        AutoFarmCollectLabel,
        Text::new(""),
        i18n::ui_text_font(font, 10.5),
        TextColor(TEXT_IVORY),
        TextLayout::justify(Justify::Center),
        ChildOf(toggle),
    ));
}

#[derive(Default)]
pub(in crate::game) struct PanelLabels {
    locale: Option<i18n::Locale>,
    hunted: Vec<String>,
    expanded: bool,
    distances: [Option<u32>; MAX_SPECIES_CARDS],
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn update_panel(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    frame: Res<GameFrame>,
    bag: Res<HunterBagState>,
    look: Res<Look>,
    settings: Res<SettingsState>,
    icons: Res<AutoFarmIcons>,
    stable: Res<crate::game::stable::StableUiState>,
    mut state: ResMut<AutoFarmState>,
    mut orders: ResMut<Orders>,
    mut ui: PanelNodes,
    mut labels: Local<PanelLabels>,
) {
    let focused = window.focused;
    if focused && !settings.open && !bag.open && keys.just_pressed(KeyCode::F6) {
        state.expanded = true;
    }
    let clicked = focused && mouse.just_pressed(MouseButton::Left);
    if clicked {
        click(&mut state, &mut orders, &ui, &frame);
    }

    let scale = viewport::scale(&window);
    let desired_bottom = if look.first {
        px(12. + 84. * scale + 6.)
    } else {
        px(12.)
    };
    let desired_w = px(if look.first { 214. } else { 236. });
    if ui.panel.bottom != desired_bottom {
        ui.panel.bottom = desired_bottom;
    }
    if ui.panel.width != desired_w {
        ui.panel.width = desired_w;
    }

    let show_panel =
        frame.status == ClientStatus::Active && !bag.open && !stable.open && !settings.open;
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

    let show_body = (state.expanded || state.hunting()) && !state.nearby.is_empty();
    let body_display = if show_body {
        Display::Flex
    } else {
        Display::None
    };
    if ui.cards_body.display != body_display {
        ui.cards_body.display = body_display;
    }

    let hunting = state.hunting();
    let active_ui = hunting || state.expanded;
    let track_bg = if hunting {
        theme::MOUNT_HEALTH.with_alpha(0.85)
    } else if state.expanded {
        theme::SELECTED
    } else {
        theme::DEEP
    };
    ui.switch_track.0.set_if_neq(BackgroundColor(track_bg));
    ui.switch_track.1.set_if_neq(BorderColor::all(if active_ui {
        BORDER_ACTIVE
    } else {
        BORDER_BRASS
    }));
    let knob_margin = if active_ui {
        UiRect::left(px(14))
    } else {
        UiRect::left(px(0))
    };
    if ui.switch_knob.0.margin != knob_margin {
        ui.switch_knob.0.margin = knob_margin;
    }
    ui.switch_knob.1.set_if_neq(BackgroundColor(if hunting {
        theme::SUCCESS
    } else if state.expanded {
        BORDER_ACTIVE
    } else {
        TEXT_MUTED
    }));
    let expand_over = ui.expand_btn.0.cursor_over();
    ui.expand_btn
        .1
        .set_if_neq(BorderColor::all(if active_ui || expand_over {
            BORDER_ACTIVE
        } else {
            BORDER_BRASS
        }));

    let locale = settings.active_locale();
    if labels.locale != Some(locale)
        || labels.expanded != state.expanded
        || !labels.hunted.iter().eq(state.species.iter())
        || ui.title.0.is_added()
    {
        ui.title.0.0 = title(locale, &state);
        ui.title
            .1
            .set_if_neq(TextColor(if hunting { theme::SUCCESS } else { TEXT_GOLD }));
        i18n::tr(locale, i18n::TextKey::AutoFarmCollect).clone_into(&mut ui.collect_label.0);
        labels.locale = Some(locale);
        labels.expanded = state.expanded;
        labels.hunted = state.species.iter().cloned().collect();
    }

    let cancel_display = if hunting {
        Display::Flex
    } else {
        Display::None
    };
    if ui.cancel_node.1.display != cancel_display {
        ui.cancel_node.1.display = cancel_display;
    }

    if !show_body {
        return;
    }

    let mark = if state.collect {
        Display::Flex
    } else {
        Display::None
    };
    if ui.collect_mark.display != mark {
        ui.collect_mark.display = mark;
    }
    let over = ui.collect.0.cursor_over();
    ui.collect
        .1
        .set_if_neq(BorderColor::all(if state.collect || over {
            BORDER_ACTIVE
        } else {
            BORDER_BRASS
        }));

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
            let selected = state.species.contains(&entry.key);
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

/// Route a click: cancel stops hunting, species card toggles target, header toggles drawer.
fn click(state: &mut AutoFarmState, orders: &mut Orders, ui: &PanelNodes, frame: &GameFrame) {
    if ui.cancel_node.1.display != Display::None && ui.cancel_node.0.cursor_over() {
        state.cancel();
        orders.cancel();
        return;
    }
    if ui.expand_btn.0.cursor_over() {
        state.expanded = !state.expanded;
        return;
    }
    if ui.cards_body.display == Display::None {
        return;
    }
    if ui.collect.0.cursor_over() {
        state.collect = !state.collect;
        return;
    }
    let clicked = ui
        .slots
        .iter()
        .find(|(_, cursor, node, _)| node.display != Display::None && cursor.cursor_over())
        .and_then(|(slot, ..)| state.nearby.get(slot.0))
        .map(|card| card.key.clone());
    if let Some(species) = clicked
        && frame.entities.iter().any(|e| e.local)
    {
        orders.cancel_travel();
        if !state.toggle(&species) {
            orders.cancel();
        }
    }
}

/// "AUTO FARM" when idle; the hunted species, the first one named and the rest counted.
fn title(locale: i18n::Locale, state: &AutoFarmState) -> String {
    let mut hunted = state.species.iter();
    let Some(first) = hunted.next() else {
        return i18n::tr(locale, i18n::TextKey::AutoFarmHeader).to_owned();
    };
    let more = hunted.count();
    let name = i18n::short_species_label(locale, first);
    let prefix = i18n::tr(locale, i18n::TextKey::AutoFarmActivePrefix);
    if more == 0 {
        format!("{prefix} {name}")
    } else {
        format!("{prefix} {name} +{more}")
    }
}
