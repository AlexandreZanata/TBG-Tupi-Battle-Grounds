//! The one ground height function of a dressed region (ADR-0068).
//!
//! Inside the walkable bounds the floor is a one-metre lattice of gentle relief, flattened
//! around water, structures, the plaza, pads and passages, levelled across every worn path and
//! slope-limited; outside it the decorative skirt of [`super::exterior`] rises on top of the
//! floor's edge. The ground mesh, every avatar root, foot contact, the cameras, cursor and
//! creature picking, projectiles, markers, nameplates, props and ground items all read this
//! function, so what the eye sees and where a body stands never disagree. The authority stays
//! two-dimensional: nothing here reaches the server, and the bounds on amplitude and slope keep
//! planar reach and contact visually true (see the ADR's consistency argument).

use bevy::prelude::*;

use super::{
    exterior::{Exterior, Gate, fbm},
    lattice::Lattice,
    profile::{Relief as ReliefProfile, ReliefStyle, Skirt},
};
use crate::scenery::ground::noise;

/// Width of the soft bank around a flattened feature.
const FLAT_BLEND_M: f32 = 9.0;
/// Across a worn path the ground is level out to this distance from its centre line.
const PATH_LEVEL_M: f32 = 2.2;
const PATH_BLEND_M: f32 = 4.5;
/// The last metres before the bounds rise by the profile's edge rise.
const EDGE_BAND_M: f32 = 12.0;

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rect_distance(area: Rect, at: Vec2) -> f32 {
    let dx = (area.min.x - at.x).max(at.x - area.max.x).max(0.0);
    let dz = (area.min.y - at.y).max(at.y - area.max.y).max(0.0);
    Vec2::new(dx, dz).length()
}

/// A place the floor keeps level at the base height.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) enum Flat {
    Disc {
        center: Vec2,
        radius: f32,
    },
    Area(Rect),
    /// An axis-aligned ellipse (an arena's coliseum, ADR-0070).
    Ellipse {
        center: Vec2,
        radii: Vec2,
    },
}

impl Flat {
    fn distance(&self, at: Vec2) -> f32 {
        match *self {
            Self::Disc { center, radius } => (at.distance(center) - radius).max(0.0),
            Self::Area(area) => rect_distance(area, at),
            Self::Ellipse { center, radii } => {
                // Along the ray from the centre: exact on the axes, close elsewhere.
                let offset = at - center;
                let reach = (offset / radii.max(Vec2::splat(0.01))).length();
                (offset.length() * (1.0 - 1.0 / reach.max(1.0))).max(0.0)
            }
        }
    }
}

/// Everything about a region the relief must respect, gathered by `world_layout::build`.
pub(in crate::game) struct Site<'a> {
    pub key: &'a str,
    pub bounds: Rect,
    pub relief: ReliefProfile,
    pub skirt: Skirt,
    pub paths: &'a [Vec<Vec2>],
    pub flats: Vec<Flat>,
    /// Passage triggers, which also mark where the bounds stay open.
    pub passages: &'a [Rect],
}

#[derive(Clone, Debug)]
pub(in crate::game) struct Relief {
    bounds: Rect,
    floor: Lattice,
    exterior: Exterior,
}

impl Relief {
    /// The ground height at `at`.
    pub(in crate::game) fn height(&self, at: Vec2) -> f32 {
        let inside = at.clamp(self.bounds.min, self.bounds.max);
        let floor = self.floor.sample(inside);
        let outside = rect_distance(self.bounds, at);
        if outside <= 0.0 {
            floor
        } else {
            floor + self.exterior.height(at, outside)
        }
    }

    /// Surface normal from the same height function.
    pub(in crate::game) fn normal(&self, at: Vec2) -> Vec3 {
        let e = 0.5;
        let dx = self.height(at + Vec2::X * e) - self.height(at - Vec2::X * e);
        let dz = self.height(at + Vec2::Y * e) - self.height(at - Vec2::Y * e);
        Vec3::new(-dx, 2.0 * e, -dz).normalize()
    }

    pub(in crate::game) fn bounds(&self) -> Rect {
        self.bounds
    }

    /// 1 on the axis of a passage's outward valley beyond the bounds, 0 away from every one.
    pub(in crate::game) fn valley(&self, at: Vec2) -> f32 {
        self.exterior.corridor(at)
    }

    pub(in crate::game) fn build(site: &Site<'_>) -> Self {
        let seed = site.key.bytes().fold(0x9e37_79b9_u32, |hash, byte| {
            hash.rotate_left(5) ^ u32::from(byte)
        });
        let gates = gates(site.bounds, site.passages);
        let shape = Shape::new(site, seed, &gates);
        let segments = Segments::new(site.paths);
        let level = |at: Vec2| shape.level(at);
        let mut floor = Lattice::covering(site.bounds, |at| {
            let here = level(at);
            match segments.nearest(at, PATH_LEVEL_M + PATH_BLEND_M) {
                // A flattened feature wins over the path that passes it; on a feature's
                // bank the tread still levels, so it stays level across beside a camp.
                Some((distance, point)) => {
                    let across =
                        1.0 - smoothstep(PATH_LEVEL_M, PATH_LEVEL_M + PATH_BLEND_M, distance);
                    here + (level(point) - here) * across * (1.0 - shape.hold(at).powi(2))
                }
                None => here,
            }
        });
        let rise = site.relief.max_slope_deg.to_radians().tan();
        // Treads stay level across: their downhill side is banked up before the slope limit.
        floor.embank(
            |at| shape.hold(at) < 0.5 && segments.nearest(at, PATH_LEVEL_M).is_some(),
            |at| shape.hold(at) > 0.5,
            rise,
        );
        floor.limit_slope(rise);
        Self {
            bounds: site.bounds,
            floor,
            exterior: Exterior::new(site.skirt, gates, seed, site.bounds),
        }
    }

