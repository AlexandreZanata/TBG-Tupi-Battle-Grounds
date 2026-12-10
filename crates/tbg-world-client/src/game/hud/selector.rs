//! Shared keyboard traversal, activation and brass focus ring for gameplay selectors.

use super::theme::TEXT_GOLD;
use crate::game::{
    GameFrame,
    autofarm::AutoFarmState,
    hunter_bag::HunterBagState,
    map::TacticalMap,
    orders::Orders,
    roster::RosterState,
    settings::{
        SettingsState,
        audio::VolumeBus,
        panel::{self, Section},
        quality::Detail,
    },
    stable::StableUiState,
    vault::{VaultButton, VaultUi},
};
use bevy::{
    ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow,
};

#[derive(Component, Clone, Copy, PartialEq)]
#[require(Outline)]
pub(in crate::game) enum Choice {
    Satchel(usize, crate::game::hunter_bag::Action),
    Mount(usize),
    Vault(usize, VaultButton),
    Farm(usize),
    Language(usize),
    Level(VolumeBus, i8),
    Mute,
    Barks,
    DialogueCaptions,
    Detail(Detail),
    DetailAuto,
    SettingsTab(Section),
    SettingsClose,
    PassageEnergy,
    CameraMode,
    CameraAdjust(i8),
    /// ADR-0067: a Chronicles preference (journal and trail keys, trail style, tracker).
    Chronicle(crate::game::chronicles::ChronicleChoice),
}
#[derive(Clone, Copy, PartialEq)]
enum Menu {
    Bag,
    Stable,
    Vault,
    Farm,
    Settings,
}
impl Choice {
    fn index(self, menu: Menu) -> Option<usize> {
        Some(match (menu, self) {
            (Menu::Vault, Self::Vault(i, _)) => i,
            (Menu::Bag, Self::Satchel(i, _)) => i,
            (Menu::Stable, Self::Mount(i)) | (Menu::Farm, Self::Farm(i)) => i,
            (Menu::Settings, choice) => return choice.settings_index(),
            _ => return None,
        })
    }

    fn settings_index(self) -> Option<usize> {
        Some(match self {
            Self::SettingsTab(tab) => tab as usize,
            Self::Language(i) => 4 + i,
            Self::DetailAuto => 7,
            Self::Detail(detail) => 8 + detail as usize,
            Self::PassageEnergy => 12,
            Self::Level(VolumeBus::Dialogue, step) => 34 + usize::from(step > 0),
            Self::Level(bus, step) => 13 + bus as usize * 2 + usize::from(step > 0),
            Self::Mute => 21,
            Self::Barks => 22,
            Self::DialogueCaptions => 36,
            Self::CameraMode => 23,
            Self::CameraAdjust(action) => match action {
                0 => 24,
                -1 => 25,
                _ => 26,
            },
            Self::Chronicle(choice) => 27 + choice as usize,
            Self::SettingsClose => 33,
            _ => return None,
        })
    }
}

#[derive(Resource, Default)]
pub(in crate::game) struct KeyboardFocus {
    menu: Option<Menu>,
    index: Option<usize>,
    captured: bool,
}
impl KeyboardFocus {
    /// The Auto-Farm menu holds the keyboard and pointer (F6).
    pub(in crate::game) fn farm_menu(&self) -> bool {
        self.menu == Some(Menu::Farm)
    }

    pub(in crate::game) fn settings_content(&self, choice: Choice) -> bool {
        self.menu == Some(Menu::Settings)
            && !matches!(choice, Choice::SettingsTab(_) | Choice::SettingsClose)
            && self
                .index
                .is_some_and(|index| choice.settings_index() == Some(index))
    }
}

pub(in crate::game) fn world_shortcuts(f: Res<KeyboardFocus>) -> bool {
    !f.captured
}

