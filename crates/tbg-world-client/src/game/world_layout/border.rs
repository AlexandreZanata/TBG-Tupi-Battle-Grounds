//! The natural wall that closes a region's walkable bounds (ADR-0068 NEAR layer): its
//! composition follows the landscape profile's border, never crosses a passage's gap, and
//! always stands outside the bounds, where the decorative skirt begins to rise. Once laid, a
//! share of its members turn into the biome's accents (`wall_accents`).

use bevy::prelude::*;

use super::{
    Builder,
    flora::{Kind, place},
    geometry::{gates, rect_distance},
    wall_accents::{Laid, accents},
};
use crate::game::landscape::profile::Border;

const WALL_NEAR_M: f32 = 1.2;
const WALL_FAR_M: f32 = 15.5;
const GATE_GAP_M: f32 = 7.0;
/// Rock, snag and scrub wall members farther out than this cast no sun shadow: every caster is
/// culled and queued again for each shadow cascade, and out on the bank contact shading and
/// ambient occlusion already seat them. Frontier forest edges keep their tree shadows.
pub(super) const WALL_SHADOW_M: f32 = 6.0;

/// One member of a wall community: its share of the rolls, trunk radius and scale range.
type Member = (f32, Kind, f32, (f32, f32));

/// Arid dune margin: sandstone strata and boulders, dead snags in the washes, thorn scrub.
const DUNES: &[Member] = &[
    (0.37, Kind::Strata, 1.65, (1.25, 0.95)),
    (0.41, Kind::Rock, 1.10, (0.95, 0.85)),
    (0.03, Kind::Snag, 1.6, (0.8, 0.5)),
    (0.04, Kind::Thornbush, 1.4, (0.9, 0.45)),
    (0.04, Kind::Cycad, 1.0, (0.9, 0.35)),
    (0.11, Kind::Fossil, 1.40, (1.0, 0.45)),
];
/// Cold margin: snow-laden conifer stands between frost-split rock.
const GLACIER: &[Member] = &[
    (0.14, Kind::SnowConifer, 1.5, (0.9, 0.55)),
    (0.40, Kind::Rock, 1.15, (1.05, 0.90)),
    (0.34, Kind::Strata, 1.60, (1.30, 0.95)),
    (0.12, Kind::Fossil, 1.35, (0.95, 0.40)),
];
/// Volcanic margin: dark strata, burnt snags and thorn scrub on ash.
const BASALT: &[Member] = &[
    (0.40, Kind::Strata, 1.50, (1.20, 0.90)),
    (0.34, Kind::Rock, 1.05, (1.05, 0.95)),
    (0.07, Kind::BurntSnag, 1.8, (0.85, 0.55)),
    (0.03, Kind::BurntThornbush, 1.3, (0.9, 0.4)),
    (0.08, Kind::Log, 0.95, (0.95, 0.40)),
    (0.08, Kind::Fossil, 1.35, (0.95, 0.45)),
];
/// Outlaw badlands: broken rock, thorn thickets and dead wood around old diggings.
const RUINS: &[Member] = &[
    (0.40, Kind::Rock, 1.10, (1.0, 0.85)),
    (0.32, Kind::Strata, 1.55, (1.2, 0.9)),
    (0.06, Kind::Thornbush, 1.4, (0.9, 0.45)),
    (0.04, Kind::Snag, 1.6, (0.85, 0.5)),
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
    let forested = matches!(border, Border::Forest | Border::Escarpment);
    let density = if forested { 2.2 } else { 4.6 };
    let attempts = (perimeter * (WALL_FAR_M - WALL_NEAR_M) / density) as usize;
    let mut laid = Vec::new();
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
            let index = b.layout.placements.len();
            place(b, kind, at, scale);
            if b.layout.placements.len() > index {
                laid.push(Laid {
                    index,
                    kind,
                    at,
                    outside,
                });
            }
            if !forested
                && outside > WALL_SHADOW_M
                && let Some(placed) = b.layout.placements.last_mut()
            {
                placed.presentation.shadows = false;
            }
        }
    }
    accents(b, border, &laid, |at, outside| {
        gates
            .iter()
            .map(|gate| gate.distance(at) - GATE_GAP_M - outside * 0.5)
            .fold(f32::INFINITY, f32::min)
    });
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

/// Dense undergrowth closes the foreground, with irregular stands of taller trees behind it.
/// The bands overlap along groves so the edge reads as forest depth rather than an even row.
fn forest(b: &mut Builder<'_>, outside: f32, roll: f32, grove: f32) -> (Kind, f32, f32) {
    let canopy_edge = 5.0 + grove * 5.0;
    if outside > canopy_edge {
        if roll < 0.78 {
            (
                Kind::Tree,
                1.75,
                0.98 + b.random.unit() * 0.58 + grove * 0.30,
            )
        } else {
            (Kind::Shrub, 0.80, 1.35 + b.random.unit() * 0.75)
        }
    } else if roll < 0.26 + grove * 0.22 {
        (
            Kind::Tree,
            1.75,
            0.85 + b.random.unit() * 0.60 + grove * 0.30,
        )
    } else if roll < 0.62 {
        (Kind::TreeFern, 0.82, 1.30 + b.random.unit() * 1.08)
    } else if roll < 0.91 {
        (Kind::Shrub, 0.78, 1.32 + b.random.unit() * 0.72)
    } else {
        (Kind::Rock, 0.90, 0.82 + b.random.unit() * 0.85)
    }
}
