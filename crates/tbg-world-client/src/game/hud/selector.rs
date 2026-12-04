//! Shared keyboard traversal, activation and brass focus ring for gameplay selectors.

use super::theme::TEXT_GOLD;
use crate::game::{
    GameFrame,
    autofarm::AutoFarmState,
    hunter_bag::HunterBagState,
    i18n::LanguagePreference,
    map::TacticalMap,
    orders::Orders,
    roster::RosterState,
    settings::{SettingsState, graphics_panel, panel::VolumeBus},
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
    Graphics(graphics_panel::Action),
    PassageEnergy,
    CameraMode,
    CameraAdjust(i8),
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
            (Menu::Stable, Self::Mount(i))
            | (Menu::Farm, Self::Farm(i))
            | (Menu::Settings, Self::Language(i)) => i,
            (Menu::Settings, Self::Level(bus, step)) => {
                3 + bus as usize * 2 + usize::from(step > 0)
            }
            (Menu::Settings, Self::Mute) => 11,
            (Menu::Settings, Self::Barks) => 12,
            (Menu::Settings, Self::Graphics(action)) => 13 + action.index(),
            (Menu::Settings, Self::PassageEnergy) => 22,
            (Menu::Settings, Self::CameraMode) => 23,
            (Menu::Settings, Self::CameraAdjust(action)) => match action {
                0 => 24,
                -1 => 25,
                _ => 26,
            },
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
            Choice::Mount(i) => {
                self.stable.requested_mount = crate::game::mount_profile::STABLE_MOUNTS
                    .get(i)
                    .map(|m| m.catalog_key)
            }
            Choice::Farm(i) => {
                let target = self.farm.nearby.get(i).map(|s| s.key.clone());
                if let (Some(key), Some(local)) =
                    (target, self.frame.entities.iter().find(|e| e.local))
                {
                    let pos = Vec3::new(local.x_cm, 0., local.z_cm) * 0.01;
                    if !self.farm.toggle(&key, pos) {
                        self.orders.cancel();
                    }
                }
            }
            pref => {
                let previous = self.settings.active_locale();
                match pref {
                    Choice::Language(i) => {
                        self.settings.language = [
                            LanguagePreference::Auto,
                            LanguagePreference::PtBr,
                            LanguagePreference::EnUs,
                        ][i]
                    }
                    Choice::Level(bus, sign) => {
                        *crate::game::settings::panel::volume_field_mut(&mut self.settings, bus) +=
                            f32::from(sign) * 0.1
                    }
                    Choice::PassageEnergy => {
                        self.settings.passage_energy = !self.settings.passage_energy
                    }
                    Choice::CameraMode => self.settings.camera.toggle(),
                    Choice::CameraAdjust(action) => {
                        crate::game::camera_mode::tuning::adjust(&mut self.settings, action)
                    }
                    Choice::Graphics(action) => action.apply(&mut self.settings),
                    Choice::Mute => self.settings.muted = !self.settings.muted,
                    Choice::Barks => self.settings.periodic_barks = !self.settings.periodic_barks,
                    _ => return,
                }
                self.settings.persist(previous);
            }
        }
    }
}

pub(in crate::game) fn update(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    map: Res<TacticalMap>,
    roster: Res<RosterState>,
    photo: Res<crate::photo::PhotoMode>,
    mut f: ResMut<KeyboardFocus>,
    mut menus: Menus,
    mut targets: Query<(
        &Choice,
        &RelativeCursorPosition,
        &ComputedNode,
        &mut Outline,
    )>,
) {
    let farm_mode = keys.just_pressed(KeyCode::F6) || f.menu == Some(Menu::Farm);
    let menu = if !window.focused || photo.active() || map.open || roster.open {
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
    f.captured = false;
    if let Some(menu) = menu {
        let change = keys.just_pressed(KeyCode::Tab) || keys.just_pressed(KeyCode::F6);
        if change {
            let mut indices: Vec<_> = targets
                .iter()
                .filter(|(_, _, n, _)| !n.is_empty())
                .filter_map(|(choice, _, _, _)| choice.index(menu))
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
            && let Some((choice, _, _, _)) = targets
                .iter()
                .find(|(c, _, n, _)| !n.is_empty() && c.index(menu) == Some(i))
        {
            menus.accept(*choice);
            f.captured = true;
        }
    }
    for (c, cursor, node, mut outline) in &mut targets {
        let focused = menu
            .zip(f.index)
            .is_some_and(|(m, i)| c.index(m) == Some(i));
        let color = if !node.is_empty() && focused {
            TEXT_GOLD
        } else if !node.is_empty() && cursor.cursor_over() {
            Color::srgba(0.90, 0.83, 0.57, 0.58)
        } else {
            Color::NONE
        };
        let v = Outline::new(px(1.5), px(1), color);
        outline.set_if_neq(v);
    }
}
