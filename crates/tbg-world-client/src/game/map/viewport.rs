//! World-space atlas projection, zoom and drag state shared by the map surfaces.

use bevy::prelude::*;
use tbg_world_core::{
    Position, RegionId,
    content::{Catalog, RegionDefinition},
};

const DEFAULT_SPAN_M: f32 = 180.;
const MIN_SPAN_M: f32 = 32.;
const DRAG_THRESHOLD: f32 = 0.012;

#[derive(Default)]
pub(super) struct AtlasViewport {
    center: Option<Vec2>,
    span: Option<f32>,
    drag: Option<Drag>,
}

struct Drag {
    start: Vec2,
    last: Vec2,
    moved: bool,
}

impl AtlasViewport {
    pub(super) fn bounds(&self, focus: Vec2) -> Rect {
        Rect::from_center_size(
            self.center.unwrap_or(focus),
            Vec2::splat(self.span.unwrap_or(DEFAULT_SPAN_M)),
        )
    }

    pub(super) fn retained_bounds(&self, focus: Option<Vec2>) -> Option<Rect> {
        self.center.or(focus).map(|center| self.bounds(center))
    }

    pub(super) fn recenter(&mut self, focus: Vec2) {
        self.center = Some(focus);
        self.drag = None;
    }

    pub(super) fn pan(&mut self, focus: Vec2, limits: Rect, delta: Vec2) {
        let view = self.bounds(focus);
        self.center = Some((view.center() + delta * view.size()).clamp(limits.min, limits.max));
    }

    pub(super) fn zoom(&mut self, focus: Vec2, limits: Rect, anchor: Vec2, steps: f32) {
        let view = self.bounds(focus);
        let before = view.width();
        let limit = (limits.size().max_element() * 1.15).max(DEFAULT_SPAN_M);
        let after = (before * 0.83_f32.powf(steps.clamp(-8., 8.))).clamp(MIN_SPAN_M, limit);
        self.span = Some(after);
        self.center =
            Some((view.center() + anchor * (before - after)).clamp(limits.min, limits.max));
    }

    pub(super) fn start_drag(&mut self, at: Vec2) {
        self.drag = Some(Drag {
            start: at,
            last: at,
            moved: false,
        });
    }

    pub(super) fn drag_to(&mut self, at: Vec2, focus: Vec2, limits: Rect) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        if !drag.moved && (at - drag.start).length() < DRAG_THRESHOLD {
            return;
        }
        drag.moved = true;
        let delta = drag.last - at;
        drag.last = at;
        self.pan(focus, limits, delta);
    }

    /// A press that panned the map can never become a movement order on release.
    pub(super) fn finish_drag(&mut self) -> bool {
        self.drag.take().is_some_and(|drag| !drag.moved)
    }

    pub(super) fn cancel_drag(&mut self) {
        self.drag = None;
    }
}

pub(super) fn meters(pos: Position) -> Vec2 {
    Vec2::new(pos.x_cm as f32, pos.z_cm as f32) * 0.01
}

pub(super) fn world_offset(region: &RegionDefinition) -> Vec2 {
    meters(region.world_origin())
}

pub(super) fn translate(area: Rect, offset: Vec2) -> Rect {
    Rect::from_corners(area.min + offset, area.max + offset)
}

pub(super) fn world_bounds(region: &RegionDefinition) -> Rect {
    translate(
        crate::game::world_layout::rect(region.bounds()),
        world_offset(region),
    )
}

pub(super) fn world_extent(catalog: &Catalog) -> Rect {
    catalog
        .regions()
        .iter()
        .map(world_bounds)
        .reduce(|a, b| Rect::from_corners(a.min.min(b.min), a.max.max(b.max)))
        .unwrap_or_else(|| Rect::from_center_size(Vec2::ZERO, Vec2::splat(DEFAULT_SPAN_M)))
}

pub(super) fn regions_at(
    catalog: &Catalog,
    at: Vec2,
) -> impl Iterator<Item = (RegionId, &RegionDefinition)> {
    catalog
        .regions()
        .iter()
        .filter(move |region| world_bounds(region).contains(at))
        .filter_map(|region| Some((catalog.region_id(region.key())?, region)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_pans_and_suppresses_the_release_order() {
        let mut camera = AtlasViewport::default();
        let limits = Rect::from_center_size(Vec2::ZERO, Vec2::splat(1000.));
        camera.start_drag(Vec2::ZERO);
        camera.drag_to(Vec2::splat(0.004), Vec2::ZERO, limits);
        assert!(camera.finish_drag());
        assert_eq!(camera.bounds(Vec2::ZERO).center(), Vec2::ZERO);
        camera.start_drag(Vec2::ZERO);
        camera.drag_to(Vec2::new(0.25, 0.), Vec2::ZERO, limits);
        assert!(!camera.finish_drag());
        assert_eq!(camera.bounds(Vec2::ZERO).center(), Vec2::new(-45., 0.));
        assert_eq!(
            camera.retained_bounds(None),
            Some(camera.bounds(Vec2::ZERO))
        );
    }

    #[test]
    fn zoom_preserves_the_world_point_under_the_pointer() {
        let mut camera = AtlasViewport::default();
        let limits = Rect::from_center_size(Vec2::ZERO, Vec2::splat(1000.));
        let anchor = Vec2::new(0.2, -0.3);
        let before = camera.bounds(Vec2::ZERO);
        camera.zoom(Vec2::ZERO, limits, anchor, 1.);
        let after = camera.bounds(Vec2::ZERO);
        assert!(after.width() < before.width());
        assert!(
            (before.center() + anchor * before.size())
                .distance(after.center() + anchor * after.size())
                < 1e-4
        );
    }
}
