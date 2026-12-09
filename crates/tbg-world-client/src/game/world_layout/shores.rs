//! Organic pond shores by biome (ADR-0068 NEAR layer): a Frontier marsh, a desert oasis, a
//! frozen tarn or an ash-rimmed crater pool. Every plant stands on the bank ring or in the
//! shallows of the drawn pond, inside the water footprint the authority already blocks.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::Builder;
use super::flora::{Kind, place, place_ranged};
use super::geometry::pond_rim_offset;
use crate::game::landscape::profile::Shore;

/// The plants of one non-marsh shore.
struct Bank {
    /// Bank ring: the first kind takes this share, the second the rest.
    ring: (Kind, f32, Kind),
    /// Share of ring steps left bare.
    bare: f32,
    rock_scale: (f32, f32),
    /// Low plants just above the waterline.
    edge: Option<Kind>,
    /// Plants standing in the shallows.
    shallows: Option<Kind>,
    /// Taller plants on the dry corners of the water footprint, outside the drawn pond, taken
    /// in turn.
    corners: &'static [Kind],
}

const OASIS: Bank = Bank {
    ring: (Kind::Horsetail, 0.6, Kind::DryTussock),
    bare: 0.3,
    rock_scale: (0.38, 0.40),
    edge: Some(Kind::AridFern),
    shallows: Some(Kind::WaterFlower),
    corners: &[Kind::FanPalm, Kind::Cycad],
};
const FROZEN: Bank = Bank {
    ring: (Kind::FrostTussock, 0.7, Kind::Frostheath),
    bare: 0.45,
    rock_scale: (0.45, 0.50),
    edge: Some(Kind::ClubMoss),
    shallows: None,
    corners: &[Kind::SnowConifer],
};
const ASH: Bank = Bank {
    ring: (Kind::Horsetail, 0.35, Kind::AshTussock),
    bare: 0.4,
    rock_scale: (0.42, 0.46),
    edge: None,
    shallows: None,
    corners: &[Kind::BurntSnag],
};

pub(super) fn shores(b: &mut Builder<'_>) {
    match b.layout.landscape.near.shore {
        Shore::Marsh => marsh(b),
        Shore::Oasis => bank(b, &OASIS),
        Shore::Frozen => bank(b, &FROZEN),
        Shore::Ash => bank(b, &ASH),
    }
}

fn bank(b: &mut Builder<'_>, style: &Bank) {
    for water in b.layout.water.clone() {
        let center = water.center();
        let rx = (water.width() * 0.5 - 0.16).max(0.4);
        let rz = (water.height() * 0.5 - 0.16).max(0.4);
        let rim = |angle: f32| pond_rim_offset(center, rx, rz, angle);
        let perimeter = std::f32::consts::PI * (rx + rz);
        let steps = (perimeter / 0.8).round().max(10.0) as usize;
        for step in 0..steps {
            if b.random.unit() < style.bare {
                continue;
            }
            let angle = TAU * (step as f32 + (b.random.unit() - 0.5) * 0.6) / steps as f32;
            let at = center + rim(angle) * (0.95 + b.random.unit() * 0.08);
            let (first, share, second) = style.ring;
            let kind = if b.random.unit() < share {
                first
            } else {
                second
            };
            if water.contains(at) {
                place_ranged(b, kind, at, (0.85, 0.4));
            }
        }
        let rocks = (perimeter / 2.8).round().max(5.0);
        for step in 0..rocks as usize {
            let angle = TAU * (step as f32 + b.random.unit() * 0.65) / rocks;
            let at = center + rim(angle) * (0.92 + b.random.unit() * 0.06);
            let (base, spread) = style.rock_scale;
            if b.random.unit() > 0.25 && water.contains(at) {
                place_ranged(b, Kind::Rock, at, (base, spread));
            }
        }
        if let Some(kind) = style.edge {
            let count = (perimeter / 3.2).round().max(4.0);
            for step in 0..count as usize {
                let angle = TAU * (step as f32 + b.random.unit() * 0.8) / count;
                let at = center + rim(angle) * 1.02;
                if water.contains(at) {
                    place_ranged(b, kind, at, (0.7, 0.35));
                }
            }
        }
        if let Some(kind) = style.shallows {
            for _ in 0..((rx * rz) / 3.0).round().clamp(2.0, 7.0) as usize {
                let at = center + rim(b.random.unit() * TAU) * (0.55 + b.random.unit() * 0.3);
                place_ranged(b, kind, at, (0.8, 0.35));
            }
        }
        for (turn, corner) in [
            Vec2::ONE,
            Vec2::new(1.0, -1.0),
            Vec2::NEG_ONE,
            Vec2::new(-1.0, 1.0),
        ]
        .into_iter()
        .enumerate()
        {
            if style.corners.is_empty() || b.random.unit() < 0.35 {
                continue;
            }
            let kind = style.corners[turn % style.corners.len()];
            let at = center + corner * Vec2::new(rx, rz) * 0.93;
            place_ranged(b, kind, at, (0.8, 0.3));
        }
    }
}

