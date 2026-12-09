//! Biome accents on the natural wall (ADR-0068 §7, Seamless Botany): once the wall stands, a
//! share of its members turn into the region's characteristic rocks, palms, conifers and
//! deadfall wherever the wider footprint is clear, wholly outside the bounds and off every
//! passage. A swap keeps the member's spot and rotation and draws no random numbers, so all
//! dressing laid after the wall is unchanged, and a large rock takes the boulders it would
//! bury with it: variety by substitution, with a flat entity census.

use std::collections::HashSet;

use bevy::prelude::*;

use super::{
    Builder,
    flora::{Kind, swap},
};
use crate::game::landscape::profile::Border;

/// A wall member as laid: its placement index, kind, spot and distance outside the bounds.
pub(super) struct Laid {
    pub(super) index: usize,
    pub(super) kind: Kind,
    pub(super) at: Vec2,
    pub(super) outside: f32,
}

/// A share of the members of one kind that turn into another.
type Accent = (Kind, Kind, f32);

/// Dunes: dead snags and thorn scrub give way to hoodoos, cycads to fan palms, and the odd
/// sandstone ledge rises into a mesa.
const DUNES: &[Accent] = &[
    (Kind::Snag, Kind::Hoodoo, 0.75),
    (Kind::Cycad, Kind::FanPalm, 0.5),
    (Kind::Thornbush, Kind::Cycad, 0.3),
    (Kind::Thornbush, Kind::Hoodoo, 0.25),
    (Kind::Strata, Kind::Mesa, 0.06),
];
/// Glacier: some conifers have fallen, others are boulders under snow.
const GLACIER: &[Accent] = &[
    (Kind::SnowConifer, Kind::FrozenDeadfall, 0.2),
    (Kind::SnowConifer, Kind::Snowcap, 0.3),
    (Kind::Rock, Kind::Snowcap, 0.04),
];
/// Basalt: burnt snags fall or are basalt outcrops, logs are cinder, thorn scrub burnt out.
const BASALT: &[Accent] = &[
    (Kind::BurntSnag, Kind::AshDeadfall, 0.3),
    (Kind::BurntSnag, Kind::BasaltRock, 0.45),
    (Kind::BurntThornbush, Kind::Cinder, 0.75),
    (Kind::Log, Kind::Cinder, 0.45),
    (Kind::Strata, Kind::BasaltRock, 0.03),
];
/// Outlaw badlands: hoodoos, fan palms, cycads, basalt and cinder among the diggings.
const RUINS: &[Accent] = &[
    (Kind::Snag, Kind::Hoodoo, 0.35),
    (Kind::Snag, Kind::FanPalm, 0.25),
    (Kind::Thornbush, Kind::Cycad, 0.3),
    (Kind::Thornbush, Kind::BasaltRock, 0.15),
    (Kind::Log, Kind::AshDeadfall, 0.3),
    (Kind::Log, Kind::Cinder, 0.3),
    (Kind::Rock, Kind::Cinder, 0.1),
    (Kind::Strata, Kind::Hoodoo, 0.06),
    (Kind::Strata, Kind::Mesa, 0.03),
    (Kind::Strata, Kind::BasaltRock, 0.04),
];
/// Frontier forest edge: the odd conifer among the broadleaf trees, deadfall in the scrub.
const FOREST: &[Accent] = &[
    (Kind::Tree, Kind::ForestConifer, 0.12),
    (Kind::Shrub, Kind::Deadfall, 0.2),
];

/// An accent's spacing reach, model extent at its largest scale, scale base and spread (a zero
/// base keeps the member's scale) and the radius inside which it buries boulders.
fn footprint(kind: Kind) -> (f32, f32, (f32, f32), f32) {
    match kind {
        Kind::Mesa => (4.0, 4.6, (0.6, 0.2), 3.0),
        Kind::Hoodoo => (2.0, 2.2, (0.7, 0.2), 1.9),
        Kind::BasaltRock => (2.4, 2.9, (0.65, 0.2), 2.1),
        Kind::Snowcap => (1.6, 2.0, (1.1, 0.25), 0.0),
        Kind::Cinder => (1.0, 1.2, (1.0, 0.45), 0.0),
        Kind::FanPalm => (2.4, 3.0, (0.7, 0.2), 0.0),
        Kind::Cycad => (1.3, 1.9, (0.85, 0.3), 0.0),
        Kind::Deadfall => (2.4, 4.0, (0.7, 0.15), 0.0),
        Kind::FrozenDeadfall => (2.2, 3.3, (0.7, 0.12), 0.0),
        Kind::AshDeadfall => (2.6, 3.4, (0.7, 0.15), 0.0),
        _ => (1.75, 0.0, (0.0, 0.0), 0.0),
    }
}

