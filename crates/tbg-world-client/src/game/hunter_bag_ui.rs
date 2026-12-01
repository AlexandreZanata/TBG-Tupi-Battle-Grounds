//! Bottom-left Hunter's Bags ("Bolsas de Cacador") HUD button, inventory drawer,
//! and live weapon equipment switcher (ADR-0030).
//!
//! - Renders a brass-framed bottom-left bag icon showing the real 3D Blender portrait
//!   of the player's currently equipped Hunter's Bag (`Bolsa de Cacador` 6 slots or
//!   `Mochila de Explorador` 12 slots).
//! - Clicking the bag icon or pressing `B` opens the inventory drawer displaying:
//!   1. Bag Switcher (both 3D bags unlocked for immediate testing)
//!   2. Active Equipped Weapon Slot (1 equipped weapon at a time)
//!   3. Inventory Grid carrying all 3 unlocked 3D-pictured weapons (`Besta Tupi`,
//!      `Bacamarte de Silex`, `Carabina de Explorador`) + empty frontier slots
//! - Clicking any weapon (or pressing `1`/`2`/`3`) sends `IntentKind::SelectWeapon`
//!   authoritatively so the 3D weapon swaps immediately on the character and over multiplayer.

use bevy::{
    ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow,
};

use super::{
    GameCatalog, GameFrame, Link, Session,
    mount_profile::{HUNTER_BAGS, WEAPONS, weapon_profile},
    send,
};

const PANEL_BG: Color = Color::srgba(0.08, 0.06, 0.05, 0.92);
const SLOT_BG: Color = Color::srgba(0.21, 0.16, 0.12, 0.96);
const SLOT_EMPTY_BG: Color = Color::srgba(0.11, 0.09, 0.07, 0.78);
const BORDER_BRASS: Color = Color::srgb(0.68, 0.52, 0.25);
const BORDER_ACTIVE: Color = Color::srgb(0.98, 0.78, 0.30);
const TEXT_IVORY: Color = Color::srgb(0.96, 0.91, 0.78);
const TEXT_MUTED: Color = Color::srgb(0.75, 0.70, 0.60);
const TEXT_GOLD: Color = Color::srgb(0.98, 0.78, 0.30);

/// Local Hunter's Bag state (equipped bag tier + drawer open + scripted tour control).
#[derive(Resource, Default)]
pub(super) struct HunterBagState {
    pub open: bool,
    /// `0` = Bolsa de Cacador (6 slots), `1` = Mochila de Explorador (12 slots).
    pub active_bag: u8,
    /// Pending authoritative weapon selection requested via UI click, hotkey, or tour.
    pub requested_weapon: Option<u8>,
}

#[derive(Resource)]
pub(super) struct BagUiIcons {
    bags: Vec<Handle<Image>>,
    weapons: Vec<Handle<Image>>,
}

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
pub(super) struct BagSelectButton(u8);

#[derive(Component)]
pub(super) struct EquippedWeaponIcon;

#[derive(Component)]
pub(super) struct EquippedWeaponInfo;

#[derive(Component)]
pub(super) struct WeaponSlotButton(u8);

#[derive(Component)]
pub(super) struct InventorySlotNode(usize);

