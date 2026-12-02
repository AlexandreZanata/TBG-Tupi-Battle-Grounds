//! Hunter's Bag button/hotkey interaction, authoritative weapon selection dispatch, and visual sync.

use bevy::{
    ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow,
};

use super::layout::{
    BORDER_ACTIVE, BORDER_BRASS, BagDrawer, BagDrawerTitle, BagHudButton, BagHudCount, BagHudIcon,
    BagLabel, BagSelectButton, EquippedWeaponIcon, EquippedWeaponInfo, InventorySlotNode,
    WeaponSlotButton,
};
use super::{BagUiIcons, HunterBagState};
use crate::game::{
    GameCatalog, GameFrame, Link, Session, i18n,
    mount_profile::{HUNTER_BAGS, WEAPONS, weapon_profile},
    send,
    settings::SettingsState,
};

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::game) struct BagButtons<'w, 's> {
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
pub(in crate::game) struct BagViews<'w, 's> {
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
            Without<BagLabel>,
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
            Without<BagLabel>,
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
            Without<BagLabel>,
        ),
    >,
    static_labels: Query<
        'w,
        's,
        (&'static BagLabel, &'static mut Text),
        (
            Without<BagHudCount>,
            Without<BagDrawerTitle>,
            Without<EquippedWeaponInfo>,
        ),
    >,
}

/// Handle `B` / `1–6` hotkeys, UI button clicks, authoritative `SelectWeapon` sending, and visual sync.
#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn update(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    icons: Res<BagUiIcons>,
    settings: Res<SettingsState>,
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
        let hotkeys = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
        ];
        if let Some(slot) = hotkeys.iter().position(|key| keys.just_pressed(*key)) {
            state.requested_weapon = Some(slot as u8);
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

    if let Some(weapon_id) = state.requested_weapon.take()
        && let Some(connection) = link.0.as_mut()
    {
        let now = session.clock.elapsed();
        if let Some(msg) = session.sync.prepare_select_weapon(weapon_id, now) {
            send(&mut session.sync, &catalog.0, connection, &msg, now);
        }
    }

    let desired_display = if state.open {
        Display::Flex
    } else {
        Display::None
    };
    if views.drawer.display != desired_display {
        views.drawer.display = desired_display;
    }

    let locale = settings.active_locale();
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
        i18n::bag_name(locale, bag.id),
        WEAPONS.len(),
        bag.capacity
    );
    if views.drawer_title.0 != title_str {
        views.drawer_title.0 = title_str;
    }
    for (label, mut text) in &mut views.static_labels {
        let translated = match *label {
            BagLabel::SelectName(id) => i18n::bag_name(locale, id).to_owned(),
            BagLabel::SelectSlots(cap) => {
                format!("{cap} {}", i18n::tr(locale, i18n::TextKey::BagSlotsSuffix))
            }
            BagLabel::WeaponsPrompt => i18n::tr(locale, i18n::TextKey::BagWeaponsPrompt).to_owned(),
            BagLabel::WeaponSlot(id) => i18n::short_weapon_name(locale, id).to_owned(),
            BagLabel::EmptySlot => i18n::tr(locale, i18n::TextKey::BagEmptySlot).to_owned(),
        };
        if text.0 != translated {
            text.0 = translated;
        }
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
    let inspected_id = state
        .open
        .then(|| {
            buttons
                .weapons
                .iter()
                .find(|(cursor, _, _)| cursor.cursor_over())
                .map(|(_, b, _)| b.0)
        })
        .flatten()
        .unwrap_or(active_weapon_id);
    let wp = weapon_profile(inspected_id);
    let wp_idx = usize::from(wp.id).min(icons.weapons.len() - 1);
    if views.eq_icon.image != icons.weapons[wp_idx] {
        views.eq_icon.image = icons.weapons[wp_idx].clone();
    }
    let stats_line = catalog
        .0
        .mount()
        .weapon_by_id(inspected_id)
        .map(|w| {
            format!(
                "{} {} | {} {:.1}m | {} {:.1}s",
                i18n::tr(locale, i18n::TextKey::BagDamageLabel),
                w.damage_hp(),
                i18n::tr(locale, i18n::TextKey::BagRangeLabel),
                w.range_cm() as f32 * 0.01,
                i18n::tr(locale, i18n::TextKey::BagReloadLabel),
                f32::from(w.reload_ticks()) * 0.05
            )
        })
        .unwrap_or_default();
    let eq_str = format!(
        "{} · {}\n{}\n{stats_line}",
        if inspected_id == active_weapon_id {
            i18n::tr(locale, i18n::TextKey::BagEquippedHeader)
        } else {
            match locale {
                i18n::Locale::PtBr => "Atributos",
                i18n::Locale::EnUs => "Attributes",
            }
        },
        i18n::weapon_role(locale, inspected_id),
        i18n::weapon_name(locale, inspected_id)
    );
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
