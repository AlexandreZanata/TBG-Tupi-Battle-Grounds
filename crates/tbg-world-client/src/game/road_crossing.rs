//! Translate presentation and prediction between the local frames of authored road seams.

use bevy::prelude::Vec3;
use tbg_world_core::{Position, RegionId, content::Catalog};

pub(super) fn offset(catalog: &Catalog, from: RegionId, to: RegionId) -> Option<Position> {
    let source = catalog.region_by_id(from)?;
    let destination = catalog.region_by_id(to)?;
    let road = source.passages().iter().find(|passage| {
        !passage.is_portal() && passage.destination_region() == destination.key()
    })?;
    source.road_seam_goal(road)?;
    let a = source.world_origin();
    let b = destination.world_origin();
    Some(Position::new(a.x_cm - b.x_cm, a.z_cm - b.z_cm))
}

pub(super) fn presentation_offset(
    catalog: &Catalog,
    arrival: Option<super::Arrival>,
    from: Option<RegionId>,
    to: Option<RegionId>,
) -> Option<Vec3> {
    let arrival = arrival.filter(|arrival| {
        arrival.after_pending && arrival.from == from && Some(arrival.to) == to
    })?;
    let shift = offset(catalog, from?, arrival.to)?;
    Some(Vec3::new(shift.x_cm as f32, 0.0, shift.z_cm as f32) * 0.01)
}
