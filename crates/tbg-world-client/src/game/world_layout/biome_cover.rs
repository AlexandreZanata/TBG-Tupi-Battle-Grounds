//! Walk-through plant communities of the non-Frontier biomes (ADR-0068 NEAR layer): tussock
//! and scrub drifts in the open, plants gathered in the lee of rock outcrops and at the foot of
//! the border, and taller sheltered plants on the outcrops themselves. Placement follows
//! micro-habitats and noise patches, never a uniform scatter, and keeps every road, pad,
//! plaza, plot, building and pond clear. Nothing here changes what the authority knows.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{
    Builder,
    flora::{Kind, place, place_ranged},
    geometry::{PATH_HALF_WIDTH_M, inset, rect_distance},
};
use crate::{game::landscape::profile::Cover, scenery::ground::fractal};

/// A walk-through member: kind, share of the patch and scale range. Single-level tussocks
/// carry the drifts; the multi-level, two-material plants (ephedra, heath, horsetails) are
/// accents, since each of their placements costs six mesh entities every frame.
type Member = (Kind, f32, (f32, f32));

struct Community {
    plants: &'static [Member],
    /// Plants per square metre inside a patch.
    density: f32,
    /// Patch noise above which open ground carries a drift.
    drift: f32,
    /// Taller plants standing on rock outcrops (they cast shadows).
    sheltered: &'static [Kind],
}

const OASIS: Community = Community {
    plants: &[
        (Kind::DryTussock, 0.85, (0.8, 1.3)),
        (Kind::Ephedra, 0.05, (0.8, 1.3)),
        (Kind::ClubMoss, 0.10, (0.8, 1.2)),
    ],
    density: 0.16,
    drift: 0.6,
    sheltered: &[Kind::Thornbush, Kind::Snag],
};
const TUNDRA: Community = Community {
    plants: &[
        (Kind::FrostTussock, 0.83, (0.85, 1.4)),
        (Kind::Frostheath, 0.07, (0.9, 1.5)),
        (Kind::ClubMoss, 0.10, (0.8, 1.2)),
    ],
    density: 0.17,
    drift: 0.55,
    sheltered: &[Kind::SnowConifer],
};
const ASHLAND: Community = Community {
    plants: &[
        (Kind::AshTussock, 0.83, (0.8, 1.3)),
        (Kind::Horsetail, 0.07, (0.9, 1.3)),
        (Kind::ClubMoss, 0.10, (0.8, 1.1)),
    ],
    density: 0.14,
    drift: 0.6,
    sheltered: &[Kind::BurntSnag, Kind::BurntThornbush],
};
const BADLAND: Community = Community {
    plants: &[
        (Kind::DryTussock, 0.60, (0.85, 1.35)),
        (Kind::AshTussock, 0.35, (0.85, 1.25)),
        (Kind::Ephedra, 0.05, (0.8, 1.3)),
    ],
    density: 0.13,
    drift: 0.57,
    sheltered: &[Kind::Thornbush, Kind::Snag],
};

/// Grid spacing of candidate drift centres in the open.
const DRIFT_GRID_M: f32 = 8.0;
/// Walk-through cover keeps this far from a road's centre line.
const ROAD_CLEAR_M: f32 = PATH_HALF_WIDTH_M * 1.25;

