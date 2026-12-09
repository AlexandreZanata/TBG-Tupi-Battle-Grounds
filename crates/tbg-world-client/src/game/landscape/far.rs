//! The MID-layer far clusters (ADR-0068): forest masses, rock formations, ruins and camps
//! scattered on the skirt beyond the near wall, merged into a few sector meshes that share
//! one vertex-coloured material. They never cast shadows, sway, collide or think, and they
//! leave every passage's outward valley open.

use std::f32::consts::TAU;

use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};
use tbg_world_core::SimulationRng;

use super::{
    Relief,
    far_kinds::build,
    far_shapes::Dice,
    profile::{Cluster, ClusterKind},
};
use crate::scenery::ground::noise;

/// Merged meshes per ring of distance around the region.
const SECTORS: usize = 12;
/// Clusters closer than this to the bounds go in the inner ring of sectors.
const INNER_RING_M: f32 = 48.0;

/// One placed far object.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct Placed {
    pub kind: ClusterKind,
    pub at: Vec2,
    pub scale: f32,
    pub yaw: f32,
}

/// Ground footprint radius at scale 1, for spacing and for seating on slopes.
fn footprint(kind: ClusterKind) -> f32 {
    match kind {
        ClusterKind::Butte => 13.0,
        ClusterKind::Spire | ClusterKind::Basalt | ClusterKind::Tower => 3.0,
        ClusterKind::Ruin | ClusterKind::Camp => 5.0,
        ClusterKind::Broadleaf | ClusterKind::Conifer | ClusterKind::SnowConifer => 2.4,
        ClusterKind::Ice | ClusterKind::Boulder => 2.0,
        ClusterKind::TreeFern | ClusterKind::Deadwood | ClusterKind::Shrub => 1.5,
    }
}

/// Whether a kind grows in groves with clearings between them.
fn clumps(kind: ClusterKind) -> bool {
    matches!(
        kind,
        ClusterKind::Broadleaf
            | ClusterKind::Conifer
            | ClusterKind::SnowConifer
            | ClusterKind::TreeFern
            | ClusterKind::Shrub
            | ClusterKind::Deadwood
    )
}

fn rect_distance(area: Rect, at: Vec2) -> f32 {
    let dx = (area.min.x - at.x).max(at.x - area.max.x).max(0.0);
    let dz = (area.min.y - at.y).max(at.y - area.max.y).max(0.0);
    Vec2::new(dx, dz).length()
}

/// Deterministic placements of every cluster band of a region.
pub(in crate::game) fn place(key: &str, relief: &Relief, clusters: &[Cluster]) -> Vec<Placed> {
    let bounds = relief.bounds();
    let seed = key
        .bytes()
        .fold(0x4641_5221_u64, |h, b| h.rotate_left(11) ^ u64::from(b));
    let mut rng = SimulationRng::new(seed);
    let mut unit = move || (rng.next_u64() >> 40) as f32 / (1_u64 << 24) as f32;
    let mut placed: Vec<Placed> = Vec::new();
    for (index, cluster) in clusters.iter().enumerate() {
        let outer = Rect::from_corners(bounds.min - cluster.to_m, bounds.max + cluster.to_m);
        let attempts = (outer.width() * outer.height() * cluster.density / 100.0) as usize;
        let grove = Vec2::new(index as f32 * 37.1, index as f32 * 11.3);
        let spacing = footprint(cluster.kind) * cluster.scale[0] * 1.4;
        for _ in 0..attempts {
            let at = outer.min + Vec2::new(unit() * outer.width(), unit() * outer.height());
            let outside = rect_distance(bounds, at);
            let keep = if clumps(cluster.kind) {
                ((noise(at * 0.035 + grove) - 0.32) * 2.6).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let (scale, yaw, roll) = (unit(), unit(), unit());
            if outside < cluster.from_m
                || outside > cluster.to_m
                || roll > keep
                || relief.valley(at) > 0.05
                || placed.iter().any(|other| {
                    other.at.distance_squared(at) < spacing * spacing
                        && (other.kind == cluster.kind || footprint(other.kind) > 2.5)
                })
            {
                continue;
            }
            placed.push(Placed {
                kind: cluster.kind,
                at,
                scale: cluster.scale[0] + scale * (cluster.scale[1] - cluster.scale[0]),
                yaw: yaw * TAU,
            });
        }
    }
    placed
}

/// Merge the placements into a few sector meshes around the region.
pub(in crate::game) fn meshes(relief: &Relief, placed: &[Placed]) -> Vec<Mesh> {
    let bounds = relief.bounds();
    let center = bounds.center();
    let mut sectors: Vec<(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 4]>)> =
        (0..SECTORS * 2).map(|_| Default::default()).collect();
    for (number, object) in placed.iter().enumerate() {
        let offset = object.at - center;
        let wedge = ((offset.y.atan2(offset.x) / TAU + 1.0).fract() * SECTORS as f32) as usize;
        let ring = usize::from(rect_distance(bounds, object.at) > INNER_RING_M);
        let (positions, normals, colors) = &mut sectors[(wedge % SECTORS) + ring * SECTORS];
        let reach = footprint(object.kind) * object.scale * 0.8;
        let ground = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
            .into_iter()
            .map(|direction| relief.height(object.at + direction * reach))
            .fold(f32::MAX, f32::min);
        let transform = Transform::from_xyz(object.at.x, ground - 0.3 * object.scale, object.at.y)
            .with_rotation(Quat::from_rotation_y(object.yaw))
            .with_scale(Vec3::splat(object.scale));
        let shape = build(object.kind, &mut Dice(number as u64 * 0x9e37_79b9 + 17));
        for ((p, n), c) in shape
            .positions
            .iter()
            .zip(&shape.normals)
            .zip(&shape.colors)
        {
            positions.push(transform.transform_point(*p).to_array());
            normals.push((transform.rotation * *n).to_array());
            colors.push(*c);
        }
    }
    sectors
        .into_iter()
        .filter(|(positions, _, _)| !positions.is_empty())
        .map(|(positions, normals, colors)| {
            Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::RENDER_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        })
        .collect()
}

/// The one material every far cluster shares.
pub(in crate::game) fn material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.93,
        reflectance: 0.12,
        cull_mode: None,
        ..default()
    }
}