#[derive(SystemParam)]
pub(in crate::game) struct Menus<'w> {
    bag: ResMut<'w, HunterBagState>,
    stable: ResMut<'w, StableUiState>,
    vault: ResMut<'w, VaultUi>,
    settings: ResMut<'w, SettingsState>,
    farm: ResMut<'w, AutoFarmState>,
    frame: Res<'w, GameFrame>,
    orders: ResMut<'w, Orders>,
}
impl Menus<'_> {
    fn accept(&mut self, choice: Choice) {
        match choice {
            Choice::Satchel(_, action) => self.bag.action = Some(action),
            Choice::Vault(_, button) => self.vault.activation = Some(button),
            Choice::Mount(i) => self.stable.requested_instance = self.stable.cards.get(i).copied(),
            Choice::Farm(i) => {
                let target = self.farm.nearby.get(i).map(|s| s.key.clone());
                if let Some(key) = target
                    && self.frame.entities.iter().any(|e| e.local)
                    && !self.farm.toggle(&key)
                {
                    self.orders.cancel();
                }
            }
            pref => panel::activate(&mut self.settings, pref),
        }
    }
}

pub(in crate::game) fn update(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    map: Res<TacticalMap>,
    roster: Res<RosterState>,
    mut f: ResMut<KeyboardFocus>,
    mut menus: Menus,
    mut targets: Query<(
        &Choice,
        &RelativeCursorPosition,
        &ComputedNode,
        &InheritedVisibility,
        &mut Outline,
    )>,
) {
    let farm_mode = keys.just_pressed(KeyCode::F6) || f.menu == Some(Menu::Farm);
    let menu = if !window.focused || map.open || roster.open {
        None
    } else if menus.settings.open {
        Some(Menu::Settings)
    } else if menus.vault.open {
        Some(Menu::Vault)
    } else if menus.stable.open {
        Some(Menu::Stable)
    } else if menus.bag.open {
        Some(Menu::Bag)
    } else if farm_mode && !menus.farm.nearby.is_empty() && !keys.just_pressed(KeyCode::Escape) {
        Some(Menu::Farm)
    } else {
        None
    };
    if f.menu != menu || mouse.just_pressed(MouseButton::Left) {
        f.index = None;
    }
    f.menu = menu;
    f.captured = menu == Some(Menu::Settings);
    let section = menus.settings.section;
    if let Some(menu) = menu {
        let change = keys.just_pressed(KeyCode::Tab) || keys.just_pressed(KeyCode::F6);
        if change {
            let mut indices: Vec<_> = targets
                .iter()
                .filter(|(choice, _, node, visibility, _)| {
                    visible_choice(menu, section, **choice, node, visibility)
                })
                .filter_map(|(choice, ..)| choice.index(menu))
                .collect();
            indices.sort_unstable();
            indices.dedup();
            if !indices.is_empty() {
                let back = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
                let current = f
                    .index
                    .and_then(|index| indices.iter().position(|v| *v == index));
                let next = match (current, back) {
                    (None, true) => indices.len() - 1,
                    (None, false) => 0,
                    (Some(i), true) => (i + indices.len() - 1) % indices.len(),
                    (Some(i), false) => (i + 1) % indices.len(),
                };
                f.index = Some(indices[next]);
                f.captured = true;
            }
        }
        if keys.just_pressed(KeyCode::Enter)
            && let Some(i) = f.index
            && let Some((choice, ..)) = targets.iter().find(|(choice, _, node, visibility, _)| {
                visible_choice(menu, section, **choice, node, visibility)
                    && choice.index(menu) == Some(i)
            })
        {
            menus.accept(*choice);
            f.captured = true;
        }
    }
    for (c, cursor, node, visibility, mut outline) in &mut targets {
        let focused = menu.zip(f.index).is_some_and(|(m, i)| {
            visible_choice(m, section, *c, node, visibility) && c.index(m) == Some(i)
        });
        let color = if focused {
            TEXT_GOLD
        } else if visibility.get() && !node.is_empty() && cursor.cursor_over() {
            Color::srgba(0.90, 0.83, 0.57, 0.58)
        } else {
            Color::NONE
        };
        let v = Outline::new(px(1.5), px(1), color);
        outline.set_if_neq(v);
    }
}

fn visible_choice(
    menu: Menu,
    active: Section,
    choice: Choice,
    node: &ComputedNode,
    visibility: &InheritedVisibility,
) -> bool {
    visibility.get() && !node.is_empty() && (menu != Menu::Settings || active.accepts(choice))
}
