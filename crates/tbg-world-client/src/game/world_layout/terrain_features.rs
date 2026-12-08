//! Settlement structure placement, natural blocking obstacles, and organic pond shores.

use std::f32::consts::TAU;

use bevy::prelude::*;
use tbg_world_core::content::StructureKind;

use super::flora::{Kind, place};
use super::geometry::{inset, meters, pond_rim_offset, rect};
use super::{Builder, habitats::HabitatKind};
use crate::{
    assets::AssetId,
    scenery::statics::{Placement, PropPresentation},
};

fn clear_of_solids(solid_points: &[(Vec2, f32)], at: Vec2, radius: f32) -> bool {
    solid_points
        .iter()
        .all(|(point, other)| point.distance(at) >= radius + other)
}

/// Place declarative settlement buildings, fences, gateways and props authored in JSON (ADR-0029).
pub(super) fn structures(b: &mut Builder<'_>) {
    let mut fence_rects: Vec<Rect> = Vec::new();
    for structure in b.region.structures() {
        let Some(id) = AssetId::parse(structure.asset_id()) else {
            continue;
        };
        let at = meters(structure.position());
        let height = b.layout.height(at);
        let yaw = f32::from(structure.yaw_deg()).to_radians();
        let scale = f32::from(structure.scale_pct()) * 0.01;
        b.layout.placements.push(Placement {
            id,
            transform: Transform::from_xyz(at.x, height, at.y)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
            presentation: PropPresentation {
                shadows: true,
                visible_until: None,
            },
        });
        b.solid_points.push((at, 1.0));
        match structure.kind() {
            StructureKind::Building => {
                if let Some(footprint) = structure.footprint() {
                    b.layout.buildings.push(rect(footprint));
                } else if let Some(obstacle) = b
                    .layout
                    .solids
                    .iter()
                    .copied()
                    .find(|area| inset(*area, -0.01).contains(at))
                {
                    b.layout.buildings.push(obstacle);
                }
            }
            StructureKind::Fence => {
                if let Some(obstacle) = b
                    .layout
                    .solids
                    .iter()
                    .copied()
                    .find(|area| inset(*area, -0.01).contains(at))
                {
                    if !fence_rects.contains(&obstacle) {
                        fence_rects.push(obstacle);
                    }
                } else {
                    let rotated = (structure.yaw_deg().abs() % 180) > 45;
                    let half = if rotated {
                        Vec2::new(0.45, 1.55)
                    } else {
                        Vec2::new(1.55, 0.45)
                    };
                    fence_rects.push(Rect::from_center_half_size(at, half));
                }
            }
            StructureKind::Enclosure => {
                if let Some(footprint) = structure.footprint() {
                    b.layout.enclosures.push(rect(footprint));
                }
            }
            StructureKind::Gate | StructureKind::Prop => {}
        }
    }
    b.layout.fences = fence_rects;
}

/// Fill each natural blocking footprint: trees inside, rocks over it, shrubs at its rim.
pub(super) fn obstacles(b: &mut Builder<'_>) {
    let structure_points: Vec<Vec2> = b
        .region
        .structures()
        .iter()
        .map(|structure| meters(structure.position()))
        .collect();
    // ADR-0070: a structure spanning several blocking boxes (coliseum stands, barriers)
    // declares a footprint; every box under it is architecture, never boulders.
    let footprints: Vec<Rect> = b
        .region
        .structures()
        .iter()
        .filter_map(|structure| structure.footprint().map(rect))
        .collect();
    for obstacle in b.layout.solids.clone() {
        let built = structure_points
            .iter()
            .any(|&point| inset(obstacle, -0.01).contains(point))
            || footprints
                .iter()
                .any(|footprint| !footprint.intersect(inset(obstacle, 0.01)).is_empty());
        if built {
            continue;
        }
        let nearest = b
            .layout
            .habitats
            .iter()
            .min_by(|a, c| {
                obstacle
                    .center()
                    .distance_squared(a.center)
                    .total_cmp(&obstacle.center().distance_squared(c.center))
            })
            .map(|patch| patch.kind);
        let inner = inset(obstacle, 0.15);
        let area = inner.width() * inner.height();
        let trunks = inset(obstacle, 0.9);
        if trunks.width() > 0.0 && trunks.height() > 0.0 {
            let wanted = (area / 14.0).ceil().max(1.0) as usize;
            let mut placed = 0;
            for _ in 0..wanted * 6 {
                if placed >= wanted {
                    break;
                }
                let at = b.random.within(trunks);
                if clear_of_solids(&b.solid_points, at, 1.3) {
                    b.solid_points.push((at, 1.3));
                    let (kind, scale) =
                        if b.region.biome() != tbg_world_core::content::RegionBiome::Frontier {
                            if placed == 0 {
                                (Kind::Strata, 1.55 + b.random.unit() * 0.45)
                            } else {
                                (Kind::Rock, 1.15 + b.random.unit() * 0.55)
                            }
                        } else {
                            match nearest {
                                Some(HabitatKind::Highlands) if placed == 0 => (Kind::Strata, 1.62),
                                Some(HabitatKind::Highlands) => {
                                    (Kind::Tree, 1.28 + b.random.unit() * 0.55)
                                }
                                Some(HabitatKind::Oxbow) if placed % 2 == 0 => (Kind::Rock, 1.45),
                                Some(HabitatKind::Oxbow) => (Kind::TreeFern, 1.10),
                                Some(HabitatKind::Roost) => (Kind::Strata, 1.14),
                                Some(HabitatKind::Den) if placed == 0 => (Kind::Tree, 1.55),
                                Some(HabitatKind::Den | HabitatKind::Lagoon) if placed % 2 == 1 => {
                                    (Kind::TreeFern, 1.34)
                                }
                                _ => (Kind::Tree, 0.85 + b.random.unit() * 0.45),
                            }
                        };
                    place(b, kind, at, scale);
                    placed += 1;
                }
            }
        }
        let spacing = 1.4;
        let columns = (inner.width() / spacing).ceil().max(1.0) as usize;
        let rows = (inner.height() / spacing).ceil().max(1.0) as usize;
        for row in 0..rows {
            for column in 0..columns {
                let cell = Vec2::new(column as f32 + 0.5, row as f32 + 0.5) * spacing;
                let jitter = Vec2::new(b.random.unit(), b.random.unit()) - 0.5;
                let at = (inner.min + cell + jitter * 0.5).min(inner.max);
                if clear_of_solids(&b.solid_points, at, 0.5) {
                    b.solid_points.push((at, 0.5));
                    let scale = 0.85 + b.random.unit() * 0.55;
                    place(b, Kind::Rock, at, scale);
                }
            }
        }
        if b.region.biome() == tbg_world_core::content::RegionBiome::Frontier {
            rim(b, inner, Kind::Shrub, 2.4, 0.35, (0.8, 0.4));
            if area > 8.0 {
                let at = b.random.within(inset(obstacle, 1.8));
                if clear_of_solids(&b.solid_points, at, 0.6) {
                    place(b, Kind::Log, at, 1.0);
                }
            }
        } else if area > 8.0 {
            let at = b.random.within(inset(obstacle, 1.8));
            if clear_of_solids(&b.solid_points, at, 0.8) {
                place(b, Kind::Fossil, at, 0.95);
            }
        }
    }
}

