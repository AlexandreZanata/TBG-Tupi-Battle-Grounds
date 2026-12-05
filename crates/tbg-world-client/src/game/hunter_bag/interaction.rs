//! Repaint the satchel only on a model, locale or selection change and route all equips to the authority.

use super::{
    Action, HunterBagState, Locale,
    layout::{self, BagRoot},
    model::{self, Entry, Sort, Tab},
};
use crate::game::{
    GameCatalog, GameFrame, Link, Session, i18n::UiFont, mount_profile::WEAPONS, send,
    settings::SettingsState,
};
use bevy::{
    ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow,
};
use tbg_world_protocol::InventoryView;

#[derive(Clone, Copy, Eq, PartialEq)]
struct View {
    locale: Locale,
    open: bool,
    selected_bag: u8,
    active: u8,
    carried: u16,
    carried_count: u8,
    tab: Tab,
    sort: Sort,
    page: usize,
    /// ECO04: the belt's armed position, levels and which weapons are broken.
    belt: u64,
}

/// A fingerprint of what the quick bar draws of the belt. Wear and reloading are left out: a
/// shot or a reload updates its readouts in place (`live`), so it never rebuilds the bar.
fn belt_print(frame: &GameFrame) -> u64 {
    frame.arsenal.as_deref().map_or(0, |b| {
        b.weapons.iter().fold(u64::from(b.armed) + 1, |h, c| {
            let broken = u64::from(c.durability == 0);
            h.wrapping_mul(1_000_003)
                .wrapping_add(broken << 24 | u64::from(c.upgrade) << 8)
                .wrapping_add(u64::from(c.max_durability) << 32)
                .wrapping_add(u64::from(c.instance[0]))
        })
    })
}
#[derive(Default)]
pub(in crate::game) struct Painted {
    view: Option<View>,
    inventory: Option<InventoryView>,
    inspected: Option<Entry>,
    entries: Vec<Entry>,
}
#[derive(SystemParam)]
pub(in crate::game) struct BagUi<'w, 's> {
    input: crate::game::map::WorldInput<'w>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    buttons: Query<
        'w,
        's,
        (
            &'static Action,
            &'static RelativeCursorPosition,
            &'static InheritedVisibility,
            &'static ComputedNode,
        ),
    >,
    root: Single<'w, 's, Entity, With<BagRoot>>,
    assets: Res<'w, AssetServer>,
    font: Res<'w, UiFont>,
    settings: Res<'w, SettingsState>,
}
fn accept(action: Action, state: &mut HunterBagState, entries: &[Entry], frame: &GameFrame) {
    match action {
        Action::Toggle => state.open = !state.open,
        Action::Tab(tab) => {
            state.tab = tab;
            state.page = 0;
            state.inspected = None;
        }
        Action::Sort => {
            state.sort = state.sort.next();
            state.page = 0;
        }
        Action::Page(step) => {
            state.page = state
                .page
                .saturating_add_signed(isize::from(step))
                .min(model::pages(frame, state.tab, entries.len()) - 1)
        }
        Action::Inspect(index) => state.inspected = entries.get(index).cloned(),
        Action::Weapon(index) => {
            state.requested_weapon = Some(index);
            state.inspected = None;
        }
        Action::Arm(slot) => {
            state.requested_arm = Some(slot);
            state.inspected = None;
        }
        Action::Equip => match state.inspected.as_ref() {
            Some(Entry::Bag(b)) => state.active_bag = *b,
            Some(Entry::Armed(slot, _)) => state.requested_arm = Some(*slot),
            Some(entry) => state.requested_weapon = entry.weapon(),
            None => {}
        },
    }
}
#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn update(
    mut commands: Commands,
    ui: BagUi,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut state: ResMut<HunterBagState>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
    mut previous: Local<Painted>,
) {
    // Keep painting authoritative inventory changes while a modal owns the controls.
    let accepts_input = ui.input.enabled();
    if accepts_input
        && state.action.is_some()
        && let Some(action) = state.action.take()
    {
        accept(action, &mut state, &previous.entries, &frame);
    }
    if accepts_input && ui.window.focused {
        // B also closes settings; that press must not open the bag behind it.
        if ui.keys.just_pressed(KeyCode::KeyB) && !ui.settings.open {
            state.open = !state.open;
        }
        if ui.keys.just_pressed(KeyCode::Escape) && state.open {
            state.open = false;
        }
        if !ui.settings.open
            && let Some(index) = [KeyCode::Digit1, KeyCode::Digit2]
                .into_iter()
                .position(|k| ui.keys.just_pressed(k))
        {
            let action = match model::field_slots(&frame).get(index) {
                Some(model::FieldSlot::Armed(slot, _)) => Some(Action::Arm(*slot)),
                Some(model::FieldSlot::Weapon(weapon)) => Some(Action::Weapon(weapon.id)),
                _ => None,
            };
            if let Some(action) = action {
                accept(action, &mut state, &previous.entries, &frame);
            }
        }
        // ADR-0049: Q takes the claw, so only the dinosaur fights.
        if !ui.settings.open && ui.keys.just_pressed(KeyCode::KeyQ) && frame.arsenal.is_some() {
            accept(
                Action::Arm(tbg_world_protocol::UNARMED_SLOT),
                &mut state,
                &previous.entries,
                &frame,
            );
        }
        if !ui.settings.open
            && ui.mouse.just_pressed(MouseButton::Left)
            && let Some((action, ..)) = ui
                .buttons
                .iter()
                .find(|(_, p, v, n)| v.get() && !n.is_empty() && p.cursor_over())
        {
            accept(*action, &mut state, &previous.entries, &frame);
        }
    }
    if accepts_input
        && let Some(slot) = state.requested_arm.take()
        && frame.arsenal.as_deref().is_some_and(|b| {
            (usize::from(slot) < b.weapons.len() || slot == tbg_world_protocol::UNARMED_SLOT)
                && b.armed != slot
        })
        && let Some(connection) = link.0.as_mut()
    {
        let now = session.clock.elapsed();
        if let Some(msg) = session.sync.prepare_arm_weapon(slot, now) {
            send(&mut session.sync, &catalog.0, connection, &msg, now);
        }
    }
    if accepts_input
        && state.requested_weapon.is_some()
        && let Some(slot) = state.requested_weapon.take()
        && model::carried(&frame).any(|w| w.id == slot)
        && let Some(connection) = link.0.as_mut()
    {
        let now = session.clock.elapsed();
        if let Some(msg) = session.sync.prepare_select_weapon(slot, now) {
            send(&mut session.sync, &catalog.0, connection, &msg, now);
        }
    }
    let local = frame.entities.iter().find(|p| p.local);
    let active = local
        .map(|p| p.weapon_id)
        .filter(|id| usize::from(*id) < WEAPONS.len())
        .unwrap_or(tbg_world_core::NO_WEAPON);
    let locale = ui.settings.active_locale();
    let inventory = if state.open {
        frame.inventory.as_ref()
    } else {
        None
    };
    let mut view = View {
        locale,
        open: state.open,
        selected_bag: state.active_bag,
        active,
        carried_count: frame.inventory.as_ref().map_or(0, |bag| bag.carried_count),
        carried: frame
            .inventory
            .as_ref()
            .map_or(0, |bag| bag.carried_weapons),
        tab: state.tab,
        sort: state.sort,
        page: state.page,
        belt: belt_print(&frame),
    };
    if previous.view == Some(view)
        && previous.inspected == state.inspected
        && previous.inventory.as_ref() == inventory
    {
        return;
    }
    let entries = if state.open {
        model::contents(&frame, &state, locale)
    } else {
        vec![]
    };
    state.page = state
        .page
        .min(model::pages(&frame, state.tab, entries.len()) - 1);
    view.page = state.page;
    if state.open
        && let Some(old) = state.inspected.as_ref()
    {
        state.inspected = entries.iter().find(|e| e.same_item(old)).cloned();
    }
    layout::paint(
        &mut commands,
        *ui.root,
        &ui.assets,
        &ui.font,
        locale,
        &state,
        &frame,
        &catalog,
        (
            active,
            local.is_some_and(|p| p.action == crate::game::sync::ACTION_RELOAD),
        ),
        &entries,
    );
    previous.view = Some(view);
    previous.inventory = inventory.cloned();
    previous.entries = entries;
    previous.inspected = state.inspected.clone();
}