pub(super) fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.init_resource::<HunterBagState>();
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

    // 1. Bottom-Left Hunter's Bag HUD Button (3D Blender photo of current bag!)
    let hud_btn = commands
        .spawn((
            BagHudButton,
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

    // Hotkey badge top-left `[B]`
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
        Text::new("B"),
        TextFont::from_font_size(11.0),
        TextColor(TEXT_GOLD),
        ChildOf(key_badge),
    ));

    // Slot count pill bottom-right `3/6`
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
        Text::new("3/6"),
        TextFont::from_font_size(10.5),
        TextColor(TEXT_IVORY),
        ChildOf(count_badge),
    ));

    // 2. Hunter's Bag Inventory Drawer (4-column compact layout sits well below top-left crest!)
    let drawer = commands
        .spawn((
            BagDrawer,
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
            BorderColor::all(BORDER_BRASS),
        ))
        .id();

    // Header
    commands.spawn((
        BagDrawerTitle,
        Text::new("Bolsa de Cacador  (3 / 6)"),
        TextFont::from_font_size(15.0),
        TextColor(TEXT_GOLD),
        ChildOf(drawer),
    ));

    // Bag Switcher Row (2 unlocked 3D Hunter's Bags!)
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
            Text::new(bag.display_name),
            TextFont::from_font_size(11.0),
            TextColor(TEXT_IVORY),
            ChildOf(col),
        ));
        commands.spawn((
            Text::new(format!("{} espacos", bag.capacity)),
            TextFont::from_font_size(10.0),
            TextColor(TEXT_MUTED),
            ChildOf(col),
        ));
    }

    // Active Equipped Weapon Slot ("Arma Equipada — 1/1")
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
        Text::new("ARMA EQUIPADA (1/1)\nBesta Tupi\nDano 8 | Alcance 12m"),
        TextFont::from_font_size(11.5),
        TextColor(TEXT_IVORY),
        ChildOf(eq_box),
    ));

    // Inventory Grid Label
    commands.spawn((
        Text::new("Armas na Bolsa (clique ou 1 / 2 / 3 para equipar)"),
        TextFont::from_font_size(11.0),
        TextColor(TEXT_MUTED),
        ChildOf(drawer),
    ));

    // 12-slot Grid (4 cols x 3 rows: slots 0..3 hold all 3 unlocked 3D weapons)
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
                Text::new(short_weapon_label(weapon.id)),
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
                Text::new("Vazio"),
                TextFont::from_font_size(10.0),
                TextColor(Color::srgba(0.55, 0.50, 0.42, 0.60)),
                ChildOf(empty),
            ));
        }
    }

    commands.insert_resource(BagUiIcons {
        bags: bag_icons,
        weapons: weapon_icons,
    });
}

fn short_weapon_label(id: u8) -> &'static str {
    match id {
        0 => "[1] Besta Tupi",
        1 => "[2] Bacamarte",
        2 => "[3] Carabina",
        _ => "Arma",
    }
}

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(super) struct BagButtons<'w, 's> {
    hud: Query<'w, 's, &'static RelativeCursorPosition, With<BagHudButton>>,
    bags: Query<
        'w,
        's,
        (
            &'static RelativeCursorPosition,
            &'static BagSelectButton,
            &'static mut BorderColor,
        ),
        Without<WeaponSlotButton>,
    >,
    weapons: Query<
        'w,
        's,
        (
            &'static RelativeCursorPosition,
            &'static WeaponSlotButton,
            &'static mut BorderColor,
        ),
        Without<BagSelectButton>,
    >,
}

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(super) struct BagViews<'w, 's> {
    drawer: Single<'w, 's, &'static mut Node, (With<BagDrawer>, Without<InventorySlotNode>)>,
    slots: Query<'w, 's, (&'static InventorySlotNode, &'static mut Node), Without<BagDrawer>>,
    hud_icon:
        Single<'w, 's, &'static mut ImageNode, (With<BagHudIcon>, Without<EquippedWeaponIcon>)>,
    hud_count: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<BagHudCount>,
            Without<BagDrawerTitle>,
            Without<EquippedWeaponInfo>,
        ),
    >,
    drawer_title: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<BagDrawerTitle>,
            Without<BagHudCount>,
            Without<EquippedWeaponInfo>,
        ),
    >,
    eq_icon:
        Single<'w, 's, &'static mut ImageNode, (With<EquippedWeaponIcon>, Without<BagHudIcon>)>,
    eq_info: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<EquippedWeaponInfo>,
            Without<BagHudCount>,
            Without<BagDrawerTitle>,
        ),
    >,
}

