//! Modal input ownership and conversion of atlas clicks into ordinary movement orders.

use super::{
    MapScale, MapSketch, TacticalMap,
    landmarks::PlacePin,
    layout::{Sheet, Toggle},
    window_bounds,
};
use crate::game::{
    GameFrame, Session,
    autofarm::AutoFarmState,
    hud::ControlsHelpOpen,
    hunter_bag::HunterBagState,
    orders::{Order, Orders},
    settings::SettingsState,
    stable::StableUiState,
};
use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::{Position, preview_region_key};

pub(in crate::game) fn world_input_enabled(
    state: Res<TacticalMap>,
    roster: Res<crate::game::roster::RosterState>,
) -> bool {
    !state.captures_input() && !roster.open && !roster.consumed
}

#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::game) struct HitSurfaces<'w, 's> {
    toggles: Query<'w, 's, (&'static Toggle, &'static RelativeCursorPosition)>,
    sheets: Query<'w, 's, (&'static Sheet, &'static RelativeCursorPosition)>,
    pins: Query<
        'w,
        's,
        (
            &'static PlacePin,
            &'static RelativeCursorPosition,
            &'static Node,
        ),
    >,
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    surfaces: HitSurfaces,
    roster: Res<crate::game::roster::RosterState>,
    mut state: ResMut<TacticalMap>,
    frame: Res<GameFrame>,
    sketch: Option<Res<MapSketch>>,
    mut orders: ResMut<Orders>,
    mut session: ResMut<Session>,
    mut farm: ResMut<AutoFarmState>,
    mut bag: ResMut<HunterBagState>,
    mut stable: ResMut<StableUiState>,
    mut settings: ResMut<SettingsState>,
    mut help: ResMut<ControlsHelpOpen>,
) {
    state.consumed = false;
    if !window.focused || roster.open || roster.consumed {
        return;
    }
    if sketch
        .as_ref()
        .is_none_or(|s| frame.region_id.and_then(preview_region_key) != Some(s.region.as_str()))
    {
        state.open = false;
        return;
    }
    let left = mouse.just_pressed(MouseButton::Left);
    let scale = if state.open {
        MapScale::Full
    } else {
        MapScale::Mini
    };
    if keys.just_pressed(KeyCode::KeyM)
        || (state.open && keys.just_pressed(KeyCode::Escape))
        || (left
            && surfaces
                .toggles
                .iter()
                .any(|(t, c)| t.0 == scale && c.cursor_over()))
    {
        if state.open && keys.just_pressed(KeyCode::Escape) {
            orders.cancel();
            farm.cancel();
            session.sync.clear_target();
        }
        state.open = !state.open;
        state.consumed = true;
        if state.open {
            bag.open = false;
            stable.open = false;
            settings.open = false;
            help.0 = false;
        }
        return;
    }
    if !(state.open && (left || mouse.just_pressed(MouseButton::Right))) {
        return;
    }
    let Some(sketch) = sketch else {
        return;
    };
    let Some(bounds) = window_bounds(MapScale::Full, &frame, &sketch) else {
        return;
    };
    if !frame
        .entities
        .iter()
        .any(|e| e.local && e.life != tbg_world_protocol::EntityLife::Defeated)
    {
        return;
    }
    let Some(uv) = surfaces.sheets.iter().find_map(|(s, c)| {
        (s.0 == MapScale::Full && c.cursor_over())
            .then_some(c.normalized)
            .flatten()
    }) else {
        return;
    };
    let pos = surfaces
        .pins
        .iter()
        .find(|(pin, c, n)| {
            pin.scale == MapScale::Full && n.display != Display::None && c.cursor_over()
        })
        .and_then(|(p, _, _)| sketch.places.get(p.index))
        .map_or_else(|| destination(bounds, uv), |place| place.data.position());
    farm.cancel();
    session.sync.clear_target();
    orders.give(Order::MoveTo(pos));
    orders.marker = Some((pos, session.clock.elapsed()));
}

fn destination(bounds: Rect, relative: Vec2) -> Position {
    let at = (bounds.min + bounds.size() * (relative + 0.5).clamp(Vec2::ZERO, Vec2::ONE)) * 100.;
    Position::new(at.x.round() as i32, at.y.round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn map_route_projects_full_rect_in_centimeters_with_north_up() {
        let bounds = Rect::from_corners(Vec2::new(-42., -70.), Vec2::new(90., 70.));
        assert_eq!(
            destination(bounds, Vec2::splat(-0.5)),
            Position::new(-4200, -7000)
        );
        assert_eq!(
            destination(bounds, Vec2::new(0.25, -0.25)),
            Position::new(5700, -3500)
        );
        assert_eq!(
            destination(bounds, Vec2::splat(0.5)),
            Position::new(9000, 7000)
        );
    }
}
