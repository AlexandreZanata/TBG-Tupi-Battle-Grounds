//! Deterministic region dressing, settlement props, and geometry queries façade (`ADR-0024`, `ADR-0029`).

mod arena_floor;
mod biome_cover;
mod border;
mod cover_spacing;
mod flora;
mod geometry;
mod habitats;
mod microhabitats;
mod outskirts;
mod ranch;
mod relief;
mod rims;
mod roadside;
mod shores;
mod terrain_features;
mod wall_accents;

#[cfg(test)]
mod tests;

use bevy::prelude::*;
use tbg_world_core::{
    SimulationRng,
    content::{Catalog, PassageKind, RegionDefinition},
};

use crate::scenery::statics::Placement;
use cover_spacing::CoverSpacing;
use flora::cover_and_wall;
use geometry::{meters, paths};
use shores::shores;
use terrain_features::{obstacles, structures};

const ROAD_BEYOND_EDGE_M: f32 = 12.0;

pub(in crate::game) use arena_floor::ArenaFloor;
pub(in crate::game) use geometry::{
    pond_rim_offset, pond_signed_distance, rect, rect_distance, road_edge, smoothstep,
};
pub(in crate::game) use microhabitats::{MicroHabitat, Theme};

pub(super) struct Layout {
    pub placements: Vec<Placement>,
    /// The region's landscape profile (ADR-0068): relief, skirt, far clusters, near dressing.
    pub landscape: crate::game::landscape::Preset,
    /// The one ground height function (ADR-0068).
    pub relief: crate::game::landscape::Relief,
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
    /// An arena region's coliseum floor: packed sand and a plant-free footprint (ADR-0070).
    pub arena: Option<ArenaFloor>,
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

    /// The ground height at `at`: the walkable floor inside the bounds, the decorative skirt
    /// beyond them (ADR-0068).
    pub fn height(&self, at: Vec2) -> f32 {
        self.relief.height(at)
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
    cover_points: CoverSpacing,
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
    let landscape = crate::game::landscape::resolve(region.key(), region.biome());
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
    let mut routes = paths(region, catalog);
    let pads = geometry::pads(region);
    let border_roads: Vec<_> = region
        .passages()
        .iter()
        .filter(|passage| passage.kind() == PassageKind::Road)
        .map(|passage| rect(passage.trigger()))
        .collect();
    // Extend the visible tread beyond the transfer trigger into the existing scenery skirt.
    // This is a terrain mark; the server still owns the actual walkable region.
    for road in &border_roads {
        let at = road.center();
        let (edge, inward) = road_edge(bounds, at);
        routes.push(vec![at, edge - inward * ROAD_BEYOND_EDGE_M]);
    }
    let arena = ArenaFloor::of(region);
    let mut flats = relief::flats(region, &water, plaza, &expansion_plots);
    flats.extend(arena.as_ref().map(ArenaFloor::flat));
    let relief = crate::game::landscape::Relief::build(&crate::game::landscape::Site {
        key: region.key(),
        bounds,
        relief: landscape.relief,
        skirt: landscape.skirt,
        paths: &routes,
        flats,
        passages: &border_roads,
    });
    let mut builder = Builder {
        layout: Layout {
            placements: Vec::new(),
            landscape,
            relief,
            bounds,
            water,
            solids,
            buildings: Vec::new(),
            fences: Vec::new(),
            enclosures: Vec::new(),
            expansion_plots,
            paths: routes,
            meadows,
            habitats: habitats::collect(
                region,
                (catalog.creature().region_key() == region.key())
                    .then_some(catalog.creature().home_pad_key()),
            ),
            micro: Vec::new(),
            plaza,
            arena,
            pads,
        },
        random: Random(SimulationRng::new(seed)),
        region,
        solid_points: Vec::new(),
        cover_points: CoverSpacing::default(),
    };
    structures(&mut builder);
    ranch::plaques(&mut builder);
    // Everything placed from here on is natural ground dressing.
    let built = builder.layout.placements.len();
    habitats::landmarks(&mut builder);
    obstacles(&mut builder);
    shores(&mut builder);
    cover_and_wall(&mut builder);
    habitats::trackways(&mut builder);
    if region.biome() == tbg_world_core::content::RegionBiome::Frontier {
        rims::dress(&mut builder);
        microhabitats::dress(&mut builder);
    }
    roadside::dress(&mut builder);
    arena_floor::clear(&mut builder.layout, built);
    builder.layout
}
