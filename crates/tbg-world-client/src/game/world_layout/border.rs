//! The natural wall that closes a region's walkable bounds (ADR-0068 NEAR layer): its
//! composition follows the landscape profile's border, never crosses a passage's gap, and
//! always stands outside the bounds, where the decorative skirt begins to rise.

use bevy::prelude::*;

use super::{
    Builder,
    flora::{Kind, place},
    geometry::{gates, rect_distance},
};
use crate::game::landscape::profile::Border;

const WALL_NEAR_M: f32 = 1.2;
const WALL_FAR_M: f32 = 15.5;
const GATE_GAP_M: f32 = 7.0;

/// One member of a wall community: its share of the rolls, trunk radius and scale range.
type Member = (f32, Kind, f32, (f32, f32));

/// Arid dune margin: sandstone strata and boulders, dead snags in the washes, thorn scrub.
const DUNES: &[Member] = &[
    (0.33, Kind::Strata, 1.65, (1.25, 0.95)),
    (0.37, Kind::Rock, 1.10, (0.95, 0.85)),
    (0.06, Kind::Snag, 1.6, (0.75, 0.5)),
    (0.08, Kind::Thornbush, 1.4, (0.8, 0.45)),
    (0.07, Kind::Cycad, 1.0, (0.85, 0.35)),
    (0.09, Kind::Fossil, 1.40, (1.0, 0.45)),
];
/// Cold margin: snow-laden conifer stands between frost-split rock.
const GLACIER: &[Member] = &[
    (0.26, Kind::SnowConifer, 1.5, (0.8, 0.55)),
    (0.34, Kind::Rock, 1.15, (1.05, 0.90)),
    (0.30, Kind::Strata, 1.60, (1.30, 0.95)),
    (0.10, Kind::Fossil, 1.35, (0.95, 0.40)),
];
/// Volcanic margin: dark strata, burnt snags and thorn scrub on ash.
const BASALT: &[Member] = &[
    (0.38, Kind::Strata, 1.50, (1.20, 0.90)),
    (0.30, Kind::Rock, 1.05, (1.05, 0.95)),
    (0.12, Kind::BurntSnag, 1.8, (0.75, 0.55)),
    (0.06, Kind::BurntThornbush, 1.3, (0.8, 0.4)),
    (0.07, Kind::Log, 0.95, (0.95, 0.40)),
    (0.07, Kind::Fossil, 1.35, (0.95, 0.45)),
];
/// Outlaw badlands: broken rock, thorn thickets and dead wood around old diggings.
const RUINS: &[Member] = &[
    (0.36, Kind::Rock, 1.10, (1.0, 0.85)),
    (0.28, Kind::Strata, 1.55, (1.2, 0.9)),
    (0.11, Kind::Thornbush, 1.4, (0.8, 0.45)),
    (0.07, Kind::Snag, 1.6, (0.75, 0.5)),
    (0.08, Kind::Log, 0.95, (0.95, 0.40)),
    (0.10, Kind::Fossil, 1.35, (0.95, 0.45)),
];

pub(super) fn wall(b: &mut Builder<'_>) {
    let border = b.layout.landscape.near.border;
    let gates = gates(b.region, b.layout.bounds);
    let outer = Rect::from_corners(
        b.layout.bounds.min - WALL_FAR_M,
        b.layout.bounds.max + WALL_FAR_M,
    );
    let perimeter = 2.0 * (b.layout.bounds.width() + b.layout.bounds.height());
    let density = if matches!(border, Border::Forest | Border::Escarpment) {
        2.2
    } else {
        4.6
    };
    let attempts = (perimeter * (WALL_FAR_M - WALL_NEAR_M) / density) as usize;
    for _ in 0..attempts {
        let at = b.random.within(outer);
        let outside = rect_distance(b.layout.bounds, at);
        if !(WALL_NEAR_M..=WALL_FAR_M).contains(&outside)
            || gates
                .iter()
                .any(|gate| gate.distance(at) < GATE_GAP_M + outside * 0.5)
        {
            continue;
        }
        let roll = b.random.unit();
        let grove = crate::scenery::ground::fractal(at * 0.057);
        let (kind, radius, scale) = match border {
            Border::Forest | Border::Escarpment => forest(b, outside, roll, grove),
            Border::Dunes => member(b, DUNES, roll),
            Border::Glacier => member(b, GLACIER, roll),
            Border::Basalt => member(b, BASALT, roll),
            Border::Ruins => member(b, RUINS, roll),
        };
        if b.solid_points
            .iter()
            .all(|(point, other)| point.distance(at) >= radius + other)
        {
            b.solid_points.push((at, radius));
            place(b, kind, at, scale);
        }
    }
}

fn member(b: &mut Builder<'_>, community: &[Member], roll: f32) -> (Kind, f32, f32) {
    let mut left = roll;
    let last = community[community.len() - 1];
    let &(_, kind, radius, (base, spread)) = community
        .iter()
        .find(|(share, ..)| {
            left -= share;
            left < 0.0
        })
        .unwrap_or(&last);
    (kind, radius, base + b.random.unit() * spread)
}

/// The Frontier forest edge: tall trees behind tree ferns, shrubs and boulders.
fn forest(b: &mut Builder<'_>, outside: f32, roll: f32, grove: f32) -> (Kind, f32, f32) {
    if outside > 8.5 {
        if roll < 0.72 {
            (
                Kind::Tree,
                1.75,
                0.85 + b.random.unit() * 0.65 + grove * 0.30,
            )
        } else {
            (Kind::Shrub, 0.80, 1.35 + b.random.unit() * 0.75)
        }
    } else if roll < 0.34 + grove * 0.28 {
        (
            Kind::Tree,
            1.75,
            0.78 + b.random.unit() * 0.62 + grove * 0.30,
        )
    } else if roll < 0.64 {
        (Kind::TreeFern, 0.78, 1.05 + b.random.unit() * 1.25)
    } else if roll < 0.90 {
        (Kind::Shrub, 0.72, 1.10 + b.random.unit() * 0.65)
    } else {
        (Kind::Rock, 0.85, 0.82 + b.random.unit() * 0.85)
    }
}
