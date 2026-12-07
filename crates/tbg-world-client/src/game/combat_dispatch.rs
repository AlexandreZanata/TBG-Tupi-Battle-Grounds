//! Combat intent dispatching (`Space`, `E`, `Tab`, `Esc`) and engaged auto-strike / auto-shoot.

use bevy::{prelude::*, window::PrimaryWindow};

use super::{GameCatalog, Link, Session, bodies, effects, life, orders, send};

/// Programmatic trigger for the mount melee strike (`E`) from HUD hotbar clicks.
#[derive(Resource, Default)]
pub(in crate::game) struct StrikeRequested(pub bool);

/// ECO06: an unprovoked attack on a citizen waits for a confirming second attempt; the first
/// one only warns and drops the order, so an auto-hunt never confirms itself.
fn confirmed(
    gate: &mut life::AttackGate,
    session: &Session,
    catalog: &GameCatalog,
    orders: &mut orders::Orders,
) -> bool {
    let now = session.clock.elapsed();
    let allowed = gate.allow(session.sync.citizen_target(&catalog.0), now);
    if !allowed {
        orders.cancel();
    }
    allowed
}

/// Fire the equipped weapon or strike melee at the engaged target whenever ready.
#[allow(clippy::too_many_arguments)]
pub(super) fn auto_strike(
    look: Res<super::camera_mode::Look>,
    transit: Option<Res<super::transit::Tracker>>,
    mut session: ResMut<Session>,
    mut orders: ResMut<orders::Orders>,
    bodies: Res<bodies::Bodies>,
    catalog: Res<GameCatalog>,
    mut strikes: ResMut<effects::Strikes>,
    mut gate: ResMut<life::AttackGate>,
    mut link: NonSendMut<Link>,
) {
    if (look.first && !look.captured) || transit.as_deref().is_some_and(|t| t.fire_suppressed()) {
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
    // With a weapon a shot in the mount's reach becomes the server's DualAttack; with an empty
    // or broken hand only the mount strikes, so nothing stands "trying to shoot" (ADR-0049).
    let armed = session.sync.usable_weapon().is_some();
    let message = if want_shoot || (want_melee && armed) {
        session.sync.prepare_shoot(&catalog.0, now)
    } else if want_melee {
        session.sync.prepare_attack(&catalog.0, now)
    } else {
        None
    };
    let Some(message) = message else {
        return;
    };
    if !confirmed(&mut gate, &session, &catalog, &mut orders) {
        return;
    }
    send(&mut session.sync, &catalog.0, connection, &message, now);
    if want_melee {
        strikes.local_started = Some(now);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn combat_input(
    keys: Res<ButtonInput<KeyCode>>,
    look: Res<super::camera_mode::Look>,
    transit: Option<Res<super::transit::Tracker>>,
    interface: Res<super::interfaces::InterfaceFocus>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut session: ResMut<Session>,
    mut orders: ResMut<orders::Orders>,
    mut strikes: ResMut<effects::Strikes>,
    mut strike_req: ResMut<StrikeRequested>,
    mut gate: ResMut<life::AttackGate>,
    catalog: Res<GameCatalog>,
    mut link: NonSendMut<Link>,
) {
    let hotbar_strike = std::mem::take(&mut strike_req.0);
    if (look.first && !look.captured)
        || transit.as_deref().is_some_and(|t| t.fire_suppressed())
        || !window.single().is_ok_and(|window| window.focused)
    {
        return;
    }
    let now = session.clock.elapsed();
    if keys.any_just_pressed([KeyCode::Space, KeyCode::KeyE, KeyCode::Tab]) || hotbar_strike {
        orders.cancel_travel();
    }
    // Tab picks the nearest creature and auto-hunts it, in either perspective.
    if keys.just_pressed(KeyCode::Tab) {
        session.sync.select_target(&catalog.0, now);
        if let Some(key) = session.sync.target() {
            orders.give(orders::Order::Engage(key));
        }
    }
    // An Esc that closes an interface only closes it.
    if keys.just_pressed(KeyCode::Escape) && !interface.open {
        orders.cancel();
        session.sync.clear_target();
    }
    if !look.first
        && keys.just_pressed(KeyCode::Space)
        && let Some(connection) = link.0.as_mut()
        && let Some(shot) = session.sync.prepare_shoot(&catalog.0, now)
        && confirmed(&mut gate, &session, &catalog, &mut orders)
    {
        send(&mut session.sync, &catalog.0, connection, &shot, now);
    }
    if (keys.just_pressed(KeyCode::KeyE) || hotbar_strike)
        && let Some(connection) = link.0.as_mut()
        && let Some(attack) = session.sync.prepare_attack(&catalog.0, now)
        && confirmed(&mut gate, &session, &catalog, &mut orders)
    {
        send(&mut session.sync, &catalog.0, connection, &attack, now);
        strikes.local_started = Some(now);
    }
}