/// Handle `B` / `1-3` hotkeys, UI button clicks, authoritative `SelectWeapon` sending, and visual sync.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    icons: Res<BagUiIcons>,
    mut state: ResMut<HunterBagState>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
    mut buttons: BagButtons,
    mut views: BagViews,
) {
    let focused = window.single().is_ok_and(|w| w.focused);
    let clicked = focused && mouse.just_pressed(MouseButton::Left);
    if focused {
        if keys.just_pressed(KeyCode::KeyB) {
            state.open = !state.open;
        }
        if keys.just_pressed(KeyCode::Escape) && state.open {
            state.open = false;
        }
        if keys.just_pressed(KeyCode::Digit1) {
            state.requested_weapon = Some(0);
        } else if keys.just_pressed(KeyCode::Digit2) {
            state.requested_weapon = Some(1);
        } else if keys.just_pressed(KeyCode::Digit3) {
            state.requested_weapon = Some(2);
        }
    }
    if clicked {
        for cursor in &buttons.hud {
            if cursor.cursor_over() {
                state.open = !state.open;
            }
        }
        if state.open {
            for (cursor, btn, _) in &buttons.bags {
                if cursor.cursor_over() {
                    state.active_bag = btn.0;
                }
            }
            for (cursor, btn, _) in &buttons.weapons {
                if cursor.cursor_over() {
                    state.requested_weapon = Some(btn.0);
                }
            }
        }
    }

    // Dispatch pending weapon switch authoritatively to server!
    if let Some(weapon_id) = state.requested_weapon.take()
        && let Some(connection) = link.0.as_mut()
    {
        let now = session.clock.elapsed();
        if let Some(msg) = session.sync.prepare_select_weapon(weapon_id, now) {
            send(&mut session.sync, &catalog.0, connection, &msg, now);
        }
    }

    // Sync drawer visibility, bag icon, capacity slots, and equipped weapon highlight!
    let desired_display = if state.open {
        Display::Flex
    } else {
        Display::None
    };
    if views.drawer.display != desired_display {
        views.drawer.display = desired_display;
    }

    let bag_idx = usize::from(state.active_bag).min(HUNTER_BAGS.len() - 1);
    let bag = &HUNTER_BAGS[bag_idx];
    if views.hud_icon.image != icons.bags[bag_idx] {
        views.hud_icon.image = icons.bags[bag_idx].clone();
    }
    let count_str = format!("{}/{}", WEAPONS.len(), bag.capacity);
    if views.hud_count.0 != count_str {
        views.hud_count.0 = count_str;
    }
    let title_str = format!(
        "{}  ({} / {})",
        bag.display_name,
        WEAPONS.len(),
        bag.capacity
    );
    if views.drawer_title.0 != title_str {
        views.drawer_title.0 = title_str;
    }

    for (cursor, btn, mut border) in &mut buttons.bags {
        let color = if btn.0 == state.active_bag || cursor.cursor_over() {
            BORDER_ACTIVE
        } else {
            BORDER_BRASS
        };
        *border = BorderColor::all(color);
    }

    for (slot, mut node) in &mut views.slots {
        let show = slot.0 < bag.capacity;
        let disp = if show { Display::Flex } else { Display::None };
        if node.display != disp {
            node.display = disp;
        }
    }

    let active_weapon_id = frame
        .entities
        .iter()
        .find(|e| e.local)
        .map_or(0, |e| e.weapon_id);
    let wp = weapon_profile(active_weapon_id);
    let wp_idx = usize::from(wp.id).min(icons.weapons.len() - 1);
    if views.eq_icon.image != icons.weapons[wp_idx] {
        views.eq_icon.image = icons.weapons[wp_idx].clone();
    }
    let stats_line = catalog
        .0
        .mount()
        .weapon_by_id(active_weapon_id)
        .map(|w| {
            format!(
                "Dano {} | Alcance {:.1}m | Recarga {:.1}s",
                w.damage_hp(),
                w.range_cm() as f32 * 0.01,
                f32::from(w.reload_ticks()) * 0.05
            )
        })
        .unwrap_or_else(|| wp.subtitle.to_owned());
    let eq_str = format!("ARMA EQUIPADA (1/1)\n{}\n{stats_line}", wp.display_name);
    if views.eq_info.0 != eq_str {
        views.eq_info.0 = eq_str;
    }

    for (cursor, btn, mut border) in &mut buttons.weapons {
        let color = if btn.0 == active_weapon_id || cursor.cursor_over() {
            BORDER_ACTIVE
        } else {
            BORDER_BRASS
        };
        *border = BorderColor::all(color);
    }
}