/// The radius inside which a rock of `kind` buries the boulders around it.
pub(super) fn buries(kind: Kind) -> f32 {
    footprint(kind).3
}

/// Turn a share of the laid wall into the biome's accents. `room` gives how far a spot (at a
/// distance outside the bounds) stands clear of every passage gap.
pub(super) fn accents(
    b: &mut Builder<'_>,
    border: Border,
    laid: &[Laid],
    room: impl Fn(Vec2, f32) -> f32,
) {
    let table = match border {
        Border::Forest | Border::Escarpment => FOREST,
        Border::Dunes => DUNES,
        Border::Glacier => GLACIER,
        Border::Basalt => BASALT,
        Border::Ruins => RUINS,
    };
    // Boulders and ledges may lie at the foot of a larger rock as talus.
    let rubble: HashSet<u64> = laid
        .iter()
        .filter(|member| rocky(member.kind))
        .map(|member| spot(member.at))
        .collect();
    let mut grown: Vec<(Vec2, f32)> = Vec::new();
    let mut gone = vec![false; laid.len()];
    for (n, member) in laid.iter().enumerate() {
        if gone[n] {
            continue;
        }
        let hash = mix(spot(member.at));
        let mut left = unit(hash);
        let Some(&(_, to, _)) = table.iter().find(|&&(from, _, share)| {
            if from != member.kind {
                return false;
            }
            left -= share;
            left < 0.0
        }) else {
            continue;
        };
        let (reach, extent, (base, spread), bury) = footprint(to);
        let talus = bury > 0.0;
        if member.outside < extent + 0.3 || room(member.at, member.outside) < extent {
            continue;
        }
        let buried: Vec<usize> = (0..laid.len())
            .filter(|&m| {
                m != n
                    && !gone[m]
                    && rocky(laid[m].kind)
                    && laid[m].at.distance(member.at) < bury
                    && !grown.iter().any(|&(at, _)| at == laid[m].at)
            })
            .collect();
        let clear = b.solid_points.iter().all(|&(point, radius)| {
            point == member.at
                || point.distance(member.at) >= reach + radius * 0.5
                || (talus && rubble.contains(&spot(point)))
                || buried.iter().any(|&m| laid[m].at == point)
        }) && grown
            .iter()
            .all(|&(point, other)| point.distance(member.at) >= reach + other);
        if !clear {
            continue;
        }
        let pick = mix(hash);
        let scale = if base > 0.0 {
            base + unit(pick) * spread
        } else {
            b.layout.placements[member.index].transform.scale.x
        };
        swap(b, member.index, to, scale, mix(pick));
        grown.push((member.at, reach));
        for m in buried {
            gone[m] = true;
        }
    }
    let mut dropped: Vec<usize> = (0..laid.len())
        .filter(|&m| gone[m])
        .map(|m| laid[m].index)
        .collect();
    dropped.sort_unstable();
    let mut index = 0;
    b.layout.placements.retain(|_| {
        let keep = dropped.binary_search(&index).is_err();
        index += 1;
        keep
    });
}

fn rocky(kind: Kind) -> bool {
    matches!(kind, Kind::Rock | Kind::Strata | Kind::Fossil)
}

/// A platform-independent key of a spot's exact coordinates.
fn spot(at: Vec2) -> u64 {
    (u64::from(at.x.to_bits()) << 32) | u64::from(at.y.to_bits())
}

/// SplitMix64 finaliser.
fn mix(value: u64) -> u64 {
    let mut z = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn unit(bits: u64) -> f32 {
    (bits >> 40) as f32 / (1_u64 << 24) as f32
}
