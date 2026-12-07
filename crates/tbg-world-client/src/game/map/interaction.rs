//! Modal input ownership and conversion of atlas clicks into ordinary movement orders.

use super::{
    MapScale, MapSketch, TacticalMap,
    landmarks::PlacePin,
    layout::{MapRoot, SectorAction, Sheet, Toggle},
    window_bounds,
};
use crate::game::{
    ClientStatus, GameCatalog, GameFrame, Session,
    autofarm::AutoFarmState,
    hud::ControlsHelpOpen,
    hunter_bag::HunterBagState,
    orders::{Orders, connected_sectors},
    settings::{MapButton, SettingsState},
    stable::StableUiState,
};
use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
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
    sectors: Query<'w, 's, (&'static SectorAction, &'static RelativeCursorPosition)>,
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

impl HitSurfaces<'_, '_> {
    fn toggle(&self, scale: MapScale) -> bool {
        self.toggles
            .iter()
            .any(|(toggle, cursor)| toggle.0 == scale && cursor.cursor_over())
    }

    fn sector_action(&self, scale: MapScale) -> Option<SectorAction> {
        if scale == MapScale::Mini {
            return None;
        }
        self.sectors
            .iter()
            .find(|(_, c)| c.cursor_over())
            .map(|(a, _)| *a)
    }

    fn point(&self, scale: MapScale, bounds: Rect, sketch: &MapSketch) -> Option<Position> {
        let cursor = self
            .sheets
            .iter()
            .find(|(sheet, c)| sheet.0 == scale && c.cursor_over())?
            .1
            .normalized?;
        let pin = self
            .pins
            .iter()
            .find(|(p, c, node)| {
                p.scale == scale && node.display != Display::None && c.cursor_over()
            })
            .and_then(|(p, _, _)| sketch.places.get(p.index))
            .map(|p| p.data.position());
        Some(picked_destination(bounds, cursor, pin))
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
    mut images: ResMut<Assets<Image>>,
    mut interruptions: Local<Interruptions>,
) {
    state.consumed = false;
    if panels.city.open || panels.city.consumed {
        return;
    }
    let interrupted = interruptions.observed(session.sync.local_row(), frame.passage);
    if matches!(
        frame.status,
        ClientStatus::Closed(_) | ClientStatus::Connecting
    ) {
        state.open = false;
        state.preview = None;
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
        if let Some(target_id) = catalog.0.region_id(key.trim()) {
            state.show(target_id, home, &catalog.0, &mut images);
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
        if state.open && keys.just_pressed(KeyCode::Escape) {
            orders.cancel();
            farm.cancel();
            session.sync.clear_target();
        }
        state.open = !state.open;
        state.preview = None;
        state.consumed = true;
        if state.open {
            panels.bag.open = false;
            panels.stable.open = false;
            panels.settings.open = false;
            panels.help.0 = false;
        }
        return;
    }
    let right = mouse.just_pressed(MouseButton::Right);
    let press = left || right;
    if !press {
        return;
    }
    let over_root = surfaces
        .roots
        .iter()
        .any(|(r, c)| r.0 == scale && c.cursor_over());
    state.consumed = owns_press(scale, over_root);
    if !state.consumed
        || (!state.open
            && (panels.bag.open || panels.stable.open || panels.settings.open || panels.help.0))
    {
        return;
    }
    let shown = state.chart(local);
    let Some(region) = catalog.0.region(&shown.region) else {
        return;
    };
    let Some(id) = catalog.0.region_id(region.key()) else {
        return;
    };
    let action = surfaces.sector_action(scale);
    match action {
        Some(SectorAction::Button) => {
            if left {
                cycle_button(&mut panels.settings);
            }
            return;
        }
        Some(a @ (SectorAction::Previous | SectorAction::Next)) => {
            if let Some(next) =
                adjacent_sector(&catalog.0, home, id, matches!(a, SectorAction::Next))
            {
                state.show(next, home, &catalog.0, &mut images);
            }
            return;
        }
        _ => {}
    }
    if !session
        .sync
        .local_row()
        .is_some_and(|row| row.life == EntityLife::Live)
    {
        return;
    }
    if action.is_none() && !accepts_button(panels.settings.map_button, left, right) {
        return;
    }
    let requested = if matches!(action, Some(SectorAction::Travel)) {
        region.default_spawn_position()
    } else {
        let Some(bounds) = window_bounds(scale, &frame, shown, &catalog.0) else {
            return;
        };
        let Some(point) = surfaces.point(scale, bounds, shown) else {
            return;
        };
        point
    };
    let gate = region
        .passages()
        .iter()
        .find(|p| p.trigger().contains(requested));
    if orders.travel_to(&catalog.0, home, id, requested, gate) {
        farm.cancel();
        session.sync.clear_target();
        if let Some((_, point, _)) = orders.travel_preview(home) {
            orders.marker = Some((point, session.clock.elapsed()));
        }
    }
}

fn adjacent_sector(
    catalog: &Catalog,
    home: RegionId,
    shown: RegionId,
    forward: bool,
) -> Option<RegionId> {
    let sectors = connected_sectors(catalog, home);
    let index = sectors.iter().position(|id| *id == shown)?;
    let offset = if forward { 1 } else { sectors.len() - 1 };
    Some(sectors[(index + offset) % sectors.len()])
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

fn picked_destination(bounds: Rect, relative: Vec2, pin: Option<Position>) -> Position {
    pin.unwrap_or_else(|| destination(bounds, relative))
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
        };
        for scale in [MapScale::Mini, MapScale::Full] {
            let bounds = window_bounds(scale, &frame, &sketch, &catalog).unwrap();
            if scale == MapScale::Mini {
                assert_ne!(bounds, sketch.bounds);
                assert!(bounds.contains(Vec2::new(12.5, 8.5)));
            } else {
                assert_eq!(bounds, sketch.bounds);
            }
            let at = picked_destination(bounds, Vec2::ZERO, None);
            assert_eq!(
                at,
                Position::new(
                    (bounds.center().x * 100.).round() as i32,
                    (bounds.center().y * 100.).round() as i32
                )
            );
            let pin = region.map_places()[0].position();
            assert_eq!(picked_destination(bounds, Vec2::ZERO, Some(pin)), pin);
        }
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
