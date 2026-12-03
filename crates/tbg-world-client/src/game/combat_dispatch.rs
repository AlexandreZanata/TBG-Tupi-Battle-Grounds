//! Combat intent dispatching (`Space`, `E`, `Tab`, `Esc`) and engaged auto-strike / auto-shoot.

use bevy::{prelude::*, window::PrimaryWindow};

use super::{GameCatalog, Link, Session, bodies, effects, orders, send};

/// Fire the equipped weapon or strike melee at the engaged target whenever ready.
pub(super) fn auto_strike(
    look: Res<super::camera_mode::Look>,
    mut session: ResMut<Session>,
    orders: Res<orders::Orders>,
    bodies: Res<bodies::Bodies>,
    catalog: Res<GameCatalog>,
    mut strikes: ResMut<effects::Strikes>,
    mut link: NonSendMut<Link>,
) {
    if look.first && !look.captured {
        return;
    }
    let Some(connection) = link.0.as_mut() else {
        return;
    };
    let now = session.clock.elapsed();
    if let orders::Order::Engage(key) = orders.order
        && session.sync.target() != Some(key)
    {
        session
            .sync
            .select_pointer_target(&catalog.0, Some(key), now);
    }
    if !session.sync.attack_ready() {
        return;
    }
    let want_shoot = orders.shoot_target(&session.sync, &catalog).is_some();
    let want_melee = orders
        .strike_target(&session.sync, &catalog, &bodies)
        .is_some();
    if (want_shoot || want_melee)
        && let Some(shot) = session.sync.prepare_shoot(now)
    {
        send(&mut session.sync, &catalog.0, connection, &shot, now);
        if want_melee {
            strikes.local_started = Some(now);
        }
    } else if want_melee && let Some(attack) = session.sync.prepare_attack(now) {
        send(&mut session.sync, &catalog.0, connection, &attack, now);
        strikes.local_started = Some(now);
    }
}

pub(super) fn combat_input(
    keys: Res<ButtonInput<KeyCode>>,
    look: Res<super::camera_mode::Look>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut session: ResMut<Session>,
    mut orders: ResMut<orders::Orders>,
    mut strikes: ResMut<effects::Strikes>,
    catalog: Res<GameCatalog>,
    mut link: NonSendMut<Link>,
) {
    if (look.first && !look.captured) || !window.single().is_ok_and(|window| window.focused) {
        return;
    }
    let now = session.clock.elapsed();
    if keys.any_just_pressed([KeyCode::Space, KeyCode::KeyE, KeyCode::Tab]) {
        orders.cancel_travel();
    }
    // Tab picks the nearest creature and auto-hunts it, in either perspective.
    if keys.just_pressed(KeyCode::Tab) {
        session.sync.select_target(&catalog.0, now);
        if let Some(key) = session.sync.target() {
            orders.give(orders::Order::Engage(key));
        }
    }
    if keys.just_pressed(KeyCode::Escape) {
        orders.cancel();
        session.sync.clear_target();
    }
    if !look.first
        && keys.just_pressed(KeyCode::Space)
        && let Some(connection) = link.0.as_mut()
        && let Some(shot) = session.sync.prepare_shoot(now)
    {
        send(&mut session.sync, &catalog.0, connection, &shot, now);
    }
    if keys.just_pressed(KeyCode::KeyE)
        && let Some(connection) = link.0.as_mut()
        && let Some(attack) = session.sync.prepare_attack(now)
    {
        send(&mut session.sync, &catalog.0, connection, &attack, now);
        strikes.local_started = Some(now);
    }
}