pub(super) fn dress(b: &mut Builder<'_>) {
    let community = match b.layout.landscape.near.cover {
        Cover::Frontier => return,
        Cover::Oasis => &OASIS,
        Cover::Tundra => &TUNDRA,
        Cover::Ashland => &ASHLAND,
        Cover::Badland => &BADLAND,
    };
    let bounds = b.layout.bounds;
    let salt = Vec2::new(17.3, -41.9);
    let mut patches: Vec<(Vec2, f32)> = Vec::new();
    // Drifts on open ground where the patch noise is high.
    let cells = (bounds.size() / DRIFT_GRID_M).ceil().as_uvec2();
    for z in 0..cells.y {
        for x in 0..cells.x {
            let jitter = Vec2::new(b.random.unit(), b.random.unit());
            let at = bounds.min + (Vec2::new(x as f32, z as f32) + jitter) * DRIFT_GRID_M;
            if fractal(at * 0.045 + salt) > community.drift {
                patches.push((at, 2.5 + b.random.unit() * 3.0));
            }
        }
    }
    // The lee of every rock outcrop.
    for solid in b.layout.solids.clone() {
        let reach = solid.half_size().max_element() + 2.5;
        patches.push((solid.center(), reach));
    }
    // The foot of the border, in noisy clumps.
    let perimeter = 2.0 * (bounds.width() + bounds.height());
    for _ in 0..(perimeter / 7.0) as usize {
        let (t, side) = (b.random.unit(), b.random.pick() % 4);
        let edge = inset(bounds, 1.5 + b.random.unit() * 3.5);
        let foot = match side {
            0 => Vec2::new(edge.min.x + t * edge.width(), edge.min.y),
            1 => Vec2::new(edge.min.x + t * edge.width(), edge.max.y),
            2 => Vec2::new(edge.min.x, edge.min.y + t * edge.height()),
            _ => Vec2::new(edge.max.x, edge.min.y + t * edge.height()),
        };
        if fractal(foot * 0.06 - salt) > community.drift - 0.12 {
            patches.push((foot, 2.0 + b.random.unit() * 2.0));
        }
    }
    for (center, radius) in patches {
        seed_patch(b, community, center, radius);
    }
    shelter(b, community);
    super::outskirts::dress(b);
}

fn seed_patch(b: &mut Builder<'_>, community: &Community, center: Vec2, radius: f32) {
    let attempts = (TAU * 0.5 * radius * radius * community.density) as usize;
    for _ in 0..attempts.max(2) {
        // Denser at the heart of the patch, thinning to its edge.
        let at = center + Vec2::from_angle(b.random.unit() * TAU) * b.random.unit() * radius;
        let roll = b.random.unit();
        let mut left = roll;
        let last = community.plants[community.plants.len() - 1];
        let &(kind, _, (lo, hi)) = community
            .plants
            .iter()
            .find(|(_, share, _)| {
                left -= share;
                left < 0.0
            })
            .unwrap_or(&last);
        if may_grow(b, at) {
            b.cover_points.push(at);
            let scale = lo + b.random.unit() * (hi - lo);
            place(b, kind, at, scale);
        }
    }
}

/// Walk-through cover keeps every gameplay space readable and never crowds itself.
fn may_grow(b: &Builder<'_>, at: Vec2) -> bool {
    let layout = &b.layout;
    let blocked = layout
        .solids
        .iter()
        .chain(&layout.pads)
        .chain(&layout.expansion_plots)
        .chain(&layout.buildings)
        .chain(&layout.enclosures)
        .any(|area| inset(*area, -0.3).contains(at))
        || layout
            .water
            .iter()
            .any(|pond| inset(*pond, -0.6).contains(at));
    inset(layout.bounds, 0.5).contains(at)
        && !blocked
        && layout.path_distance(at) > ROAD_CLEAR_M
        && !layout
            .plaza
            .is_some_and(|(plaza, reach)| plaza.distance(at) < reach + 1.0)
        && !b
            .cover_points
            .iter()
            .any(|other| other.distance_squared(at) < 0.36)
}

/// One taller plant on each rock outcrop, clear of the rocks already there; never on a
/// building, wall or other architecture.
fn shelter(b: &mut Builder<'_>, community: &Community) {
    if community.sheltered.is_empty() {
        return;
    }
    for solid in super::terrain_features::natural_obstacles(b) {
        let core = inset(solid, 0.6);
        if core.width() <= 0.0
            || core.height() <= 0.0
            || rect_distance(b.layout.bounds, core.center()) > 0.0
        {
            continue;
        }
        let mut planted = 0;
        for _ in 0..8 {
            if planted == 1 {
                break;
            }
            let at = b.random.within(core);
            if b.solid_points
                .iter()
                .any(|(point, reach)| point.distance(at) < reach + 0.6)
            {
                continue;
            }
            let pick = (b.random.pick() % community.sheltered.len() as u64) as usize;
            b.solid_points.push((at, 1.0));
            place_ranged(b, community.sheltered[pick], at, (0.75, 0.35));
            planted += 1;
        }
    }
}
