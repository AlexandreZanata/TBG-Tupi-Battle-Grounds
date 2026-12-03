//! Worn rims: short turf tufts in loose clumps where feet wear the turf back along
//! routes and around the plaza, never on the trodden tread.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::flora::Kind;
use super::geometry::inset;
use super::{Builder, habitats::HabitatKind};

/// The turf gives way between these distances from a route's centre line; the
/// rendered path edge lies near one metre.
const RIM_NEAR_M: f32 = 0.85;
const RIM_FAR_M: f32 = 1.75;

pub(super) fn dress(b: &mut Builder<'_>) {
    for path in b.layout.paths.clone() {
        for leg in path.windows(2) {
            along_route(b, leg[0], leg[1]);
        }
    }
    if let Some((center, radius)) = b.layout.plaza {
        around_plaza(b, center, radius);
    }
}

/// Stations every one to two and a half metres, each with a tuft clump on one side.
fn along_route(b: &mut Builder<'_>, start: Vec2, end: Vec2) {
    let length = start.distance(end);
    if length < 0.1 {
        return;
    }
    let along = (end - start) / length;
    let across = along.perp();
    let mut walked = b.random.unit() * 1.5;
    while walked < length {
        let side = if b.random.unit() < 0.5 { -1.0 } else { 1.0 };
        let station = start + along * walked;
        let offset = RIM_NEAR_M + 0.15 + b.random.unit() * (RIM_FAR_M - RIM_NEAR_M);
        clump(b, station + across * side * offset);
        walked += 1.0 + b.random.unit() * 1.5;
    }
}

fn around_plaza(b: &mut Builder<'_>, center: Vec2, radius: f32) {
    // The rendered plaza edge sits about a metre inside its nominal radius.
    let edge = radius - 1.0;
    let mut angle = b.random.unit() * TAU;
    let end = angle + TAU;
    while angle < end {
        let out = Vec2::from_angle(angle);
        let turf = center + out * (edge + 0.1 + b.random.unit() * 0.7);
        clump(b, turf);
        angle += (0.9 + b.random.unit() * 1.4) / edge.max(1.0);
    }
}

/// One to three short tufts within half a metre.
fn clump(b: &mut Builder<'_>, center: Vec2) {
    let count = 1 + b.random.pick() % 3;
    for _ in 0..count {
        let at = center + (Vec2::new(b.random.unit(), b.random.unit()) - 0.5) * 0.5;
        if tuft_fits(b, at) {
            b.cover_points.push(at);
            let scale = 0.40 + b.random.unit() * 0.35;
            super::flora::place(b, Kind::Grass, at, scale);
        }
    }
}

fn tuft_fits(b: &Builder<'_>, at: Vec2) -> bool {
    let layout = &b.layout;
    layout.bounds.contains(at)
        && !blocked(b, at, 0.3)
        && layout.path_distance(at) >= RIM_NEAR_M
        && !layout
            .plaza
            .is_some_and(|(center, radius)| center.distance(at) < radius - 1.4)
        && !matches!(layout.habitat_at(at), Some((HabitatKind::Roost, w)) if w > 0.45)
        && b.cover_points
            .iter()
            .all(|other| other.distance_squared(at) >= 0.12)
}

fn blocked(b: &Builder<'_>, at: Vec2, margin: f32) -> bool {
    let layout = &b.layout;
    layout
        .solids
        .iter()
        .chain(&layout.water)
        .chain(&layout.pads)
        .any(|area| inset(*area, -margin).contains(at))
}
