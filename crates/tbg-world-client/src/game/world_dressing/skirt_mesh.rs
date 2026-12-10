//! The MID-layer skirt of the dressed ground (ADR-0068): the same terrain material carried
//! from the fine chunks out to the fog over the decorative relief, crack-free at the seam,
//! with bedrock or basalt exposed where the analytic slopes steepen. It casts no shadow.

use bevy::prelude::*;

use super::super::{
    landscape::skirt,
    world_layout::{Layout, rect_distance, smoothstep},
};
use super::seam::Cut;
use crate::scenery::ground::fractal;

/// The skirt pieces around the chunk-aligned fine ground `inner`. `painted` is the vertex
/// colour of the painted (fallback) terrain at a point.
pub(super) fn pieces(
    layout: &Layout,
    inner: Rect,
    cut: Cut,
    layered: bool,
    rock: Vec3,
    biome: tbg_world_core::content::RegionBiome,
    painted: impl Fn(Vec2) -> [f32; 4],
) -> Vec<Mesh> {
    let sign = rock_sign(biome);
    skirt::meshes(
        inner,
        layout.landscape.skirt.reach_m,
        cut.range(),
        |at| cut.height(layout, at),
        |at, _| skirt::Surface {
            color: if layered {
                open_splat(at)
            } else {
                let [r, g, b, _] = painted(at);
                let color = Vec3::new(r, g, b).lerp(rock, slope_rock(layout, at) * 0.7);
                [color.x, color.y, color.z, 1.0]
            },
            fabric: [sign * slope_rock(layout, at), 0.0],
            variation: [fractal(at * 0.052 + 11.7), fractal(at * 0.172 + 53.2)],
        },
    )
}

/// How far steep decorative slopes expose bedrock (positive) or dark basalt (negative): the
/// Frontier's wooded hills keep their turf and only grey at the steepest banks.
pub(super) fn rock_sign(biome: tbg_world_core::content::RegionBiome) -> f32 {
    use tbg_world_core::content::RegionBiome;
    match biome {
        RegionBiome::Scorched => -1.0,
        RegionBiome::Frontier => 0.4,
        _ => 1.0,
    }
}

/// Bedrock exposure from the slope of the analytic surface, beyond the bounds only.
pub(super) fn slope_rock(layout: &Layout, at: Vec2) -> f32 {
    if rect_distance(layout.bounds, at) <= 0.0 {
        return 0.0;
    }
    smoothstep(0.96, 0.78, layout.relief.normal(at).y)
}

/// The splat of open ground far from every route, pond, plaza and meadow: what `splat`
/// gives there, without walking the layout's features.
fn open_splat(at: Vec2) -> [f32; 4] {
    let soil = 0.28 + fractal(at * 0.11) * 0.38;
    let grass = (1.0 - soil).max(0.0) + 0.05;
    let total = grass + soil;
    [grass / total, soil / total, 0.0, 1.0]
}
