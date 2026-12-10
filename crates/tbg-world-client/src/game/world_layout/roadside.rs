//! Sparse, nonblocking dressings beside authored routes (ADR-0068 LB-08, ADR-0069).

use bevy::prelude::*;
use tbg_world_core::content::RegionBiome;

use super::{Builder, Layout, geometry};
use crate::{
    assets::AssetId,
    scenery::statics::{Placement, PropPresentation},
};

const STATION_SPACING_M: f32 = 18.0;
const STATION_LIMIT: usize = 24;
const SHAPE_RADIUS_M: f32 = 1.2;
const SETBACK_M: f32 = geometry::PATH_HALF_WIDTH_M + SHAPE_RADIUS_M;

struct Station {
    at: Vec2,
    along: Vec2,
}

pub(super) fn dress(builder: &mut Builder<'_>) {
    for (index, station) in stations(&builder.layout).into_iter().enumerate() {
        let (id, scale) = dressing(builder.region.biome(), index);
        let Some(id) = AssetId::parse(id) else {
            continue;
        };
        let at = station.at;
        builder.layout.placements.push(Placement {
            id,
            transform: Transform::from_xyz(at.x, builder.layout.height(at), at.y)
                .with_rotation(Quat::from_rotation_y(
                    station.along.x.atan2(station.along.y),
                ))
                .with_scale(Vec3::splat(scale)),
            presentation: PropPresentation {
                shadows: false,
                visible_until: Some(36.0),
            },
        });
    }
}

fn dressing(biome: RegionBiome, index: usize) -> (&'static str, f32) {
    if index % 7 == 3 {
        return ("outpost_camp_hearth_a", 0.63);
    }
    match (biome, index % 3) {
        (RegionBiome::Frontier, 0) => ("forest_log_a", 0.49),
        (RegionBiome::Frontier, 1) => ("forest_rock_b", 0.59),
        (RegionBiome::Frontier, _) => ("flora_lycopodites_a", 0.75),
        (RegionBiome::FrozenDesert, 0) => ("flora_deadfall_b", 0.28),
        (RegionBiome::FrozenDesert, 1) => ("flora_frostheath_a", 0.62),
        (RegionBiome::FrozenDesert, _) => ("flora_tussock_b", 0.75),
        (RegionBiome::Scorched, 0) => ("flora_deadfall_c", 0.21),
        (RegionBiome::Scorched, 1) => ("rock_scorched_cinder_a", 0.30),
        (RegionBiome::Scorched, _) => ("flora_tussock_c", 0.75),
        (RegionBiome::SandDesert, 0) => ("flora_ephedra_a", 0.75),
        (RegionBiome::SandDesert, 1) => ("forest_rock_a", 0.37),
        (RegionBiome::SandDesert, _) => ("flora_tussock_a", 0.75),
    }
}

fn stations(layout: &Layout) -> Vec<Station> {
    let mut stations: Vec<Station> = Vec::new();
    for (route, path) in layout.paths.iter().enumerate() {
        let mut next = STATION_SPACING_M * 0.62;
        for leg in path.windows(2) {
            let delta = leg[1] - leg[0];
            let length = delta.length();
            let along = delta.normalize_or_zero();
            while next < length {
                let center = leg[0] + along * next;
                let side = if (route + stations.len()) % 2 == 0 {
                    1.0
                } else {
                    -1.0
                };
                let at = center + along.perp() * side * (SETBACK_M + 0.6);
                if fits(layout, at)
                    && stations
                        .iter()
                        .all(|other| other.at.distance(at) >= STATION_SPACING_M * 0.75)
                {
                    stations.push(Station { at, along });
                    if stations.len() == STATION_LIMIT {
                        return stations;
                    }
                }
                next += STATION_SPACING_M;
            }
            next -= length;
        }
    }
    stations
}

fn fits(layout: &Layout, at: Vec2) -> bool {
    geometry::inset(layout.bounds, SHAPE_RADIUS_M).contains(at)
        && layout.path_distance(at) >= SETBACK_M
        && !layout
            .plaza
            .is_some_and(|(center, radius)| at.distance(center) < radius + SETBACK_M)
        && !layout
            .arena
            .as_ref()
            .is_some_and(|arena| arena.within(at, SHAPE_RADIUS_M))
        && layout
            .solids
            .iter()
            .chain(&layout.water)
            .chain(&layout.enclosures)
            .chain(&layout.expansion_plots)
            .all(|area| !geometry::inset(*area, -SHAPE_RADIUS_M).contains(at))
        && layout.placements.iter().all(|prop| {
            !prop.presentation.shadows || prop.transform.translation.xz().distance(at) >= 2.0
        })
        && layout
            .pads
            .iter()
            .all(|pad| !geometry::inset(*pad, -8.0).contains(at))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR-0068 LB-08 and ADR-0069: scenery leaves the entire worn corridor open.
    #[test]
    fn trail_stations_keep_a_clear_corridor_and_gate_approach() {
        let catalog = crate::game::catalog::load().unwrap();
        for region in catalog
            .regions()
            .iter()
            .filter(|r| r.key().starts_with("trail-forest-"))
        {
            let layout = crate::game::world_layout::build(region, &catalog);
            let stations = stations(&layout);
            assert!(!stations.is_empty(), "{}", region.key());
            assert!(stations.len() <= STATION_LIMIT, "{}", region.key());
            for station in stations {
                assert!(
                    layout.path_distance(station.at) - SHAPE_RADIUS_M
                        >= geometry::PATH_HALF_WIDTH_M
                );
                assert!(
                    layout
                        .pads
                        .iter()
                        .all(|pad| !geometry::inset(*pad, -8.0).contains(station.at))
                );
            }
        }
    }
}
