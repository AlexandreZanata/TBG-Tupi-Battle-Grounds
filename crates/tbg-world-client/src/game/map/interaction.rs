//! Modal input ownership and conversion of atlas clicks into ordinary movement orders.

use super::{
    MapScale, MapSketch, TacticalMap, atlas_focus, fog,
    landmarks::{PlaceArt, PlacePin},
    layout::{AtlasAction, MapRoot, Sheet, Toggle},
    viewport, window_bounds,
};
use crate::game::{
    ClientStatus, GameCatalog, GameFrame, Session,
    autofarm::AutoFarmState,
    hud::ControlsHelpOpen,
    hunter_bag::HunterBagState,
    orders::Orders,
    settings::{MapButton, SettingsState},
    stable::StableUiState,
};
use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    prelude::*,
    ui::RelativeCursorPosition,
    window::PrimaryWindow,
};
use tbg_world_core::{Position, RegionId, content::Catalog};
use tbg_world_protocol::{EntityLife, EntityRow, TransferNotice, TransferPhase};

#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::game) struct WorldInput<'w> {
    city: Res<'w, crate::game::city::ServiceContext>,
    map: Res<'w, TacticalMap>,
    roster: Res<'w, crate::game::roster::RosterState>,
    lawless: Res<'w, crate::game::lawless_ui::LawlessUiState>,
    journal: Res<'w, crate::game::chronicles::JournalUi>,
}

impl WorldInput<'_> {
    pub(in crate::game) fn enabled(&self) -> bool {
        !self.city.open
            && !self.city.consumed
            && !self.map.captures_input()
            && !self.roster.open
            && !self.roster.consumed
            && !self.lawless.captures_input()
            && !self.lawless.consumed
            && !self.journal.open
    }
}

pub(in crate::game) fn world_input_enabled(input: WorldInput) -> bool {
    input.enabled()
}

#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::game) struct HitSurfaces<'w, 's> {
    roots: Query<'w, 's, (&'static MapRoot, &'static RelativeCursorPosition)>,
    atlas_actions: Query<'w, 's, (&'static AtlasAction, &'static RelativeCursorPosition)>,
    toggles: Query<'w, 's, (&'static Toggle, &'static RelativeCursorPosition)>,
    sheets: Query<'w, 's, (&'static Sheet, &'static RelativeCursorPosition)>,
    pins: Query<
        'w,
        's,
        (
            &'static PlacePin,
            &'static RelativeCursorPosition,
            &'static Node,
            &'static ZIndex,
            &'static Children,
        ),
    >,
    pin_icons: Query<'w, 's, &'static RelativeCursorPosition, With<PlaceArt>>,
}

impl HitSurfaces<'_, '_> {
    fn toggle(&self, scale: MapScale) -> bool {
        self.toggles
            .iter()
            .any(|(toggle, cursor)| toggle.0 == scale && cursor.cursor_over())
    }

    fn atlas_action(&self) -> Option<AtlasAction> {
        self.atlas_actions
            .iter()
            .find(|(_, cursor)| cursor.cursor_over())
            .map(|(action, _)| *action)
    }

    fn cursor(&self, scale: MapScale) -> Option<&RelativeCursorPosition> {
        self.sheets
            .iter()
            .find(|(sheet, _)| sheet.0 == scale)
            .map(|(_, cursor)| cursor)
    }

    fn pin(&self, scale: MapScale) -> Option<&PlacePin> {
        self.pins
            .iter()
            .filter(|(pin, cursor, node, _, children)| {
                pin.scale == scale
                    && node.display != Display::None
                    && cursor.cursor_over()
                    && (scale == MapScale::Mini
                        || children.iter().any(|child| {
                            self.pin_icons
                                .get(child)
                                .is_ok_and(RelativeCursorPosition::cursor_over)
                        }))
            })
            .max_by_key(|(_, _, _, layer, _)| layer.0)
            .map(|(pin, _, _, _, _)| pin)
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::game) struct MapPanels<'w> {
    city: Res<'w, crate::game::city::ServiceContext>,
    roster: Res<'w, crate::game::roster::RosterState>,
    lawless: Res<'w, crate::game::lawless_ui::LawlessUiState>,
    bag: ResMut<'w, HunterBagState>,
    stable: ResMut<'w, StableUiState>,
    settings: ResMut<'w, SettingsState>,
    help: ResMut<'w, ControlsHelpOpen>,
}

