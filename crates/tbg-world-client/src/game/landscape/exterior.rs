//! Decorative relief beyond the walkable bounds (ADR-0068 MID layer): a bank that closes the
//! bounds, then each biome's expressive landforms rising out to the fog. Passages keep a low
//! valley that continues outward, and nothing else opens: the land only reads as passable
//! where the authority has a passage.

use bevy::prelude::*;

use super::profile::{Skirt, SkirtStyle};
use crate::scenery::ground::noise;

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Four octaves of the shared value noise, in `[0, 1]`.
pub(super) fn fbm(at: Vec2) -> f32 {
    0.5 * noise(at)
        + 0.25 * noise(at * 2.03 + 17.0)
        + 0.15 * noise(at * 4.07 - 9.0)
        + 0.1 * noise(at * 8.11 + 41.0)
}

/// Where a passage leaves the bounds: the edge point and the outward normal.
#[derive(Clone, Copy, Debug)]
pub(super) struct Gate {
    pub at: Vec2,
    pub outward: Vec2,
}

#[derive(Clone, Debug)]
pub(super) struct Exterior {
    pub skirt: Skirt,
    pub gates: Vec<Gate>,
    /// Region-specific offset into the noise, so neighbouring regions differ.
    pub offset: Vec2,
    /// Volcanic cones: centre and radius, chosen away from every passage.
    pub cones: Vec<(Vec2, f32)>,
    /// Height of the bank that closes the bounds, before the landforms begin.
    pub bank_m: f32,
}

impl Exterior {
    pub(super) fn new(skirt: Skirt, gates: Vec<Gate>, seed: u32, bounds: Rect) -> Self {
        let offset = Vec2::new((seed % 997) as f32 * 3.17, (seed / 997 % 991) as f32 * 2.71);
        let mut exterior = Self {
            skirt,
            gates,
            offset,
            cones: Vec::new(),
            bank_m: match skirt.style {
                SkirtStyle::DuneSea => 2.2,
                SkirtStyle::RiverLowland => 1.6,
                SkirtStyle::Glacial | SkirtStyle::Escarpment => 3.4,
                _ => 2.8,
            },
        };
        if skirt.style == SkirtStyle::Volcanic {
            exterior.cones = exterior.place_cones(seed, bounds);
        }
        exterior
    }

    /// One or two cones on the sides farthest from the passages, deep in the skirt.
    fn place_cones(&self, seed: u32, bounds: Rect) -> Vec<(Vec2, f32)> {
        let center = bounds.center();
        let reach = self.skirt.reach_m;
        let mut candidates: Vec<(f32, Vec2)> = (0..16)
            .map(|step| {
                let angle = step as f32 / 16.0 * std::f32::consts::TAU + (seed % 13) as f32 * 0.04;
                let direction = Vec2::from_angle(angle);
                let edge = bounds.half_size().x.abs() / direction.x.abs().max(1e-3);
                let edge = edge.min(bounds.half_size().y / direction.y.abs().max(1e-3));
                let at = center + direction * (edge + reach * 0.62);
                let clearance = self
                    .gates
                    .iter()
                    .map(|gate| (at - gate.at).normalize_or_zero().dot(gate.outward))
                    .fold(-1.0_f32, f32::max);
                (clearance, at)
            })
            .collect();
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        let first = candidates[0].1;
        let second = candidates
            .iter()
            .find(|(_, at)| at.distance(first) > reach)
            .map(|(_, at)| *at);
        std::iter::once((first, reach * 0.42))
            .chain(second.map(|at| (at, reach * 0.3)))
            .collect()
    }

    /// Height above the floor at the nearest walkable point, `outside` metres past the bounds.
    pub(super) fn height(&self, at: Vec2, outside: f32) -> f32 {
        if outside <= 0.0 {
            return 0.0;
        }
        let p = at + self.offset;
        let bank = self.bank_m * smoothstep(0.6, 15.0, outside) * (0.7 + 0.6 * noise(p * 0.07));
        let rise = smoothstep(9.0, 58.0, outside);
        let forms = self.skirt.height_m * rise * self.landform(at, p);
        let bumps = (noise(p * 0.21) - 0.5) * 0.55 * smoothstep(1.0, 8.0, outside);
        let valley = self.corridor(at);
        (bank + forms) * (1.0 - 0.9 * valley) + bumps * (1.0 - 0.5 * valley)
    }

    /// 1 on the axis of a passage's outward valley, 0 away from it. The valley widens with
    /// distance so the road seems to continue into open land.
    pub(super) fn corridor(&self, at: Vec2) -> f32 {
        self.gates
            .iter()
            .map(|gate| {
                let along = (at - gate.at).dot(gate.outward);
                if along < -2.0 {
                    return 0.0;
                }
                let across = (at - gate.at).perp_dot(gate.outward).abs();
                let half = 6.5 + along.max(0.0) * 0.32;
                1.0 - smoothstep(half, half + 9.0 + along.max(0.0) * 0.2, across)
            })
            .fold(0.0, f32::max)
    }

