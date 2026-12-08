//! The places of a region the walkable relief keeps level (ADR-0068): water, structures, the
//! plaza, arrival pads and sanctuaries, the stable yard and expansion plots.

use bevy::prelude::*;
use tbg_world_core::content::RegionDefinition;

use super::geometry::{inset, meters, rect};
use crate::game::landscape::Flat;

/// A structure without a footprint keeps this much level ground around its anchor.
const STRUCTURE_RADIUS_M: f32 = 3.0;
const ARRIVAL_RADIUS_M: f32 = 4.0;
/// Ponds keep a level wet margin before the shore may rise.
const SHORE_M: f32 = 2.0;

pub(super) fn flats(
    region: &RegionDefinition,
    water: &[Rect],
    plaza: Option<(Vec2, f32)>,
    plots: &[Rect],
) -> Vec<Flat> {
    let mut flats: Vec<Flat> = water
        .iter()
        .map(|pond| Flat::Area(inset(*pond, -SHORE_M)))
        .collect();
    for structure in region.structures() {
        flats.push(match structure.footprint() {
            Some(footprint) => Flat::Area(inset(rect(footprint), -1.0)),
            None => Flat::Disc {
                center: meters(structure.position()),
                radius: STRUCTURE_RADIUS_M * f32::from(structure.scale_pct()) * 0.01,
            },
        });
    }
    if let Some((center, radius)) = plaza {
        flats.push(Flat::Disc {
            center,
            radius: radius + 1.0,
        });
    }
    flats.extend(region.arrival_positions().into_iter().map(|at| Flat::Disc {
        center: meters(at),
        radius: ARRIVAL_RADIUS_M,
    }));
    flats.push(Flat::Disc {
        center: meters(region.default_spawn_position()),
        radius: ARRIVAL_RADIUS_M,
    });
    flats.extend(
        region
            .arrival_sanctuaries()
            .iter()
            .chain(region.stable().iter())
            .map(|area| Flat::Area(rect(*area))),
    );
    flats.extend(
        region
            .passages()
            .iter()
            .map(|p| Flat::Area(rect(p.trigger()))),
    );
    flats.extend(plots.iter().map(|plot| Flat::Area(*plot)));
    flats
}