#[derive(Default)]
pub(in crate::game) struct Interruptions {
    previous: Option<EntityRow>,
    notice: Option<TransferNotice>,
}
impl Interruptions {
    fn observed(&mut self, next: Option<EntityRow>, notice: Option<TransferNotice>) -> bool {
        let transfer_failed =
            notice != self.notice && notice.is_some_and(|n| n.phase != TransferPhase::Pending);
        self.notice = notice;
        let hurt = self.previous.zip(next).is_some_and(|(old, row)| {
            (old.entity_id, old.entity_generation) == (row.entity_id, row.entity_generation)
                && ((row.max_hp == old.max_hp && row.hp < old.hp)
                    || (row.pvp_flags & 1 != 0 && old.pvp_flags & 1 == 0))
        });
        self.previous = next;
        transfer_failed || hurt || next.is_some_and(|row| row.life == EntityLife::Defeated)
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    surfaces: HitSurfaces,
    mut panels: MapPanels,
    mut state: ResMut<TacticalMap>,
    frame: Res<GameFrame>,
    sketch: Option<Res<MapSketch>>,
    mut orders: ResMut<Orders>,
    mut session: ResMut<Session>,
    mut farm: ResMut<AutoFarmState>,
    catalog: Res<GameCatalog>,
    mut wheel: MessageReader<MouseWheel>,
    mut interruptions: Local<Interruptions>,
) {
    let wheel_steps: f32 = wheel
        .read()
        .map(|event| match event.unit {
            MouseScrollUnit::Line => event.y,
            MouseScrollUnit::Pixel => event.y * 0.025,
        })
        .sum();
    state.consumed = false;
    if panels.city.open || panels.city.consumed {
        state.viewport.cancel_drag();
        return;
    }
    let interrupted = interruptions.observed(session.sync.local_row(), frame.passage);
    if matches!(
        frame.status,
        ClientStatus::Closed(_) | ClientStatus::Connecting
    ) {
        state.open = false;
        state.viewport.cancel_drag();
        orders.cancel_travel();
        return;
    }
    if interrupted {
        orders.cancel_travel();
    }
    if !window.focused
        || panels.roster.open
        || panels.roster.consumed
        || panels.lawless.captures_input()
        || panels.lawless.consumed
    {
        state.viewport.cancel_drag();
        return;
    }
    let Some((home, local)) = frame.region_id.zip(sketch.as_deref()) else {
        return;
    };
    // Diagnostic capture hook (opt-in via env): open tactical map on a requested region key.
    #[cfg(not(target_arch = "wasm32"))]
    if !state.open
        && frame.discovery.is_some()
        && let Ok(key) = std::env::var("TBG_PREVIEW_MAP_OPEN")
        && !key.is_empty()
    {
        state.open = true;
        if let Some(region) = catalog.0.region(key.trim()) {
            state.focus_region(region);
        }
    }
    if catalog.0.region_id(&local.region) != Some(home) {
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
        || (left && surfaces.toggle(scale))
    {
        state.open = !state.open;
        state.viewport.cancel_drag();
        state.consumed = true;
        if state.open {
            if let Some(focus) = atlas_focus(&frame, &catalog.0) {
                state.viewport.recenter(focus);
            }
            panels.bag.open = false;
            panels.stable.open = false;
            panels.settings.open = false;
            panels.help.0 = false;
        }
        return;
    }
    let right = mouse.just_pressed(MouseButton::Right)
        && (!state.open || !mouse.pressed(MouseButton::Left));
    let left_click = if state.open {
        let Some(focus) = atlas_focus(&frame, &catalog.0) else {
            return;
        };
        let action = surfaces.atlas_action();
        if left && matches!(action, Some(AtlasAction::Button)) {
            cycle_button(&mut panels.settings);
            return;
        }
        atlas_input(
            &mut state,
            &keys,
            &mouse,
            surfaces.cursor(scale),
            action,
            focus,
            viewport::world_extent(&catalog.0),
            wheel_steps,
        )
    } else {
        left
    };
    if !left_click && !right {
        return;
    }
    let over_root = surfaces
        .roots
        .iter()
        .any(|(root, cursor)| root.0 == scale && cursor.cursor_over());
    state.consumed = owns_press(scale, over_root);
    if !state.consumed
        || (!state.open
            && (panels.bag.open || panels.stable.open || panels.settings.open || panels.help.0))
        || !session
            .sync
            .local_row()
            .is_some_and(|row| row.life == EntityLife::Live)
        || !accepts_button(panels.settings.map_button, left_click, right)
    {
        return;
    }
    let Some(cursor) = surfaces
        .cursor(scale)
        .filter(|cursor| cursor.cursor_over())
        .and_then(|cursor| cursor.normalized)
    else {
        return;
    };
    let Some(bounds) = window_bounds(&state, scale, &frame, local, &catalog.0) else {
        return;
    };
    let pin = surfaces.pin(scale);
    let Some((id, requested)) =
        atlas_destination(&catalog.0, &frame, home, scale, bounds, cursor, pin)
    else {
        return;
    };
    let Some(region) = catalog.0.region_by_id(id) else {
        return;
    };
    let gate = pin.and_then(|pin| {
        region.passages().iter().find(|passage| {
            let icon = if passage.is_portal() {
                "passage"
            } else {
                "trail"
            };
            pin.place.data.icon == icon
                && passage.key() == pin.place.data.id
                && passage.trigger().contains(requested)
        })
    });
    if orders.travel_to(&catalog.0, home, id, requested, gate) {
        farm.cancel();
        session.sync.clear_target();
        if let Some((_, point, _)) = orders.travel_preview(home) {
            orders.marker = Some((point, session.clock.elapsed()));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn atlas_input(
    state: &mut TacticalMap,
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    cursor: Option<&RelativeCursorPosition>,
    action: Option<AtlasAction>,
    focus: Vec2,
    limits: Rect,
    wheel_steps: f32,
) -> bool {
    let over_chart = cursor.is_some_and(RelativeCursorPosition::cursor_over);
    let relative = cursor.and_then(|cursor| cursor.normalized);
    let left = mouse.just_pressed(MouseButton::Left);
    let control = action.filter(|_| left);
    if keys.just_pressed(KeyCode::Home) || matches!(control, Some(AtlasAction::Recenter)) {
        state.viewport.recenter(focus);
        return false;
    }
    let mut zoom = 0.;
    zoom += f32::from(
        keys.just_pressed(KeyCode::Equal)
            || keys.just_pressed(KeyCode::NumpadAdd)
            || matches!(control, Some(AtlasAction::ZoomIn)),
    );
    zoom -= f32::from(
        keys.just_pressed(KeyCode::Minus)
            || keys.just_pressed(KeyCode::NumpadSubtract)
            || matches!(control, Some(AtlasAction::ZoomOut)),
    );
    if zoom != 0. {
        state.viewport.zoom(focus, limits, Vec2::ZERO, zoom);
    }
    if over_chart
        && wheel_steps != 0.
        && let Some(anchor) = relative
    {
        state.viewport.zoom(focus, limits, anchor, wheel_steps);
    }
    let pan = Vec2::new(
        f32::from(keys.just_pressed(KeyCode::ArrowRight))
            - f32::from(keys.just_pressed(KeyCode::ArrowLeft)),
        f32::from(keys.just_pressed(KeyCode::ArrowDown))
            - f32::from(keys.just_pressed(KeyCode::ArrowUp)),
    );
    if pan != Vec2::ZERO {
        state.viewport.pan(focus, limits, pan * 0.2);
    }
    if let Some(at) = relative {
        if left && over_chart && control.is_none() {
            state.viewport.start_drag(at);
        } else if mouse.pressed(MouseButton::Left) || mouse.just_released(MouseButton::Left) {
            state.viewport.drag_to(at, focus, limits);
        }
    } else {
        state.viewport.cancel_drag();
    }
    mouse.just_released(MouseButton::Left) && state.viewport.finish_drag() && over_chart
}

fn atlas_destination(
    catalog: &Catalog,
    frame: &GameFrame,
    home: RegionId,
    scale: MapScale,
    window: Rect,
    cursor: Vec2,
    pin: Option<&PlacePin>,
) -> Option<(RegionId, Position)> {
    if let Some(pin) = pin {
        return Some((pin.region, pin.place.data.position()));
    }
    let at = point_at(window, cursor);
    if scale == MapScale::Mini {
        return Some((home, centimeters(at)));
    }
    let world = at + viewport::world_offset(catalog.region_by_id(home)?);
    // At a shared boundary the fog can hide one sector while its neighbor is revealed.
    viewport::regions_at(catalog, world).find_map(|(id, region)| {
        let local = world - viewport::world_offset(region);
        let bounds = crate::game::world_layout::rect(region.bounds());
        fog::FogView::from_frame(id, bounds, frame.discovery.as_deref())
            .is_surveyed(local)
            .then(|| (id, centimeters(local)))
    })
}

fn cycle_button(settings: &mut SettingsState) {
    let locale = settings.active_locale();
    settings.map_button = match settings.map_button {
        MapButton::Both => MapButton::Left,
        MapButton::Left => MapButton::Right,
        MapButton::Right => MapButton::Both,
    };
    settings.persist(locale);
}

fn accepts_button(button: MapButton, left: bool, right: bool) -> bool {
    match button {
        MapButton::Both => left || right,
        MapButton::Left => left,
        MapButton::Right => right,
    }
}

fn owns_press(scale: MapScale, over_root: bool) -> bool {
    scale == MapScale::Full || over_root
}

fn point_at(bounds: Rect, relative: Vec2) -> Vec2 {
    bounds.min + bounds.size() * (relative + 0.5).clamp(Vec2::ZERO, Vec2::ONE)
}

fn centimeters(at: Vec2) -> Position {
    Position::new((at.x * 100.).round() as i32, (at.y * 100.).round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn map_route_projects_full_rect_in_centimeters_with_north_up() {
        let bounds = Rect::from_corners(Vec2::new(-42., -70.), Vec2::new(90., 70.));
        assert_eq!(
            centimeters(point_at(bounds, Vec2::splat(-0.5))),
            Position::new(-4200, -7000)
        );
        assert_eq!(
            centimeters(point_at(bounds, Vec2::new(0.25, -0.25))),
            Position::new(5700, -3500)
        );
        assert_eq!(
            centimeters(point_at(bounds, Vec2::splat(0.5))),
            Position::new(9000, 7000)
        );
    }
    #[test]
    fn map_route_projects_both_visible_sheets_and_prioritizes_clicked_pins() {
        use crate::game::sync::tests::{fixture_catalog, ms, row, start};
        let catalog = fixture_catalog();
        let region = catalog.region("capital").unwrap();
        let mut local = row(1, 1, 1250);
        local.z_cm = 850;
        let frame = start(&catalog, &[local]).frame(ms(0));
        let sketch = MapSketch {
            region: region.key().into(),
            bounds: crate::game::world_layout::rect(region.bounds()),
            places: Vec::new(),
            size: UVec2::ONE,
            base_pixels: vec![0; 4],
            fog_sig: None,
            art: None,
            handle: Handle::default(),
            used_as_remote_chart: false,
        };
        for scale in [MapScale::Mini, MapScale::Full] {
            let bounds =
                window_bounds(&TacticalMap::default(), scale, &frame, &sketch, &catalog).unwrap();
            if scale == MapScale::Mini {
                assert_ne!(bounds, sketch.bounds);
                assert!(bounds.contains(Vec2::new(12.5, 8.5)));
            } else {
                assert_eq!(bounds.center(), Vec2::new(12.5, 8.5));
            }
            let at = centimeters(point_at(bounds, Vec2::ZERO));
            assert_eq!(
                at,
                Position::new(
                    (bounds.center().x * 100.).round() as i32,
                    (bounds.center().y * 100.).round() as i32
                )
            );
            let id = catalog.region_id(region.key()).unwrap();
            let place = super::super::places::landmarks(region).remove(0);
            let pin = PlacePin {
                scale,
                region: id,
                place,
            };
            assert_eq!(
                atlas_destination(&catalog, &frame, id, scale, bounds, Vec2::ZERO, Some(&pin)),
                Some((id, pin.place.data.position()))
            );
        }
    }

    #[test]
    fn c005_atlas_selects_surveyed_ground_across_a_shared_edge() {
        use std::sync::Arc;
        use tbg_world_core::{DISCOVERY_CELL_CM, DISCOVERY_RADIUS_CM, DiscoveryGrid};
        use tbg_world_protocol::{DiscoveryResult, DiscoveryView, RegionDiscovery};

        let catalog = Catalog::shipped().unwrap();
        let home = catalog.region_id("capital").unwrap();
        let forest = catalog.region("outer-forest").unwrap();
        let forest_id = catalog.region_id(forest.key()).unwrap();
        let mut surveyed = DiscoveryGrid::for_bounds(forest.bounds());
        let entry = Position::new(-4_100, 0);
        surveyed.reveal_circle(entry, DISCOVERY_RADIUS_CM);
        let mut frame = GameFrame {
            discovery: Some(Arc::new(DiscoveryView {
                epoch: 1,
                revision: 1,
                result: DiscoveryResult::Ready,
                reveal_radius_cm: DISCOVERY_RADIUS_CM as u16,
                cell_size_cm: DISCOVERY_CELL_CM as u16,
                wallet_balance: None,
                regions: vec![RegionDiscovery {
                    region_id: forest_id.get() as u16,
                    cols: surveyed.cols(),
                    rows: surveyed.rows(),
                    charted: false,
                    visited_bits: surveyed.bits().to_vec(),
                }],
                offers: Vec::new(),
            })),
            ..GameFrame::default()
        };
        let view = Rect::new(75., -50., 175., 50.);
        let pick = |frame: &GameFrame, x| {
            atlas_destination(
                &catalog,
                frame,
                home,
                MapScale::Full,
                view,
                Vec2::new(x, 0.),
                None,
            )
        };
        assert_eq!(
            pick(&frame, -0.25),
            Some((forest_id, Position::new(-4_200, 0)))
        );
        assert_eq!(
            pick(&frame, -0.19),
            Some((forest_id, Position::new(-3_600, 0)))
        );
        assert_eq!(pick(&frame, 0.4), None);

        let discovery = Arc::make_mut(frame.discovery.as_mut().unwrap());
        let capital = catalog.region_by_id(home).unwrap();
        let mut visited = DiscoveryGrid::for_bounds(capital.bounds());
        let target = Position::new(8_000, 0);
        visited.reveal_circle(target, DISCOVERY_RADIUS_CM);
        discovery.regions.push(RegionDiscovery {
            region_id: home.get() as u16,
            cols: visited.cols(),
            rows: visited.rows(),
            charted: false,
            visited_bits: visited.bits().to_vec(),
        });
        assert_eq!(pick(&frame, -0.45), Some((home, target)));
    }

    #[test]
    fn map_route_captures_the_entire_radar_even_with_the_other_mouse_button() {
        assert!(owns_press(MapScale::Mini, true));
        assert!(!owns_press(MapScale::Mini, false));
        assert!(owns_press(MapScale::Full, false));
        assert!(!accepts_button(MapButton::Left, false, true));
        assert!(accepts_button(MapButton::Right, false, true));
        assert!(accepts_button(MapButton::Both, true, false));
        let mut map = TacticalMap::default();
        map.consumed = owns_press(MapScale::Mini, true);
        assert!(map.captures_input());
    }

    #[test]
    fn map_route_interrupts_once_on_damage_or_rejection_and_on_defeat() {
        let mut signals = Interruptions::default();
        let mut player = crate::game::sync::tests::row(1, 1, 0);
        assert!(!signals.observed(Some(player), None));
        player.hp -= 1;
        assert!(signals.observed(Some(player), None));
        assert!(!signals.observed(Some(player), None));
        let failed = Some(TransferNotice {
            source_epoch: 1,
            destination_region_id: 2,
            phase: TransferPhase::Aborted,
        });
        assert!(signals.observed(Some(player), failed));
        assert!(!signals.observed(Some(player), failed));
        player.life = EntityLife::Defeated;
        assert!(signals.observed(Some(player), failed));
    }
}