    /// The biome's landform in `[0, 1]` of the skirt height.
    fn landform(&self, at: Vec2, p: Vec2) -> f32 {
        let wavelength = self.skirt.wavelength_m;
        let q = p / wavelength;
        match self.skirt.style {
            SkirtStyle::ForestHills => {
                let hills = fbm(q);
                smoothstep(0.25, 0.85, hills) * 0.85 + noise(q * 3.1) * 0.15
            }
            SkirtStyle::RiverLowland => smoothstep(0.3, 0.9, fbm(q)) * 0.7 + 0.1 * noise(q * 4.0),
            SkirtStyle::DuneSea => self.dunes(p, wavelength),
            SkirtStyle::Mesas => {
                let n = fbm(q);
                let table = smoothstep(0.54, 0.585, n) * 0.62 + smoothstep(0.66, 0.69, n) * 0.38;
                let talus = smoothstep(0.35, 0.56, n) * 0.18;
                (table + talus).min(1.0) * 0.92 + self.dunes(p, wavelength * 0.45) * 0.12
            }
            SkirtStyle::Glacial => {
                let ridged = 1.0 - (2.0 * fbm(q) - 1.0).abs();
                let crest = ridged * ridged * ridged;
                (crest * 0.85 + noise(q * 5.3) * 0.08 + fbm(q * 0.5) * 0.2).min(1.0)
            }
            SkirtStyle::Escarpment => {
                let n = fbm(q) * 3.2;
                let step = n.floor() + smoothstep(0.78, 0.96, n.fract());
                (step / 3.2).min(1.0) * 0.9 + noise(q * 4.7) * 0.1
            }
            SkirtStyle::AridHills => {
                let n = fbm(q);
                let bench =
                    (n * 2.4).floor() * 0.12 + smoothstep(0.85, 0.97, (n * 2.4).fract()) * 0.12;
                (smoothstep(0.25, 0.95, n).powf(1.4) * 0.72 + bench).min(1.0)
            }
            SkirtStyle::Volcanic => {
                let n = fbm(q);
                let shelf = smoothstep(0.52, 0.56, n) * 0.22 + smoothstep(0.66, 0.7, n) * 0.12;
                let cones = self
                    .cones
                    .iter()
                    .map(|(center, radius)| {
                        let r = at.distance(*center) / radius;
                        let flank = (1.0 - r).max(0.0).powf(1.25) * 1.9;
                        let crater = smoothstep(0.16, 0.0, r) * 0.3;
                        flank - crater
                    })
                    .fold(0.0_f32, f32::max);
                shelf.max(cones) + noise(q * 3.7) * 0.06
            }
        }
    }

    /// Asymmetric dune ridges across the wind: a long windward ramp and a short slip face.
    fn dunes(&self, p: Vec2, wavelength: f32) -> f32 {
        let wind = Vec2::from_angle(std::f32::consts::FRAC_PI_2 - self.skirt.wind_deg.to_radians());
        let across = Vec2::new(-wind.y, wind.x);
        let warp = (noise(p / (wavelength * 2.3)) - 0.5) * 1.4;
        let u = p.dot(wind) / wavelength + warp;
        let t = u.fract();
        let windward = smoothstep(0.0, 0.78, t);
        let slip = 1.0 - smoothstep(0.78, 1.0, t);
        let crest = windward.min(slip);
        let chain = 0.45
            + 0.55
                * noise(Vec2::new(
                    u.floor() * 3.7,
                    p.dot(across) / (wavelength * 1.6),
                ));
        crest * chain
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::landscape::profile::Skirt;

    fn exterior(style: SkirtStyle) -> Exterior {
        let bounds = Rect::from_corners(Vec2::new(-50.0, -40.0), Vec2::new(50.0, 40.0));
        Exterior::new(
            Skirt {
                style,
                height_m: 20.0,
                reach_m: 120.0,
                wavelength_m: 40.0,
                wind_deg: 70.0,
            },
            vec![Gate {
                at: Vec2::new(50.0, 0.0),
                outward: Vec2::X,
            }],
            1234,
            bounds,
        )
    }

    #[test]
    fn the_skirt_starts_at_the_floor_and_stays_bounded() {
        for style in [
            SkirtStyle::ForestHills,
            SkirtStyle::DuneSea,
            SkirtStyle::Mesas,
            SkirtStyle::Glacial,
            SkirtStyle::Volcanic,
            SkirtStyle::AridHills,
            SkirtStyle::RiverLowland,
            SkirtStyle::Escarpment,
        ] {
            let e = exterior(style);
            assert_eq!(e.height(Vec2::new(0.0, 40.0), 0.0), 0.0);
            for step in 0..400 {
                let at = Vec2::new(-170.0 + step as f32 * 0.85, 41.0 + (step % 90) as f32);
                let h = e.height(at, at.y - 40.0);
                assert!(
                    h.is_finite() && (-0.5..=e.skirt.height_m * 2.0 + 5.0).contains(&h),
                    "{style:?} {h}"
                );
            }
        }
    }

    /// LB-07.
    #[test]
    fn a_passage_keeps_a_low_valley_that_continues_outward() {
        let e = exterior(SkirtStyle::Glacial);
        for along in [5.0, 25.0, 60.0] {
            let on_axis = e.height(Vec2::new(50.0 + along, 0.0), along);
            let aside = e.height(Vec2::new(50.0 + along, 0.0 + 40.0 + along * 0.4), along);
            assert!(
                on_axis < 0.25 * e.skirt.height_m + 1.0,
                "{along}: {on_axis}"
            );
            assert!(on_axis <= aside + 0.6, "{along}: {on_axis} vs {aside}");
        }
    }
}