fn rim(
    b: &mut Builder<'_>,
    area: Rect,
    kind: Kind,
    spacing: f32,
    inset_m: f32,
    (base, spread): (f32, f32),
) {
    let edge = inset(area, inset_m);
    let corners = [
        edge.min,
        Vec2::new(edge.max.x, edge.min.y),
        edge.max,
        Vec2::new(edge.min.x, edge.max.y),
    ];
    for side in 0..4 {
        let (from, to) = (corners[side], corners[(side + 1) % 4]);
        let count = (from.distance(to) / spacing).floor() as usize;
        for step in 0..count {
            if b.random.unit() < 0.25 {
                continue;
            }
            let t = (step as f32 + 0.5) / count as f32;
            let scale = base + b.random.unit() * spread;
            place(b, kind, from.lerp(to, t), scale);
        }
    }
}

/// Organic pond shores: reeds, cattails, mossy boulders, ferns on the curved bank plus lily pads.
pub(super) fn shores(b: &mut Builder<'_>) {
    for water in b.layout.water.clone() {
        let center = water.center();
        let rx = (water.width() * 0.5 - 0.16).max(0.4);
        let rz = (water.height() * 0.5 - 0.16).max(0.4);
        let perimeter = std::f32::consts::PI * (rx + rz);
        let reed_steps = (perimeter / 0.72).round().max(10.0) as usize;
        for step in 0..reed_steps {
            if b.random.unit() < 0.24 {
                continue;
            }
            let angle = TAU * (step as f32 + (b.random.unit() - 0.5) * 0.55) / reed_steps as f32;
            let pos =
                center + pond_rim_offset(center, rx, rz, angle) * (0.94 + b.random.unit() * 0.09);
            if water.contains(pos) {
                let kind = if b.random.unit() < 0.65 {
                    Kind::Reed
                } else {
                    Kind::Grass
                };
                let scale = if kind == Kind::Reed {
                    0.85 + b.random.unit() * 0.45
                } else {
                    1.15 + b.random.unit() * 0.55
                };
                place(b, kind, pos, scale);
            }
        }
        let rock_steps = (perimeter / 2.6).round().max(5.0) as usize;
        for step in 0..rock_steps {
            if b.random.unit() < 0.22 {
                continue;
            }
            let angle = TAU * (step as f32 + b.random.unit() * 0.65) / rock_steps as f32;
            let pos =
                center + pond_rim_offset(center, rx, rz, angle) * (0.92 + b.random.unit() * 0.06);
            if water.contains(pos) {
                let s = 0.34 + b.random.unit() * 0.34;
                place(b, Kind::Rock, pos, s);
            }
        }
        let fern_steps = (perimeter / 3.0).round().max(4.0) as usize;
        for step in 0..fern_steps {
            let angle = TAU * (step as f32 + b.random.unit() * 0.8) / fern_steps as f32;
            let pos = center + pond_rim_offset(center, rx, rz, angle) * 1.02;
            if water.contains(pos) {
                let s = 0.65 + b.random.unit() * 0.35;
                place(b, Kind::Fern, pos, s);
            }
        }
        let pad_count = ((rx * rz) / 2.2).round().clamp(3.0, 9.0) as usize;
        for _ in 0..pad_count {
            let angle = b.random.unit() * TAU;
            let radial = 0.22 + b.random.unit() * 0.46;
            let pos = center + pond_rim_offset(center, rx, rz, angle) * radial;
            if water.contains(pos) {
                let s = 0.78 + b.random.unit() * 0.44;
                place(b, Kind::LilyPad, pos, s);
            }
        }
    }
}
