//! Deterministic region dressing, settlement props, and geometry queries façade (`ADR-0024`, `ADR-0029`).

mod flora;
mod geometry;
mod habitats;
mod microhabitats;
mod ranch;
mod rims;
mod terrain_features;

#[cfg(test)]
mod tests;

use bevy::prelude::*;
use tbg_world_core::{
    SimulationRng,
    content::{Catalog, RegionDefinition},
};

use crate::scenery::statics::Placement;
use flora::cover_and_wall;
use geometry::{meters, paths};
use terrain_features::{obstacles, shores, structures};

pub(in crate::game) use geometry::{
    pond_rim_offset, pond_signed_distance, rect, rect_distance, smoothstep,
};
pub(in crate::game) use microhabitats::{MicroHabitat, Theme};

pub(super) struct Layout {
    pub placements: Vec<Placement>,
    pub bounds: Rect,
    pub water: Vec<Rect>,
    pub solids: Vec<Rect>,
    pub buildings: Vec<Rect>,
    pub fences: Vec<Rect>,
    /// Fenced yards: ranch pens, rings and reserved plots (ADR-0051).
    pub enclosures: Vec<Rect>,
    pub expansion_plots: Vec<Rect>,
    pub paths: Vec<Vec<Vec2>>,
    pub meadows: Vec<Rect>,
    habitats: Vec<habitats::Habitat>,
    /// Themed plant communities (ENV10), read by ambient wildlife and spot ambience.
    pub micro: Vec<MicroHabitat>,
    pub plaza: Option<(Vec2, f32)>,
    pub pads: Vec<Rect>,
}

impl Layout {
    pub fn path_distance(&self, at: Vec2) -> f32 {
        self.paths
            .iter()
            .flat_map(|path| path.windows(2))
            .map(|leg| geometry::segment_distance(at, leg[0], leg[1]))
            .fold(f32::MAX, f32::min)
    }

    /// Shallow cosmetic relief within the walkable plane, with raised hills outside it.
    pub fn height(&self, at: Vec2) -> f32 {
        let outside = rect_distance(self.bounds, at);
        if outside <= 0.0 {
            use crate::scenery::ground::fractal;
            let mound = (fractal(at * 0.43) - 0.5) * 0.05;
            // Taper into the boundary so the outer bank starts at the same height.
            let interior = (self.bounds.max - at)
                .min(at - self.bounds.min)
                .min_element();
            return mound * smoothstep(0.0, 1.0, interior);
        }
        // Broad foothills meet the baked distant ranges beyond the traversable boundary.
        let rise = smoothstep(2.0, 20.0, outside);
        let spurs = crate::scenery::ground::fractal(at * 0.045 + 13.3);
        let bumps = (crate::scenery::ground::noise(at * 0.19) - 0.5) * 0.67;
        rise * (1.10 + 3.25 * spurs) + bumps * smoothstep(1.0, 8.0, outside)
    }
}

pub(super) struct Random(pub(super) SimulationRng);

impl Random {
    pub(super) fn unit(&mut self) -> f32 {
        (self.0.next_u64() >> 40) as f32 / (1_u64 << 24) as f32
    }

    pub(super) fn pick(&mut self) -> u64 {
        self.0.next_u64()
    }

    pub(super) fn within(&mut self, rect: Rect) -> Vec2 {
        Vec2::new(
            rect.min.x + self.unit() * rect.width(),
            rect.min.y + self.unit() * rect.height(),
        )
    }
}

pub(super) struct Builder<'a> {
    pub layout: Layout,
    pub random: Random,
    pub region: &'a RegionDefinition,
    pub solid_points: Vec<(Vec2, f32)>,
    pub cover_points: Vec<Vec2>,
}

pub(super) fn build(region: &RegionDefinition, catalog: &Catalog) -> Layout {
    let seed = region.key().bytes().fold(0x5442_474f_u64, |hash, byte| {
        hash.rotate_left(7) ^ u64::from(byte)
    });
    let bounds = rect(region.bounds());
    let meadows: Vec<Rect> = region
        .territories()
        .iter()
        .filter_map(|territory| {
            let home = region.spawn_pad_position(territory.home_pad_key())?;
            let half = territory.habitat_half_extent_cm() as f32 * geometry::CM;
            Some(Rect::from_center_half_size(meters(home), Vec2::splat(half)))
        })
        .collect();
    let water: Vec<Rect> = region.water().iter().map(|area| rect(*area)).collect();
    let solids: Vec<Rect> = region.obstacles().iter().map(|area| rect(*area)).collect();
    let expansion_plots: Vec<Rect> = region
        .expansion_plots()
        .iter()
        .map(|area| rect(*area))
        .collect();
    let plaza = region
        .plaza()
        .map(|plaza| {
            (
                meters(plaza.center()),
                plaza.radius_cm() as f32 * geometry::CM,
            )
        })
        .or_else(|| {
            (region.key() == "capital").then(|| (meters(region.default_spawn_position()), 7.0))
        });
    let mut builder = Builder {
        layout: Layout {
            placements: Vec::new(),
            bounds,
            water,
            solids,
            buildings: Vec::new(),
            fences: Vec::new(),
            enclosures: Vec::new(),
            expansion_plots,
            paths: paths(region, catalog),
            meadows,
            habitats: habitats::collect(
                region,
                (catalog.creature().region_key() == region.key())
                    .then_some(catalog.creature().home_pad_key()),
            ),
            micro: Vec::new(),
            plaza,
            pads: geometry::pads(region),
        },
        random: Random(SimulationRng::new(seed)),
        region,
        solid_points: Vec::new(),
        cover_points: Vec::new(),
    };
    structures(&mut builder);
    ranch::plaques(&mut builder);
    habitats::landmarks(&mut builder);
    obstacles(&mut builder);
    shores(&mut builder);
    cover_and_wall(&mut builder);
    habitats::trackways(&mut builder);
    if region.biome() == tbg_world_core::content::RegionBiome::Frontier {
        rims::dress(&mut builder);
        microhabitats::dress(&mut builder);
    }
    builder.layout
}
