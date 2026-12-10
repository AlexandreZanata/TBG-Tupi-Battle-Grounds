//! Validate and expose the shared walkable edges of the Explorer City roads.

use super::{PassageDefinition, RegionDefinition};
use crate::content::geometry::Area;
use crate::{Direction, MoveProfile, Position};

/// Clearance of the physical city gates, measured on both sides of the shared edge.
const HALF_OPENING_CM: i64 = 650;

#[derive(Clone, Copy, Debug)]
pub(in crate::content) struct RoadSeam {
    passage: usize,
    goal: Position,
    min_z: i32,
    max_z: i32,
    outward: i32,
    max_extent: i32,
    admission_extent: i32,
}

impl RoadSeam {
    fn fits(self, from: Position, to: Position, extent: i32) -> bool {
        // Placement validation at checkpoint and login uses the starter footprint.
        let extent = extent.max(self.admission_extent);
        extent <= self.max_extent
            && i64::from(from.z_cm.min(to.z_cm)) - i64::from(extent) >= i64::from(self.min_z)
            && i64::from(from.z_cm.max(to.z_cm)) + i64::from(extent) <= i64::from(self.max_z)
    }

    fn at_edge(self, at: Position, extent: i32) -> bool {
        at.x_cm == self.goal.x_cm && self.fits(at, at, extent)
    }
}

impl RegionDefinition {
    fn road_seam(&self, passage: &PassageDefinition) -> Option<RoadSeam> {
        self.road_seams
            .iter()
            .copied()
            .find(|seam| self.passages()[seam.passage].key() == passage.key())
    }

    /// The local centre of the shared boundary for a continuous road crossing.
    pub fn road_seam_goal(&self, passage: &PassageDefinition) -> Option<Position> {
        self.road_seam(passage).map(|seam| seam.goal)
    }

    pub(crate) fn at_passage(
        &self,
        passage: &PassageDefinition,
        at: Position,
        extent: i32,
    ) -> bool {
        self.road_seam(passage).map_or_else(
            || passage.trigger().contains(at),
            |seam| seam.at_edge(at, extent),
        )
    }

    pub(crate) fn outbound_road_at(
        &self,
        at: Position,
        profile: MoveProfile,
        direction: Direction,
    ) -> Option<usize> {
        self.road_seams
            .iter()
            .find(|seam| {
                seam.at_edge(at, profile.half_extent_cm())
                    && crate::movement::movement_offsets(profile, direction)
                        .0
                        .signum()
                        == seam.outward
            })
            .map(|seam| seam.passage)
    }

    pub(crate) fn clamp_road_step(&self, at: Position, dx: i32, extent: i32) -> i32 {
        self.road_seams
            .iter()
            .filter(|seam| dx.signum() == seam.outward && seam.fits(at, at, extent))
            .find_map(|seam| {
                let remaining = seam.goal.x_cm.checked_sub(at.x_cm)?;
                (i32::signum(remaining) == seam.outward || remaining == 0)
                    .then_some(remaining)
                    .filter(|remaining| remaining.unsigned_abs() < dx.unsigned_abs())
            })
            .unwrap_or(dx)
    }

    pub(super) fn overlaps_road_edge(&self, from: Position, to: Position, extent: i32) -> bool {
        let bounds = self.bounds();
        bounds.contains(from)
            && bounds.contains(to)
            && self.road_seams.iter().any(|seam| {
                let low = i64::from(from.x_cm.min(to.x_cm)) - i64::from(extent);
                let high = i64::from(from.x_cm.max(to.x_cm)) + i64::from(extent);
                let lo = i64::from(bounds.min().x_cm);
                let hi = i64::from(bounds.max().x_cm);
                let overlaps_open_side = if seam.outward == 1 {
                    low >= lo && high > hi
                } else {
                    high <= hi && low < lo
                };
                overlaps_open_side && seam.fits(from, to, extent)
            })
    }

    pub(super) fn near_road_edge(&self, at: Position) -> bool {
        self.road_seams.iter().any(|seam| {
            at.x_cm.abs_diff(seam.goal.x_cm) <= seam.max_extent as u32 && seam.fits(at, at, 0)
        })
    }
}

/// Expose the City routes only when both authored sides share a clear world-space edge.
/// Historical catalogs with disjoint local origins retain their original passage behavior.
pub(in crate::content) fn bind_explorer_roads(
    regions: &mut [RegionDefinition],
    extent: i32,
    admission_extent: i32,
) {
    let Some(city) = regions.iter().position(|r| r.key() == "capital") else {
        return;
    };
    for (neighbor, city_direction) in [("outer-forest", 1), ("beginners-city", -1)] {
        let Some(other) = regions.iter().position(|r| r.key() == neighbor) else {
            continue;
        };
        if let Some((source, destination)) = pair(
            &regions[city],
            &regions[other],
            city_direction,
            extent,
            admission_extent,
        ) {
            regions[city].road_seams.push(source);
            regions[other].road_seams.push(destination);
        }
    }
}

fn pair(
    city: &RegionDefinition,
    other: &RegionDefinition,
    city_direction: i32,
    extent: i32,
    admission_extent: i32,
) -> Option<(RoadSeam, RoadSeam)> {
    let exit = |region: &RegionDefinition, destination: &str| {
        region
            .passages()
            .iter()
            .position(|p| !p.is_portal() && p.destination_region() == destination)
    };
    let source_index = exit(city, other.key())?;
    let dest_index = exit(other, city.key())?;
    let source_edge = edge_x(city, city_direction);
    let dest_edge = edge_x(other, -city_direction);
    if i64::from(source_edge) + i64::from(city.world_origin().x_cm)
        != i64::from(dest_edge) + i64::from(other.world_origin().x_cm)
    {
        return None;
    }

    let center_z = |region: &RegionDefinition, index: usize| {
        i64::from(region.passages()[index].trigger().center().z_cm)
            + i64::from(region.world_origin().z_cm)
    };
    let center = center_z(city, source_index);
    if center != center_z(other, dest_index) || i64::from(extent) > HALF_OPENING_CM {
        return None;
    }
    let min_z = center - HALF_OPENING_CM;
    let max_z = center + HALF_OPENING_CM;
    let lane = (min_z, max_z);
    let source = side(
        city,
        source_index,
        city_direction,
        lane,
        extent,
        admission_extent,
    )?;
    let dest = side(
        other,
        dest_index,
        -city_direction,
        lane,
        extent,
        admission_extent,
    )?;
    Some((source, dest))
}

fn edge_x(region: &RegionDefinition, outward: i32) -> i32 {
    if outward == 1 {
        region.bounds().max().x_cm
    } else {
        region.bounds().min().x_cm
    }
}

fn side(
    region: &RegionDefinition,
    passage: usize,
    outward: i32,
    (min_z, max_z): (i64, i64),
    extent: i32,
    admission_extent: i32,
) -> Option<RoadSeam> {
    let x = edge_x(region, outward);
    let inner_x = x.checked_sub(outward * extent)?;
    let origin_z = i64::from(region.world_origin().z_cm);
    let min_z = i32::try_from(min_z - origin_z).ok()?;
    let max_z = i32::try_from(max_z - origin_z).ok()?;
    let lane = Area::swept(Position::new(x, min_z), Position::new(inner_x, max_z), 0);
    (region.bounds().wide().contains(lane) && region.source.clear_of_obstacles(lane)).then_some(
        RoadSeam {
            passage,
            goal: Position::new(x, min_z.midpoint(max_z)),
            min_z,
            max_z,
            outward,
            max_extent: extent,
            admission_extent,
        },
    )
}
