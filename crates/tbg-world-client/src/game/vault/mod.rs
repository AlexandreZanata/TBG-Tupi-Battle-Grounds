//! Outpost banking interaction and revision-bound private account controls.

mod layout;
use super::{
    GameCatalog, GameFrame, Link, Session, hunter_bag, i18n, map::TacticalMap, roster::RosterState,
    send, settings::SettingsState,
};
use bevy::{
    ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow,
};
use std::{sync::Arc, time::Duration};
use tbg_world_protocol::{VaultAction, VaultView};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Page {
    #[default]
    Weapons,
    Items,
    Coins,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum VaultButton {
    Toggle,
    Page(Page),
    Prev,
    Next,
    Transfer(VaultAction),
    All(bool),
    Refresh,
}

#[derive(Resource, Default)]
pub(in crate::game) struct VaultUi {
    pub open: bool,
    pub activation: Option<VaultButton>,
    page: Page,
    offset: usize,
    amount: String,
    pending: Option<Duration>,
    in_range: bool,
    dirty: bool,
    previous: Option<Arc<VaultView>>,
    locale: Option<i18n::Locale>,
}
#[derive(Component)]
struct Root;

pub(super) fn setup(mut commands: Commands) {
    commands.init_resource::<VaultUi>();
    commands.spawn((
        Root,
        super::map::GameplayHud,
        GlobalZIndex(32),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        bevy::ui::FocusPolicy::Pass,
    ));
}

#[derive(SystemParam)]
pub(super) struct Controls<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    map: Res<'w, TacticalMap>,
    roster: Res<'w, RosterState>,
    settings: Res<'w, SettingsState>,
    bag: ResMut<'w, hunter_bag::HunterBagState>,
    targets: Query<
        'w,
        's,
        (
            &'static VaultButton,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
        ),
    >,
    assets: Res<'w, AssetServer>,
    font: Res<'w, i18n::UiFont>,
    root: Single<'w, 's, Entity, With<Root>>,
}

fn near_counter(frame: &GameFrame, game: &GameCatalog) -> bool {
    if frame.status != super::ClientStatus::Active {
        return false;
    }
    let Some(player) = frame
        .entities
        .iter()
        .find(|player| player.local && player.hp > 0)
    else {
        return false;
    };
    let Some(place) = frame
        .region_id
        .and_then(|id| game.0.region_by_id(id))
        .and_then(|region| region.map_places().iter().find(|p| p.id == "outpost-vault"))
    else {
        return false;
    };
    let dx = player.x_cm - place.x_cm as f32;
    let dz = player.z_cm - place.z_cm as f32;
    dx * dx + dz * dz <= f32::from(place.radius_cm).powi(2)
}

fn coins_from_keyboard(keys: &ButtonInput<KeyCode>, amount: &mut String) -> bool {
    let before = amount.clone();
    if keys.just_pressed(KeyCode::Backspace) {
        amount.pop();
    }
    if keys.just_pressed(KeyCode::Delete) {
        amount.clear();
    }
    for (digit, (main, pad)) in [
        (KeyCode::Digit0, KeyCode::Numpad0),
        (KeyCode::Digit1, KeyCode::Numpad1),
        (KeyCode::Digit2, KeyCode::Numpad2),
        (KeyCode::Digit3, KeyCode::Numpad3),
        (KeyCode::Digit4, KeyCode::Numpad4),
        (KeyCode::Digit5, KeyCode::Numpad5),
        (KeyCode::Digit6, KeyCode::Numpad6),
        (KeyCode::Digit7, KeyCode::Numpad7),
        (KeyCode::Digit8, KeyCode::Numpad8),
        (KeyCode::Digit9, KeyCode::Numpad9),
    ]
    .into_iter()
    .enumerate()
    {
        if (keys.just_pressed(main) || keys.just_pressed(pad)) && amount.len() < 19 {
            amount.push(char::from(b'0' + digit as u8));
        }
    }
    before != *amount
}

