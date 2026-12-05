//! Auto-Farm target selection, 28 m area engagement loop, and clean manual cancellation.

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::{
    Position,
    content::{Catalog, DefinitionKind},
};
use tbg_world_protocol::EntityLife;

use super::AutoFarmState;
use crate::game::{
    GameCatalog, GameFrame, Session, input,
    orders::{Order, Orders},
    settings::SettingsState,
    stable::StableUiState,
};

pub(in crate::game) fn pick_next_target(
    frame: &GameFrame,
    catalog: &Catalog,
    active_key: &str,
    anchor: Vec3,
    radius_m: f32,
) -> Option<(u64, u64)> {
    let local = frame.entities.iter().find(|entity| entity.local)?;
    let player_pos = Vec3::new(local.draw_x_cm, 0.0, local.draw_z_cm) * 0.01;

    if let Some(current_key) = frame.target
        && let Some(current) = frame
            .entities
            .iter()
            .find(|e| (e.id, e.generation) == current_key && e.life == EntityLife::Live)
        && catalog
            .definition_id(current.content_ref)
            .is_some_and(|id| id.kind == DefinitionKind::Creature && id.key == active_key)
    {
        let pos = Vec3::new(current.draw_x_cm, 0.0, current.draw_z_cm) * 0.01;
        if pos.distance(anchor) <= radius_m * 1.35 {
            return Some(current_key);
        }
    }

    let in_area = frame
        .entities
        .iter()
        .filter(|e| !e.local && e.life == EntityLife::Live)
        .filter(|e| {
            catalog
                .definition_id(e.content_ref)
                .is_some_and(|id| id.kind == DefinitionKind::Creature && id.key == active_key)
        })
        .filter_map(|e| {
            let pos = Vec3::new(e.draw_x_cm, 0.0, e.draw_z_cm) * 0.01;
            let anchor_dist = pos.distance(anchor);
            (anchor_dist <= radius_m).then_some(((e.id, e.generation), player_pos.distance(pos)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(key, _)| key);

    in_area.or_else(|| {
        frame
            .entities
            .iter()
            .filter(|e| !e.local && e.life == EntityLife::Live)
            .filter(|e| {
                catalog
                    .definition_id(e.content_ref)
                    .is_some_and(|id| id.kind == DefinitionKind::Creature && id.key == active_key)
            })
            .filter_map(|e| {
                let pos = Vec3::new(e.draw_x_cm, 0.0, e.draw_z_cm) * 0.01;
                let anchor_dist = pos.distance(anchor);
                (anchor_dist <= radius_m * 1.4)
                    .then_some(((e.id, e.generation), player_pos.distance(pos)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(key, _)| key)
    })
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn drive_autopilot(
    keys: Res<ButtonInput<KeyCode>>,
    clicks: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    panels: Query<(&RelativeCursorPosition, &Node)>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    stable: Res<StableUiState>,
    settings: Res<SettingsState>,
    map: Res<crate::game::map::TacticalMap>,
    interface: Res<crate::game::interfaces::InterfaceFocus>,
    mut session: ResMut<Session>,
    mut orders: ResMut<Orders>,
    mut state: ResMut<AutoFarmState>,
) {
    if state.last_region != frame.region_id {
        state.last_region = frame.region_id;
        if state.active_species.is_some() {
            state.cancel();
            orders.cancel();
        }
    }
    let Some(active_key) = state.active_species.clone() else {
        return;
    };

    let focused = !settings.open && window.single().is_ok_and(|w| w.focused);
    let manual_wasd = input::direction(&keys, focused) != (0, 0);
    // An Esc that closes an interface only closes it.
    let manual_esc =
        focused && !map.captures_input() && !interface.open && keys.just_pressed(KeyCode::Escape);
    let over_ui = panels
        .iter()
        .any(|(cursor, node)| node.display != Display::None && cursor.cursor_over());
    let manual_right_click =
        focused && !map.captures_input() && clicks.just_pressed(MouseButton::Right) && !over_ui;
    let dead = frame
        .entities
        .iter()
        .find(|e| e.local)
        .is_some_and(|e| e.life == EntityLife::Defeated);

    if manual_wasd || manual_esc || manual_right_click || stable.open || dead {
        state.cancel();
        if !manual_right_click {
            orders.cancel();
        }
        return;
    }

    let Some(local) = frame.entities.iter().find(|e| e.local) else {
        return;
    };
    let player_pos = Vec3::new(local.draw_x_cm, 0.0, local.draw_z_cm) * 0.01;
    let anchor = *state.anchor.get_or_insert(player_pos);
    let now = session.clock.elapsed();

    if let Some(target_key) =
        pick_next_target(&frame, &catalog.0, &active_key, anchor, state.radius_m)
    {
        if session.sync.target() != Some(target_key) {
            session
                .sync
                .select_pointer_target(&catalog.0, Some(target_key), now);
        }
        if orders.order != Order::Engage(target_key) || !orders.melee_brawl {
            orders.give(Order::Engage(target_key));
            orders.melee_brawl = true;
        }
    } else if player_pos.distance(anchor) > 3.0 {
        let anchor_cm = Position::new(
            (anchor.x * 100.0).round() as i32,
            (anchor.z * 100.0).round() as i32,
        );
        if !matches!(orders.order, Order::MoveTo(p) if p == anchor_cm) {
            orders.give(Order::MoveTo(anchor_cm));
        }
    }
}
