//! Deterministic Ancestral Forest dressing for an online region (ADR-0024).
//!
//! Collision stays authored in the region definition. Every solid prop sits
//! where movement is already blocked: obstacles become clusters of rocks,
//! trees, shrubs and a log over their exact footprint, and a forest wall
//! stands outside the walkable bounds with gaps where passages leave. Where
//! characters walk, only low grass and ferns grow. Obstacles that touch a
//! herd's habitat are drawn as water (herds graze by the water).

use std::f32::consts::TAU;

use bevy::prelude::*;
use tbg_world_core::{
    Position, SimulationRng,
    content::{Bounds, Catalog, RegionDefinition},
};

use super::pathing::NavGrid;
use crate::{
    assets::AssetId,
    scenery::statics::{Placement, PropPresentation},
};

const CM: f32 = 0.01;
/// The forest wall grows between these distances outside the bounds.
const WALL_NEAR_M: f32 = 1.2;
const WALL_FAR_M: f32 = 11.0;
/// Walls leave a gap this wide where a passage leaves the region.
const GATE_GAP_M: f32 = 7.0;
const PATH_HALF_WIDTH_M: f32 = 1.5;
/// An obstacle closer than this to a herd habitat is water.
const SHORE_M: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Tree,
    Rock,
    Shrub,
    Fern,
    Grass,
    Log,
}

impl Kind {
    fn asset(self, pick: u64) -> &'static str {
        let choices: &[&str] = match self {
            Self::Tree => &["forest_tree_a", "forest_tree_b"],
            Self::Rock => &["forest_rock_a", "forest_rock_b"],
            Self::Shrub => &["forest_shrub_a"],
            Self::Fern => &["forest_fern_a"],
            Self::Grass => &["forest_grass_a"],
            Self::Log => &["forest_log_a"],
        };
        choices[(pick % choices.len() as u64) as usize]
    }

    /// Small vegetation casts no shadow and fades out beyond mid distance.
    fn presentation(self) -> PropPresentation {
        match self {
            Self::Grass => PropPresentation {
                shadows: false,
                visible_until: Some(42.0),
            },
            Self::Fern => PropPresentation {
                shadows: false,
                visible_until: Some(60.0),
            },
            _ => PropPresentation {
                shadows: true,
                visible_until: None,
            },
        }
    }
}

/// Everything the ground painter and the prop spawner need for one region.
pub(super) struct Layout {
    pub placements: Vec<Placement>,
    pub bounds: Rect,
    pub water: Vec<Rect>,
    pub solids: Vec<Rect>,
    pub paths: Vec<Vec<Vec2>>,
    pub meadows: Vec<Rect>,
    pub plaza: Option<(Vec2, f32)>,
    pub pads: Vec<Rect>,
}

impl Layout {
    pub fn path_distance(&self, at: Vec2) -> f32 {
        self.paths
            .iter()
            .flat_map(|path| path.windows(2))
            .map(|leg| segment_distance(at, leg[0], leg[1]))
            .fold(f32::MAX, f32::min)
    }

    /// Ground height: flat where characters walk, rising banks beyond.
    pub fn height(&self, at: Vec2) -> f32 {
        let outside = rect_distance(self.bounds, at);
        if outside <= 0.0 {
            return 0.0;
        }
        let rise = smoothstep(0.0, 9.0, outside);
        let bumps = (crate::scenery::ground::fractal(at * 0.15) - 0.5) * 0.9;
        rise * 2.4 + bumps * smoothstep(0.0, 4.0, outside)
    }
}

struct Random(SimulationRng);

impl Random {
    fn unit(&mut self) -> f32 {
        (self.0.next_u64() >> 40) as f32 / (1_u64 << 24) as f32
    }

    fn pick(&mut self) -> u64 {
        self.0.next_u64()
    }

    fn within(&mut self, rect: Rect) -> Vec2 {
        Vec2::new(
            rect.min.x + self.unit() * rect.width(),
            rect.min.y + self.unit() * rect.height(),
        )
    }
}

struct Builder<'a> {
    layout: Layout,
    random: Random,
    region: &'a RegionDefinition,
    /// Solid props placed so far, for spacing: position and radius.
    solid_points: Vec<(Vec2, f32)>,
    cover_points: Vec<Vec2>,
}