/// Frontier marsh: reeds, cattails, mossy boulders, ferns on the curved bank plus lily pads.
fn marsh(b: &mut Builder<'_>) {
    for water in b.layout.water.clone() {
        let center = water.center();
        let rx = (water.width() * 0.5 - 0.16).max(0.4);
        let rz = (water.height() * 0.5 - 0.16).max(0.4);
        let perimeter = std::f32::consts::PI * (rx + rz);
        let reed_steps = (perimeter / 0.72).round().max(10.0) as usize;
        for step in 0..reed_steps {
            if b.random.unit() < 0.24 {
                continue;
            }
            let angle = TAU * (step as f32 + (b.random.unit() - 0.5) * 0.55) / reed_steps as f32;
            let pos =
                center + pond_rim_offset(center, rx, rz, angle) * (0.94 + b.random.unit() * 0.09);
            if water.contains(pos) {
                let kind = if b.random.unit() < 0.65 {
                    Kind::Reed
                } else {
                    Kind::Grass
                };
                let scale = if kind == Kind::Reed {
                    0.85 + b.random.unit() * 0.45
                } else {
                    1.15 + b.random.unit() * 0.55
                };
                place(b, kind, pos, scale);
            }
        }
        let rock_steps = (perimeter / 2.6).round().max(5.0) as usize;
        for step in 0..rock_steps {
            if b.random.unit() < 0.22 {
                continue;
            }
            let angle = TAU * (step as f32 + b.random.unit() * 0.65) / rock_steps as f32;
            let pos =
                center + pond_rim_offset(center, rx, rz, angle) * (0.92 + b.random.unit() * 0.06);
            if water.contains(pos) {
                let s = 0.34 + b.random.unit() * 0.34;
                place(b, Kind::Rock, pos, s);
            }
        }
        let fern_steps = (perimeter / 3.0).round().max(4.0) as usize;
        for step in 0..fern_steps {
            let angle = TAU * (step as f32 + b.random.unit() * 0.8) / fern_steps as f32;
            let pos = center + pond_rim_offset(center, rx, rz, angle) * 1.02;
            if water.contains(pos) {
                let s = 0.65 + b.random.unit() * 0.35;
                place(b, Kind::Fern, pos, s);
            }
        }
        let pad_count = ((rx * rz) / 2.2).round().clamp(3.0, 9.0) as usize;
        for _ in 0..pad_count {
            let angle = b.random.unit() * TAU;
            let radial = 0.22 + b.random.unit() * 0.46;
            let pos = center + pond_rim_offset(center, rx, rz, angle) * radial;
            if water.contains(pos) {
                let s = 0.78 + b.random.unit() * 0.44;
                place(b, Kind::LilyPad, pos, s);
            }
        }
    }
}
