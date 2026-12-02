//! UI tree construction for the bottom-left Hunter's Bag button and 12-slot drawer.

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::{BagUiIcons, HunterBagState};
use crate::game::{
    i18n,
    mount_profile::{HUNTER_BAGS, WEAPONS},
    settings::SettingsState,
};

pub(super) const PANEL_BG: Color = crate::game::hud::theme::PANEL_BG;
pub(super) const SLOT_BG: Color = crate::game::hud::theme::CARD_BG;
pub(super) const SLOT_EMPTY_BG: Color = Color::srgba(0.11, 0.09, 0.07, 0.78);
pub(super) const BORDER_BRASS: Color = crate::game::hud::theme::PANEL_BORDER;
pub(super) const BORDER_ACTIVE: Color = crate::game::hud::theme::TEXT_GOLD;
pub(super) const TEXT_IVORY: Color = crate::game::hud::theme::TEXT_IVORY;
pub(super) const TEXT_MUTED: Color = crate::game::hud::theme::TEXT_MUTED;
pub(super) const TEXT_GOLD: Color = crate::game::hud::theme::TEXT_GOLD;

#[derive(Component)]
pub(super) struct BagHudButton;

#[derive(Component)]
pub(super) struct BagHudIcon;

#[derive(Component)]
pub(super) struct BagHudCount;

#[derive(Component)]
pub(super) struct BagDrawer;

#[derive(Component)]
pub(super) struct BagDrawerTitle;

#[derive(Component)]
pub(super) struct BagSelectButton(pub(super) u8);

#[derive(Component)]
pub(super) struct EquippedWeaponIcon;

#[derive(Component)]
pub(super) struct EquippedWeaponInfo;

#[derive(Component)]
pub(super) struct WeaponSlotButton(pub(super) u8);

#[derive(Component)]
pub(super) struct InventorySlotNode(pub(super) usize);

#[derive(Component)]
pub(super) enum BagLabel {
    SelectName(u8),
    SelectSlots(usize),
    WeaponsPrompt,
    WeaponSlot(u8),
    EmptySlot,
}

pub(in crate::game) fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    settings: Res<SettingsState>,
) {
    commands.init_resource::<HunterBagState>();
    let locale = settings.active_locale();
    let bag_icons: Vec<Handle<Image>> = HUNTER_BAGS
        .iter()
        .map(|b| asset_server.load(b.icon_path))
        .collect();
    let weapon_icons: Vec<Handle<Image>> = WEAPONS
        .iter()
        .map(|w| asset_server.load(w.icon_path))
        .collect();

    let initial_bag_icon = bag_icons[0].clone();
    let initial_weapon_icon = weapon_icons[0].clone();

    spawn_hud_button(&mut commands, initial_bag_icon, locale);
    spawn_drawer(
        &mut commands,
        &bag_icons,
        &weapon_icons,
        initial_weapon_icon,
        locale,
    );

    commands.insert_resource(BagUiIcons {
        bags: bag_icons,
        weapons: weapon_icons,
    });
}

fn spawn_hud_button(
    commands: &mut Commands,
    initial_bag_icon: Handle<Image>,
    locale: i18n::Locale,
) {
    let hud_btn = commands
        .spawn((
            BagHudButton,
            crate::game::map::GameplayHud,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                bottom: px(16),
                width: px(78),
                height: px(78),
                padding: UiRect::all(px(5)),
                border: UiRect::all(px(2.0)),
                border_radius: BorderRadius::all(px(10)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(PANEL_BG),
            crate::game::hud::theme::panel_finish(),
            BorderColor::all(BORDER_BRASS),
        ))
        .id();

    commands.spawn((
        BagHudIcon,
        ImageNode::new(initial_bag_icon),
        Node {
            width: px(64),
            height: px(64),
            ..default()
        },
        ChildOf(hud_btn),
    ));

    let key_badge = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(4),
                top: px(3),
                padding: UiRect::axes(px(4), px(1)),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.04, 0.03, 0.85)),
            ChildOf(hud_btn),
        ))
        .id();
    commands.spawn((
        Text::new(crate::game::i18n::tr(
            locale,
            crate::game::i18n::TextKey::BagButtonKey,
        )),
        TextFont::from_font_size(11.0),
        TextColor(TEXT_GOLD),
        ChildOf(key_badge),
    ));

    let count_badge = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(4),
                bottom: px(3),
                padding: UiRect::axes(px(4), px(1)),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.04, 0.03, 0.88)),
            ChildOf(hud_btn),
        ))
        .id();
    commands.spawn((
        BagHudCount,
        Text::new(format!("{}/{}", WEAPONS.len(), HUNTER_BAGS[0].capacity)),
        TextFont::from_font_size(10.5),
        TextColor(TEXT_IVORY),
        ChildOf(count_badge),
    ));
}