pub(super) fn build(region: &RegionDefinition, catalog: &Catalog) -> Layout {
    let seed = region.key().bytes().fold(0x5442_474f_u64, |hash, byte| {
        hash.rotate_left(7) ^ u64::from(byte)
    });
    let bounds = rect(region.bounds());
    let meadows: Vec<Rect> = region
        .herds()
        .iter()
        .filter_map(|herd| {
            let home = region.spawn_pad_position(herd.home_pad_key())?;
            let half = herd.tuning().habitat_half_extent_cm as f32 * CM;
            Some(Rect::from_center_half_size(meters(home), Vec2::splat(half)))
        })
        .collect();
    let (water, solids): (Vec<Rect>, Vec<Rect>) = region
        .obstacles()
        .iter()
        .map(|obstacle| rect(*obstacle))
        .partition(|obstacle| {
            meadows
                .iter()
                .any(|meadow| rect_gap(*meadow, *obstacle) <= SHORE_M)
        });
    let mut builder = Builder {
        layout: Layout {
            placements: Vec::new(),
            bounds,
            water,
            solids,
            paths: paths(region, catalog),
            meadows,
            plaza: (region.key() == "capital")
                .then(|| (meters(region.default_spawn_position()), 7.0)),
            pads: pads(region),
        },
        random: Random(SimulationRng::new(seed)),
        region,
        solid_points: Vec::new(),
        cover_points: Vec::new(),
    };
    builder.obstacles();
    builder.shores();
    builder.wall();
    builder.cover();
    builder.layout
}

