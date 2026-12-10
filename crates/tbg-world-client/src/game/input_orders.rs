//! Keyboard steering, mouse ground movement orders, and pointer target selection.

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::Pace;

use super::{
    ClientStatus, GameCatalog, Link, Session, bodies, input, orders, profiling, scene, send,
};

/// Scripted profile walk, then movement keys, then mouse orders (ADR-0024, ADR-0062).
#[allow(clippy::too_many_arguments)]
pub(super) fn send_movement(
    keys: Res<ButtonInput<KeyCode>>,
    scripted: Res<profiling::ScriptedWalk>,
    vault: Res<super::vault::VaultUi>,
    market: Res<super::market::MarketUi>,
    workshop: Res<super::workshop::WorkshopUi>,
    lawless: Res<super::lawless_ui::LawlessUiState>,
    atlas: Res<super::map::TacticalMap>,
    look: Res<super::camera_mode::Look>,
    settings: Res<super::settings::SettingsState>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut session: ResMut<Session>,
    mut orders: ResMut<orders::Orders>,
    bodies: Res<bodies::Bodies>,
    catalog: Res<GameCatalog>,
    mut link: NonSendMut<Link>,
    time: Res<Time<Real>>,
) {
    let Some(connection) = link.0.as_mut() else {
        return;
    };
    let focused = window.single().is_ok_and(|window| window.focused);
    let now = session.frame_time(&time);
    // One fixed update is one local prediction step, sampled or not (C009-I04).
    session.sync.begin_step(&catalog.0);
    let active_keys =
        focused && !settings.open && !lawless.captures_input() && !atlas.captures_input();
    let keyed = look.steering(input::direction(&keys, active_keys));
    if keyed != (0, 0) && !matches!(orders.order, orders::Order::Engage(_)) {
        orders.cancel();
    }
    let due = session.sync.movement_due(now);
    let climbing = session.sync.local_climbing();
    let run_held = input::running(&keys, active_keys);
    let (steer, pace) = match scripted.heading {
        _ if vault.open || market.open || workshop.open || climbing => {
            (due.then_some((0, 0)), Pace::Walk)
        }
        Some(walk) => (Some(walk), scripted.pace),
        None if keyed != (0, 0) => (Some(keyed), if run_held { Pace::Run } else { Pace::Walk }),
        None if due => (
            Some(orders.steering(&session.sync, &catalog, &bodies)),
            if run_held { Pace::Run } else { Pace::Walk },
        ),
        None => (None, Pace::Walk),
    };
    if let Some((x, z)) = steer {
        match session.sync.prepare_paced_movement(x, z, pace, now) {
            Some(movement) => send(&mut session.sync, &catalog.0, connection, &movement, now),
            None if (x, z) != (0, 0) => session.sync.note_gated_move(),
            None => {}
        }
    }
    if matches!(session.sync.status(), ClientStatus::Closed(_)) {
        link.0 = None;
    }
}

/// Right click moves; left click targets a creature or follows a player.
#[allow(clippy::too_many_arguments)]
pub(super) fn mouse_orders(
    clicks: Res<ButtonInput<MouseButton>>,
    look: Res<super::camera_mode::Look>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    panels: Query<(&RelativeCursorPosition, &ComputedNode, &InheritedVisibility)>,
    camera: Single<(&Camera, &GlobalTransform), With<scene::WorldCamera>>,
    picker: scene::Picker,
    catalog: Res<GameCatalog>,
    mut session: ResMut<Session>,
    mut orders: ResMut<orders::Orders>,
) {
    // A right press may begin a camera drag, so the move command is the click that stays put,
    // given on release (`camera_mode::Orbit`).
    let (left, right) = (clicks.just_pressed(MouseButton::Left), look.orbit.clicked());
    if look.first
        || !(left || right)
        || !window.focused
        || panels.iter().any(|(cursor, node, visibility)| {
            visibility.get() && !node.is_empty() && cursor.cursor_over()
        })
    {
        return;
    }
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let (camera, transform) = camera.into_inner();
    let now = session.clock.elapsed();
    if right {
        if let Some(point) = orders::ground_point(camera, transform, cursor, picker.ground()) {
            orders.give(orders::Order::MoveTo(point));
            orders.marker = Some((point, now));
        }
        return;
    }
    match picker.under_cursor(camera, transform, cursor) {
        Some((key, creature))
            if creature || keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) =>
        {
            session
                .sync
                .select_pointer_target(&catalog.0, Some(key), now);
            if session.sync.target() == Some(key) {
                orders.give(orders::Order::Engage(key));
            }
        }
        Some((key, false)) => {
            session.sync.clear_target();
            orders.give(orders::Order::Follow(key));
        }
        _ => {
            orders.cancel_travel();
        }
    }
}