    #[cfg(test)]
    pub(super) fn floor(&self) -> &Lattice {
        &self.floor
    }
}

/// Where each passage leaves the bounds, with its outward direction.
fn gates(bounds: Rect, passages: &[Rect]) -> Vec<Gate> {
    passages
        .iter()
        .map(|trigger| {
            let at = trigger.center();
            let sides = [
                (
                    at.x - bounds.min.x,
                    Vec2::new(bounds.min.x, at.y),
                    Vec2::NEG_X,
                ),
                (bounds.max.x - at.x, Vec2::new(bounds.max.x, at.y), Vec2::X),
                (
                    at.y - bounds.min.y,
                    Vec2::new(at.x, bounds.min.y),
                    Vec2::NEG_Y,
                ),
                (bounds.max.y - at.y, Vec2::new(at.x, bounds.max.y), Vec2::Y),
            ];
            let (_, edge, outward) = sides
                .into_iter()
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .expect("four sides");
            Gate { at: edge, outward }
        })
        .collect()
}

/// The floor before paths level it: styled noise, the edge rise and the flattened features.
struct Shape<'a> {
    site: &'a Site<'a>,
    offset: Vec2,
    wind: Vec2,
    gates: &'a [Gate],
}

impl<'a> Shape<'a> {
    fn new(site: &'a Site<'a>, seed: u32, gates: &'a [Gate]) -> Self {
        let angle = (seed % 360) as f32;
        Self {
            site,
            offset: Vec2::new(
                (seed % 1009) as f32 * 1.91,
                (seed / 1009 % 1013) as f32 * 2.37,
            ),
            wind: Vec2::from_angle(angle.to_radians()),
            gates,
        }
    }

    /// Styled noise in `[0, 1]`.
    fn undulation(&self, at: Vec2) -> f32 {
        let relief = &self.site.relief;
        let q = (at + self.offset) / relief.wavelength_m;
        match relief.style {
            ReliefStyle::Rolling => smoothstep(0.2, 0.8, fbm(q)),
            ReliefStyle::Swells => {
                let u = (at + self.offset).dot(self.wind) / relief.wavelength_m
                    + (noise(q * 0.5) - 0.5) * 1.6;
                let swell = 0.5 + 0.5 * (u * std::f32::consts::TAU).sin();
                swell * (0.55 + 0.45 * noise(q * 0.7 + 5.0))
            }
            ReliefStyle::Hummocks => {
                let mounds = smoothstep(0.42, 0.82, noise(q * 1.6));
                (mounds * 0.75 + fbm(q) * 0.25).min(1.0)
            }
            ReliefStyle::Benches => {
                let n = fbm(q) * 2.6;
                ((n.floor() + smoothstep(0.62, 1.0, n.fract())) / 2.6).min(1.0)
            }
        }
    }

    /// How strongly the floor is held at the base height here: 1 on a feature.
    fn hold(&self, at: Vec2) -> f32 {
        let near = self
            .site
            .flats
            .iter()
            .map(|flat| flat.distance(at))
            .fold(f32::MAX, f32::min);
        1.0 - smoothstep(0.0, FLAT_BLEND_M, near)
    }

    fn level(&self, at: Vec2) -> f32 {
        let relief = &self.site.relief;
        let bounds = self.site.bounds;
        let inner = (at - bounds.min)
            .min(bounds.max - at)
            .min_element()
            .max(0.0);
        let gate_open = self
            .gates
            .iter()
            .map(|gate| 1.0 - smoothstep(6.0, 18.0, gate.at.distance(at)))
            .fold(0.0, f32::max);
        let rise =
            relief.edge_rise_m * (1.0 - smoothstep(0.0, EDGE_BAND_M, inner)) * (1.0 - gate_open);
        let swell = (relief.amplitude_m - relief.edge_rise_m) * self.undulation(at);
        ((swell + rise) * (1.0 - self.hold(at))).clamp(0.0, relief.amplitude_m)
    }
}

/// Path legs bucketed on a coarse grid, so each lattice point tests only nearby legs.
struct Segments {
    cell: f32,
    buckets: std::collections::HashMap<IVec2, Vec<(Vec2, Vec2)>>,
}

impl Segments {
    const CELL_M: f32 = 8.0;

    fn new(paths: &[Vec<Vec2>]) -> Self {
        let mut buckets: std::collections::HashMap<IVec2, Vec<(Vec2, Vec2)>> = Default::default();
        let reach = PATH_LEVEL_M + PATH_BLEND_M;
        for leg in paths.iter().flat_map(|path| path.windows(2)) {
            let (a, b) = (leg[0], leg[1]);
            let lo = ((a.min(b) - reach) / Self::CELL_M).floor().as_ivec2();
            let hi = ((a.max(b) + reach) / Self::CELL_M).floor().as_ivec2();
            for z in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    buckets.entry(IVec2::new(x, z)).or_default().push((a, b));
                }
            }
        }
        Self {
            cell: Self::CELL_M,
            buckets,
        }
    }

    /// Distance to and nearest point on the closest leg within `reach`.
    fn nearest(&self, at: Vec2, reach: f32) -> Option<(f32, Vec2)> {
        let key = (at / self.cell).floor().as_ivec2();
        let legs = self.buckets.get(&key)?;
        legs.iter()
            .map(|&(a, b)| {
                let leg = b - a;
                let t = ((at - a).dot(leg) / leg.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let point = a + leg * t;
                (at.distance(point), point)
            })
            .filter(|(distance, _)| *distance <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}