impl Builder<'_> {
    fn place(&mut self, kind: Kind, at: Vec2, scale: f32) {
        let Some(id) = AssetId::parse(kind.asset(self.random.pick())) else {
            return;
        };
        let height = self.layout.height(at) - 0.04;
        self.layout.placements.push(Placement {
            id,
            transform: Transform::from_xyz(at.x, height, at.y)
                .with_rotation(Quat::from_rotation_y(self.random.unit() * TAU))
                .with_scale(Vec3::splat(scale)),
            presentation: kind.presentation(),
        });
    }

    fn clear_of_solids(&self, at: Vec2, radius: f32) -> bool {
        self.solid_points
            .iter()
            .all(|(point, other)| point.distance(at) >= radius + other)
    }

    /// Fill each blocking footprint: trees inside, rocks over it, shrubs at its rim.
    fn obstacles(&mut self) {
        for obstacle in self.layout.solids.clone() {
            let inner = inset(obstacle, 0.15);
            let area = inner.width() * inner.height();
            let trunks = inset(obstacle, 0.9);
            if trunks.width() > 0.0 && trunks.height() > 0.0 {
                let wanted = (area / 14.0).ceil().max(1.0) as usize;
                let mut placed = 0;
                for _ in 0..wanted * 6 {
                    if placed >= wanted {
                        break;
                    }
                    let at = self.random.within(trunks);
                    if self.clear_of_solids(at, 1.3) {
                        self.solid_points.push((at, 1.3));
                        let scale = 0.85 + self.random.unit() * 0.45;
                        self.place(Kind::Tree, at, scale);
                        placed += 1;
                    }
                }
            }
            let spacing = 1.4;
            let columns = (inner.width() / spacing).ceil().max(1.0) as usize;
            let rows = (inner.height() / spacing).ceil().max(1.0) as usize;
            for row in 0..rows {
                for column in 0..columns {
                    let cell = Vec2::new(column as f32 + 0.5, row as f32 + 0.5) * spacing;
                    let jitter = Vec2::new(self.random.unit(), self.random.unit()) - 0.5;
                    let at = (inner.min + cell + jitter * 0.5).min(inner.max);
                    if self.clear_of_solids(at, 0.5) {
                        self.solid_points.push((at, 0.5));
                        let scale = 0.85 + self.random.unit() * 0.55;
                        self.place(Kind::Rock, at, scale);
                    }
                }
            }
            self.rim(inner, Kind::Shrub, 2.4, 0.35, (0.8, 0.4));
            if area > 8.0 {
                let at = self.random.within(inset(obstacle, 0.6));
                self.place(Kind::Log, at, 1.0);
            }
        }
    }

    /// Plants along the inside of a rectangle's edges.
    fn rim(
        &mut self,
        area: Rect,
        kind: Kind,
        spacing: f32,
        inset_m: f32,
        (base, spread): (f32, f32),
    ) {
        let edge = inset(area, inset_m);
        let corners = [
            edge.min,
            Vec2::new(edge.max.x, edge.min.y),
            edge.max,
            Vec2::new(edge.min.x, edge.max.y),
        ];
        for side in 0..4 {
            let (from, to) = (corners[side], corners[(side + 1) % 4]);
            let count = (from.distance(to) / spacing).floor() as usize;
            for step in 0..count {
                if self.random.unit() < 0.25 {
                    continue;
                }
                let t = (step as f32 + 0.5) / count as f32;
                let scale = base + self.random.unit() * spread;
                self.place(kind, from.lerp(to, t), scale);
            }
        }
    }

    /// Reeds, ferns and stones on the pond's banks, inside its obstacle.
    fn shores(&mut self) {
        for water in self.layout.water.clone() {
            self.rim(water, Kind::Grass, 0.6, 0.12, (1.5, 0.7));
            self.rim(water, Kind::Fern, 1.6, 0.3, (0.7, 0.3));
            self.rim(water, Kind::Rock, 2.8, 0.25, (0.45, 0.35));
        }
    }

    /// A dense forest outside the walkable bounds, open where passages leave.
    fn wall(&mut self) {
        let gates = gates(self.region, self.layout.bounds);
        let outer = Rect::from_corners(
            self.layout.bounds.min - WALL_FAR_M,
            self.layout.bounds.max + WALL_FAR_M,
        );
        let perimeter = 2.0 * (self.layout.bounds.width() + self.layout.bounds.height());
        let attempts = (perimeter * (WALL_FAR_M - WALL_NEAR_M) / 4.0) as usize;
        for _ in 0..attempts {
            let at = self.random.within(outer);
            let outside = rect_distance(self.layout.bounds, at);
            if !(WALL_NEAR_M..=WALL_FAR_M).contains(&outside)
                || gates
                    .iter()
                    .any(|gate| gate.distance(at) < GATE_GAP_M + outside * 0.5)
            {
                continue;
            }
            let roll = self.random.unit();
            let (kind, radius, scale) = if roll < 0.62 {
                (Kind::Tree, 1.6, 0.9 + self.random.unit() * 0.55)
            } else if roll < 0.88 {
                (Kind::Shrub, 0.8, 0.9 + self.random.unit() * 0.5)
            } else {
                (Kind::Rock, 0.9, 0.8 + self.random.unit() * 0.8)
            };
            if self.clear_of_solids(at, radius) {
                self.solid_points.push((at, radius));
                self.place(kind, at, scale);
            }
        }
    }

    /// Low grass and ferns where characters walk; the meadow grows lush.
    fn cover(&mut self) {
        let bounds = self.layout.bounds;
        let area = bounds.width() * bounds.height();
        let mut plants = vec![
            (Kind::Grass, (area / 6.0) as usize, (0.6, 0.6)),
            (Kind::Fern, (area / 24.0) as usize, (0.6, 0.5)),
        ];
        for meadow in self.layout.meadows.clone() {
            let count = (meadow.width() * meadow.height() / 2.2) as usize;
            for _ in 0..count {
                let at = self.random.within(meadow);
                self.cover_at(Kind::Grass, at, (0.85, 0.6));
            }
        }
        for (kind, count, size) in plants.drain(..) {
            for _ in 0..count {
                let at = self.random.within(bounds);
                self.cover_at(kind, at, size);
            }
        }
    }

    fn cover_at(&mut self, kind: Kind, at: Vec2, (base, spread): (f32, f32)) {
        let blocked = self
            .layout
            .solids
            .iter()
            .chain(&self.layout.water)
            .chain(&self.layout.pads);
        if blocked
            .into_iter()
            .any(|area| inset(*area, -0.3).contains(at))
            || self.layout.path_distance(at) < PATH_HALF_WIDTH_M * 0.9
            || self
                .layout
                .plaza
                .is_some_and(|(center, radius)| center.distance(at) < radius)
            || self
                .cover_points
                .iter()
                .any(|other| other.distance_squared(at) < 0.12)
        {
            return;
        }
        self.cover_points.push(at);
        let scale = base + self.random.unit() * spread;
        self.place(kind, at, scale);
    }
}

