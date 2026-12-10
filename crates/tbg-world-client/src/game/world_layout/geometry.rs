//! Region navigation paths, pond rim shaping, and signed-distance geometry helpers.

use bevy::prelude::*;
use tbg_world_core::{
    Position,
    content::{Bounds, Catalog, PassageKind, RegionDefinition, StructureKind},
    navigation::NavGrid,
};

pub(super) const CM: f32 = 0.01;
pub(super) const PATH_HALF_WIDTH_M: f32 = 1.5;

/// Worn trails from the arrival pad to each passage, the creature's home and each herd.
pub(super) fn paths(region: &RegionDefinition, catalog: &Catalog) -> Vec<Vec<Vec2>> {
    let start = region.default_spawn_position();
    let mut goals: Vec<Position> = region
        .passages()
        .iter()
        .map(|passage| center(passage.trigger()))
        .collect();
    if catalog.creature().region_key() == region.key()
        && let Some(home) = region.spawn_pad_position(catalog.creature().home_pad_key())
    {
        goals.push(home);
    }
    goals.extend(
        region
            .territories()
            .iter()
            .filter_map(|territory| region.spawn_pad_position(territory.home_pad_key())),
    );
    // A service's counter can face any direction. Follow its authored public approach.
    goals.extend(
        region
            .settlement_services()
            .iter()
            .filter_map(|s| region.settlement_place(s))
            .map(|p| p.position()),
    );
    // ADR-0051: worn trails lead to the promenade beside every exhibit's viewing point.
    goals.extend(
        region
            .ranch()
            .into_iter()
            .flat_map(|ranch| ranch.pens())
            .flat_map(|pen| pen.slots())
            .filter_map(|slot| promenade(region, slot.position(), slot.inspection_point())),
    );
    // Older buildings without a service keep their original porch spur.
    for structure in region.structures() {
        if structure.kind() == StructureKind::Building
            && !region
                .settlement_services()
                .iter()
                .any(|s| s.structure_id == structure.key())
        {
            let porch = match structure.footprint() {
                Some(bounds) => Position::new(
                    (bounds.min().x_cm + bounds.max().x_cm) / 2,
                    bounds.max().z_cm + 160,
                ),
                None => Position::new(structure.position().x_cm, structure.position().z_cm + 420),
            };
            if region.is_walkable(porch, 150) {
                goals.push(porch);
            }
        }
    }
    let grid = NavGrid::build(region, 150);
    goals
        .into_iter()
        .filter_map(|goal| grid.route(region, start, goal))
        .map(|route| {
            std::iter::once(meters(start))
                .chain(route.into_iter().map(meters))
                .collect()
        })
        .collect()
}

/// The first point out from a viewing point, away from its animal, wide enough for a mounted
/// trail; viewing points themselves stand at the fence.
fn promenade(region: &RegionDefinition, animal: Position, view: Position) -> Option<Position> {
    let (dx, dz) = (view.x_cm - animal.x_cm, view.z_cm - animal.z_cm);
    let (sx, sz) = if dx.abs() > dz.abs() {
        (dx.signum(), 0)
    } else {
        (0, dz.signum())
    };
    (0..=8)
        .map(|i| Position::new(view.x_cm + sx * 50 * i, view.z_cm + sz * 50 * i))
        .find(|p| region.is_walkable(*p, 150))
}

pub(super) fn pads(region: &RegionDefinition) -> Vec<Rect> {
    region
        .passages()
        .iter()
        .map(|passage| rect(passage.trigger()))
        .collect()
}

/// Where each walk-through road meets the edge. Interior portals do not open the border.
pub(super) fn gates(region: &RegionDefinition, bounds: Rect) -> Vec<Vec2> {
    region
        .passages()
        .iter()
        .filter(|passage| passage.kind() == PassageKind::Road)
        .map(|passage| road_edge(bounds, rect(passage.trigger()).center()).0)
        .collect()
}

/// The nearest edge to an authored crossing, and the direction back into the region.
pub(in crate::game) fn road_edge(bounds: Rect, at: Vec2) -> (Vec2, Vec2) {
    [
        (Vec2::new(bounds.min.x, at.y), Vec2::X),
        (Vec2::new(bounds.max.x, at.y), Vec2::NEG_X),
        (Vec2::new(at.x, bounds.min.y), Vec2::Y),
        (Vec2::new(at.x, bounds.max.y), Vec2::NEG_Y),
    ]
    .into_iter()
    .min_by(|(a, _), (b, _)| a.distance_squared(at).total_cmp(&b.distance_squared(at)))
    .expect("four boundaries")
}

fn center(bounds: Bounds) -> Position {
    let (min, max) = (bounds.min(), bounds.max());
    Position::new((min.x_cm + max.x_cm) / 2, (min.z_cm + max.z_cm) / 2)
}

pub(super) fn meters(position: Position) -> Vec2 {
    Vec2::new(position.x_cm as f32, position.z_cm as f32) * CM
}

pub(in crate::game) fn rect(bounds: Bounds) -> Rect {
    Rect::from_corners(meters(bounds.min()), meters(bounds.max()))
}

pub(super) fn inset(area: Rect, by: f32) -> Rect {
    Rect::from_corners(area.min + by, (area.max - by).max(area.min + by))
}

/// Organic perturbed oval offset from a pond center at `angle`, staying inside
/// the authored `water` rectangle so shoreline props match the water silhouette.
pub(in crate::game) fn pond_rim_offset(center: Vec2, rx: f32, rz: f32, angle: f32) -> Vec2 {
    let phase = center.x * 0.37 + center.y * 0.53;
    let wobble =
        0.88 + 0.065 * (angle * 3.0 + phase).sin() + 0.045 * (angle * 5.0 - phase * 1.3).cos();
    let (c, s) = (angle.cos(), angle.sin());
    let sx = c.signum() * c.abs().powf(0.86);
    let sz = s.signum() * s.abs().powf(0.86);
    Vec2::new(sx * rx * wobble, sz * rz * wobble)
}

/// Approximate signed distance (m) outside the organic pond shoreline (<= 0 inside).
pub(in crate::game) fn pond_signed_distance(area: Rect, at: Vec2) -> f32 {
    let center = area.center();
    let rx = (area.width() * 0.5 - 0.16).max(0.4);
    let rz = (area.height() * 0.5 - 0.16).max(0.4);
    let delta = at - center;
    // Invert the same superellipse used to build the mesh. Polar angle in
    // world space alone puts the wet margin metres away on elongated ponds.
    let scaled = delta / Vec2::new(rx, rz);
    let angle = (scaled.y.signum() * scaled.y.abs().powf(1.0 / 0.86))
        .atan2(scaled.x.signum() * scaled.x.abs().powf(1.0 / 0.86));
    let rim = pond_rim_offset(center, rx, rz, angle);
    let rim_len = rim.length().max(0.1);
    delta.length() - rim_len
}

/// Distance from a point outside a rectangle to it; negative or zero inside.
pub(in crate::game) fn rect_distance(area: Rect, at: Vec2) -> f32 {
    let dx = (area.min.x - at.x).max(at.x - area.max.x).max(0.0);
    let dz = (area.min.y - at.y).max(at.y - area.max.y).max(0.0);
    Vec2::new(dx, dz).length()
}

pub(super) fn segment_distance(point: Vec2, start: Vec2, end: Vec2) -> f32 {
    let leg = end - start;
    let t = ((point - start).dot(leg) / leg.length_squared().max(1e-6)).clamp(0.0, 1.0);
    point.distance(start + leg * t)
}

pub(in crate::game) fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