fn spawn_drawer(
    commands: &mut Commands,
    bag_icons: &[Handle<Image>],
    weapon_icons: &[Handle<Image>],
    initial_weapon_icon: Handle<Image>,
    locale: i18n::Locale,
) {
    let drawer = commands
        .spawn((
            BagDrawer,
            crate::game::map::GameplayHud,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                bottom: px(102),
                width: px(424),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                padding: UiRect::all(px(10)),
                border: UiRect::all(px(2.0)),
                border_radius: BorderRadius::all(px(8)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL_BG),
            crate::game::hud::theme::panel_finish(),
            BorderColor::all(BORDER_BRASS),
        ))
        .id();

    commands.spawn((
        BagDrawerTitle,
        Text::new(i18n::bag_name(locale, 0)),
        TextFont::from_font_size(15.0),
        TextColor(TEXT_GOLD),
        ChildOf(drawer),
    ));

    let bag_row = commands
        .spawn((
            Node {
                width: percent(100),
                column_gap: px(8),
                ..default()
            },
            ChildOf(drawer),
        ))
        .id();
    for (idx, bag) in HUNTER_BAGS.iter().enumerate() {
        let btn = commands
            .spawn((
                BagSelectButton(bag.id),
                crate::game::hud::selector::Choice::Bag(bag.id),
                RelativeCursorPosition::default(),
                Node {
                    flex_grow: 1.0,
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                    padding: UiRect::all(px(5)),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                },
                BackgroundColor(SLOT_BG),
                BorderColor::all(if idx == 0 {
                    BORDER_ACTIVE
                } else {
                    BORDER_BRASS
                }),
                ChildOf(bag_row),
            ))
            .id();
        commands.spawn((
            ImageNode::new(bag_icons[idx].clone()),
            Node {
                width: px(34),
                height: px(34),
                ..default()
            },
            ChildOf(btn),
        ));
        let col = commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                ChildOf(btn),
            ))
            .id();
        commands.spawn((
            BagLabel::SelectName(bag.id),
            Text::new(i18n::bag_name(locale, bag.id)),
            TextFont::from_font_size(11.0),
            TextColor(TEXT_IVORY),
            ChildOf(col),
        ));
        commands.spawn((
            BagLabel::SelectSlots(bag.capacity),
            Text::new(format!(
                "{} {}",
                bag.capacity,
                i18n::tr(locale, i18n::TextKey::BagSlotsSuffix)
            )),
            TextFont::from_font_size(10.0),
            TextColor(TEXT_MUTED),
            ChildOf(col),
        ));
    }

    let eq_box = commands
        .spawn((
            Node {
                width: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(10),
                padding: UiRect::all(px(7)),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.17, 0.12, 0.07, 0.96)),
            BorderColor::all(BORDER_ACTIVE),
            ChildOf(drawer),
        ))
        .id();
    commands.spawn((
        EquippedWeaponIcon,
        ImageNode::new(initial_weapon_icon),
        Node {
            width: px(52),
            height: px(52),
            ..default()
        },
        ChildOf(eq_box),
    ));
    commands.spawn((
        EquippedWeaponInfo,
        Text::new(i18n::weapon_name(locale, 0)),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_IVORY),
        ChildOf(eq_box),
    ));

    commands.spawn((
        BagLabel::WeaponsPrompt,
        Text::new(i18n::tr(locale, i18n::TextKey::BagWeaponsPrompt)),
        TextFont::from_font_size(11.0),
        TextColor(TEXT_MUTED),
        ChildOf(drawer),
    ));

    let grid = commands
        .spawn((
            Node {
                width: percent(100),
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(6),
                row_gap: px(5),
                ..default()
            },
            ChildOf(drawer),
        ))
        .id();

    for slot_idx in 0..12_usize {
        if let Some(weapon) = WEAPONS.get(slot_idx) {
            let slot = commands
                .spawn((
                    WeaponSlotButton(weapon.id),
                    crate::game::hud::selector::Choice::Weapon(weapon.id),
                    InventorySlotNode(slot_idx),
                    RelativeCursorPosition::default(),
                    Node {
                        width: px(94),
                        height: px(76),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::all(px(4)),
                        border: UiRect::all(px(1.5)),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BackgroundColor(SLOT_BG),
                    BorderColor::all(BORDER_BRASS),
                    ChildOf(grid),
                ))
                .id();
            commands.spawn((
                ImageNode::new(weapon_icons[slot_idx].clone()),
                Node {
                    width: px(50),
                    height: px(50),
                    ..default()
                },
                ChildOf(slot),
            ));
            commands.spawn((
                BagLabel::WeaponSlot(weapon.id),
                Text::new(i18n::short_weapon_name(locale, weapon.id)),
                TextFont::from_font_size(9.5),
                TextColor(TEXT_IVORY),
                ChildOf(slot),
            ));
        } else {
            let empty = commands
                .spawn((
                    InventorySlotNode(slot_idx),
                    Node {
                        width: px(94),
                        height: px(36),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(px(1.0)),
                        border_radius: BorderRadius::all(px(5)),
                        ..default()
                    },
                    BackgroundColor(SLOT_EMPTY_BG),
                    BorderColor::all(Color::srgba(0.45, 0.35, 0.20, 0.45)),
                    ChildOf(grid),
                ))
                .id();
            commands.spawn((
                BagLabel::EmptySlot,
                Text::new(i18n::tr(locale, i18n::TextKey::BagEmptySlot)),
                TextFont::from_font_size(10.0),
                TextColor(Color::srgba(0.55, 0.50, 0.42, 0.60)),
                ChildOf(empty),
            ));
        }
    }
}