/// Worn trails from the arrival pad to each passage, the creature's home and each herd.
fn paths(region: &RegionDefinition, catalog: &Catalog) -> Vec<Vec<Vec2>> {
    let start = region.default_spawn_position();
    let mut goals: Vec<Position> = region
        .passages()
        .iter()
        .map(|passage| center(passage.trigger()))
        .collect();
    if catalog.creature().region_key() == region.key()
        && let Some(home) = region.spawn_pad_position(catalog.creature().home_pad_key())
    {
        goals.push(home);
    }
    goals.extend(
        region
            .herds()
            .iter()
            .filter_map(|herd| region.spawn_pad_position(herd.home_pad_key())),
    );
    // Paths are planned for a wide body so they keep clear of rocks and water.
    let grid = NavGrid::build(region, 150);
    goals
        .into_iter()
        .filter_map(|goal| grid.route(region, start, goal))
        .map(|route| {
            std::iter::once(meters(start))
                .chain(route.into_iter().map(meters))
                .collect()
        })
        .collect()
}

fn pads(region: &RegionDefinition) -> Vec<Rect> {
    region
        .passages()
        .iter()
        .map(|passage| rect(passage.trigger()))
        .collect()
}

/// Where each passage meets the edge of the walkable bounds.
fn gates(region: &RegionDefinition, bounds: Rect) -> Vec<Vec2> {
    region
        .passages()
        .iter()
        .map(|passage| {
            let at = meters(center(passage.trigger()));
            let to_edges = [
                (at.x - bounds.min.x, Vec2::new(bounds.min.x, at.y)),
                (bounds.max.x - at.x, Vec2::new(bounds.max.x, at.y)),
                (at.y - bounds.min.y, Vec2::new(at.x, bounds.min.y)),
                (bounds.max.y - at.y, Vec2::new(at.x, bounds.max.y)),
            ];
            to_edges
                .into_iter()
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map_or(at, |(_, edge)| edge)
        })
        .collect()
}

fn center(bounds: Bounds) -> Position {
    let (min, max) = (bounds.min(), bounds.max());
    Position::new((min.x_cm + max.x_cm) / 2, (min.z_cm + max.z_cm) / 2)
}

fn meters(position: Position) -> Vec2 {
    Vec2::new(position.x_cm as f32, position.z_cm as f32) * CM
}

pub(super) fn rect(bounds: Bounds) -> Rect {
    Rect::from_corners(meters(bounds.min()), meters(bounds.max()))
}

fn inset(area: Rect, by: f32) -> Rect {
    Rect::from_corners(area.min + by, (area.max - by).max(area.min + by))
}

/// Distance from a point outside a rectangle to it; negative or zero inside.
pub(super) fn rect_distance(area: Rect, at: Vec2) -> f32 {
    let dx = (area.min.x - at.x).max(at.x - area.max.x).max(0.0);
    let dz = (area.min.y - at.y).max(at.y - area.max.y).max(0.0);
    Vec2::new(dx, dz).length()
}

fn rect_gap(a: Rect, b: Rect) -> f32 {
    let dx = (b.min.x - a.max.x).max(a.min.x - b.max.x).max(0.0);
    let dz = (b.min.y - a.max.y).max(a.min.y - b.max.y).max(0.0);
    Vec2::new(dx, dz).length()
}

fn segment_distance(point: Vec2, start: Vec2, end: Vec2) -> f32 {
    let leg = end - start;
    let t = ((point - start).dot(leg) / leg.length_squared().max(1e-6)).clamp(0.0, 1.0);
    point.distance(start + leg * t)
}

pub(super) fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_props_never_stand_where_characters_walk() {
        let catalog = crate::game::catalog::load().unwrap();
        for region in catalog.regions() {
            let layout = build(region, &catalog);
            assert!(layout.placements.len() > 300, "{} is dressed", region.key());
            for placement in &layout.placements {
                if !placement.presentation.shadows {
                    continue;
                }
                let at = Vec2::new(
                    placement.transform.translation.x,
                    placement.transform.translation.z,
                );
                let blocked = layout
                    .solids
                    .iter()
                    .chain(&layout.water)
                    .any(|area| inset(*area, -0.01).contains(at));
                let outside = rect_distance(layout.bounds, at) > 0.0;
                assert!(
                    blocked || outside,
                    "{} solid prop at {at} is walkable",
                    region.key()
                );
            }
        }
    }
}