impl VaultUi {
    fn activate(&mut self, button: VaultButton, frame: &GameFrame) -> Option<VaultAction> {
        self.dirty = true;
        match button {
            VaultButton::Toggle => {
                self.open = !self.open;
                self.offset = 0;
                self.amount.clear();
                return self.open.then_some(VaultAction::Inspect);
            }
            VaultButton::Page(page) => {
                self.page = page;
                self.offset = 0;
            }
            VaultButton::Prev => self.offset = self.offset.saturating_sub(1),
            VaultButton::Next => self.offset += 1,
            VaultButton::Transfer(action) if self.pending.is_none() => return Some(action),
            VaultButton::Refresh => return Some(VaultAction::Inspect),
            VaultButton::All(withdraw) => {
                if let Some(v) = &frame.vault {
                    self.amount = (if withdraw { v.stored_coins } else { v.wallet }).to_string();
                }
            }
            _ => {}
        }
        None
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    mut ui: Controls,
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    mut state: ResMut<VaultUi>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    let near = !ui.map.open && !ui.roster.open && !ui.settings.open && near_counter(&frame, &game);
    if near != state.in_range {
        state.in_range = near;
        state.dirty = true;
        if !near {
            state.open = false;
            state.activation = None;
            state.pending = None;
        }
    }
    let changed = match (&state.previous, &frame.vault) {
        (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
        (None, None) => false,
        _ => true,
    };
    if changed {
        state.previous = frame.vault.clone();
        state.pending = None;
        state.dirty = true;
    }
    let now = session.clock.elapsed();
    if state
        .pending
        .is_some_and(|at| now.saturating_sub(at) > Duration::from_secs(5))
    {
        state.pending = None;
        state.dirty = true;
    }
    if near && ui.window.focused {
        let mut button = state.activation.take();
        if ui.keys.just_pressed(KeyCode::KeyG)
            || (state.open && ui.keys.just_pressed(KeyCode::Escape))
        {
            button = Some(VaultButton::Toggle);
        } else if ui.mouse.just_pressed(MouseButton::Left) {
            if let Some((choice, _, _)) = ui
                .targets
                .iter()
                .find(|(_, cursor, node)| !node.is_empty() && cursor.cursor_over())
            {
                button = Some(*choice);
            }
        }
        if state.open
            && state.page == Page::Coins
            && coins_from_keyboard(&ui.keys, &mut state.amount)
        {
            state.dirty = true;
        }
        if let Some(action) = button.and_then(|b| state.activate(b, &frame)) {
            let revision = if action == VaultAction::Inspect {
                0
            } else {
                frame.vault.as_ref().map_or(0, |v| v.revision)
            };
            if let Some(msg) = session.sync.prepare_vault(revision, action, now)
                && let Some(connection) = link.0.as_mut()
            {
                send(&mut session.sync, &game.0, connection, &msg, now);
                state.pending = Some(now);
            }
        }
        if state.open {
            ui.bag.open = false;
        }
    }
    let locale = ui.settings.active_locale();
    if state.dirty || state.locale != Some(locale) {
        state.locale = Some(locale);
        state.dirty = false;
        layout::paint(
            &mut commands,
            *ui.root,
            &state,
            &frame,
            locale,
            &ui.font,
            &ui.assets,
        );
    }
}

/// Keep the two private views in revision order when they cross on successive server ticks.
pub(super) fn reconcile(bag: &mut tbg_world_protocol::InventoryView, view: &VaultView) {
    bag.carried_weapons = view.carried_weapons;
    bag.carried_count = view.carried_count;
    bag.carriage_revision = view.revision;
    bag.used_slots = view.bag.len() as u16;
    bag.stacks = view
        .bag
        .iter()
        .map(|row| tbg_world_protocol::InventoryStack {
            item_id: row.item_id.clone(),
            quantity: row.quantity,
        })
        .collect();
}
