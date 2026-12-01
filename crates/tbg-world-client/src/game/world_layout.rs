//! Deterministic Ancestral Forest dressing for an online region (ADR-0024).
//!
//! Collision stays authored in the region definition. Every solid prop sits
//! where movement is already blocked: obstacles become clusters of rocks,
//! trees, shrubs and a log over their exact footprint, and a forest wall
//! stands outside the walkable bounds with gaps where passages leave. Where
//! characters walk, only low grass and ferns grow. Authored water areas are
//! drawn as ponds with banks.

use std::f32::consts::TAU;

use bevy::prelude::*;
use tbg_world_core::{
    Position, SimulationRng,
    content::{Bounds, Catalog, RegionDefinition, StructureKind},
    navigation::NavGrid,
};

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Tree,
    Rock,
    Shrub,
    Fern,
    Grass,
    Flower,
    Reed,
    LilyPad,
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
            Self::Flower => &["forest_flower_a"],
            Self::Reed => &["forest_reed_a"],
            Self::LilyPad => &["forest_lilypad_a"],
            Self::Log => &["forest_log_a"],
        };
        choices[(pick % choices.len() as u64) as usize]
    }

    /// Small vegetation casts no shadow and fades out beyond mid distance.
    fn presentation(self) -> PropPresentation {
        match self {
            Self::Grass | Self::Flower => PropPresentation {
                shadows: false,
                visible_until: Some(42.0),
            },
            Self::Fern | Self::Reed | Self::LilyPad => PropPresentation {
                shadows: false,
                visible_until: Some(58.0),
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
    pub buildings: Vec<Rect>,
    pub fences: Vec<Rect>,
    pub expansion_plots: Vec<Rect>,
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
        .territories()
        .iter()
        .filter_map(|territory| {
            let home = region.spawn_pad_position(territory.home_pad_key())?;
            let half = territory.habitat_half_extent_cm() as f32 * CM;
            Some(Rect::from_center_half_size(meters(home), Vec2::splat(half)))
        })
        .collect();
    let water: Vec<Rect> = region.water().iter().map(|area| rect(*area)).collect();
    let solids: Vec<Rect> = region.obstacles().iter().map(|area| rect(*area)).collect();
    let expansion_plots: Vec<Rect> = region
        .expansion_plots()
        .iter()
        .map(|area| rect(*area))
        .collect();
    let plaza = region
        .plaza()
        .map(|plaza| (meters(plaza.center()), plaza.radius_cm() as f32 * CM))
        .or_else(|| {
            (region.key() == "capital").then(|| (meters(region.default_spawn_position()), 7.0))
        });
    let mut builder = Builder {
        layout: Layout {
            placements: Vec::new(),
            bounds,
            water,
            solids,
            buildings: Vec::new(),
            fences: Vec::new(),
            expansion_plots,
            paths: paths(region, catalog),
            meadows,
            plaza,
            pads: pads(region),
        },
        random: Random(SimulationRng::new(seed)),
        region,
        solid_points: Vec::new(),
        cover_points: Vec::new(),
    };
    builder.structures();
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
        let height = if kind == Kind::LilyPad {
            0.044
        } else {
            self.layout.height(at) - 0.04
        };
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

    /// Place declarative settlement buildings, fences, gateways and props
    /// authored in the region JSON (ADR-0029).
    fn structures(&mut self) {
        let mut fence_rects: Vec<Rect> = Vec::new();
        for structure in self.region.structures() {
            let Some(id) = AssetId::parse(structure.asset_id()) else {
                continue;
            };
            let at = meters(structure.position());
            let height = self.layout.height(at);
            let yaw = f32::from(structure.yaw_deg()).to_radians();
            let scale = f32::from(structure.scale_pct()) * 0.01;
            self.layout.placements.push(Placement {
                id,
                transform: Transform::from_xyz(at.x, height, at.y)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::splat(scale)),
                presentation: PropPresentation {
                    shadows: true,
                    visible_until: None,
                },
            });
            self.solid_points.push((at, 1.0));
            match structure.kind() {
                StructureKind::Building => {
                    if let Some(footprint) = structure.footprint() {
                        self.layout.buildings.push(rect(footprint));
                    } else if let Some(obstacle) = self
                        .layout
                        .solids
                        .iter()
                        .copied()
                        .find(|area| inset(*area, -0.01).contains(at))
                    {
                        self.layout.buildings.push(obstacle);
                    }
                }
                StructureKind::Fence => {
                    if let Some(obstacle) = self
                        .layout
                        .solids
                        .iter()
                        .copied()
                        .find(|area| inset(*area, -0.01).contains(at))
                    {
                        if !fence_rects.contains(&obstacle) {
                            fence_rects.push(obstacle);
                        }
                    } else {
                        // Boundary-edge fence segments still draw cleanly on the minimap.
                        let rotated = (structure.yaw_deg().abs() % 180) > 45;
                        let half = if rotated {
                            Vec2::new(0.45, 1.55)
                        } else {
                            Vec2::new(1.55, 0.45)
                        };
                        fence_rects.push(Rect::from_center_half_size(at, half));
                    }
                }
                StructureKind::Gate | StructureKind::Prop => {}
            }
        }
        self.layout.fences = fence_rects;
    }

    /// Fill each natural blocking footprint: trees inside, rocks over it, shrubs at its rim.
    /// Obstacles owned by declarative settlement structures keep their authored asset instead.
    fn obstacles(&mut self) {
        let structure_points: Vec<Vec2> = self
            .region
            .structures()
            .iter()
            .map(|structure| meters(structure.position()))
            .collect();
        for obstacle in self.layout.solids.clone() {
            if structure_points
                .iter()
                .any(|&point| inset(obstacle, -0.01).contains(point))
            {
                continue;
            }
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

    /// Organic pond shores: reeds, cattails, mossy boulders, ferns on the curved
    /// bank (still strictly inside the authored water blocking rect) plus
    /// floating lily pads in the open water.
    fn shores(&mut self) {
        for water in self.layout.water.clone() {
            let center = water.center();
            let rx = (water.width() * 0.5 - 0.16).max(0.4);
            let rz = (water.height() * 0.5 - 0.16).max(0.4);
            let perimeter = std::f32::consts::PI * (rx + rz);
            let reed_steps = (perimeter / 0.72).round().max(10.0) as usize;
            for step in 0..reed_steps {
                if self.random.unit() < 0.24 {
                    continue;
                }
                let angle =
                    TAU * (step as f32 + (self.random.unit() - 0.5) * 0.55) / reed_steps as f32;
                let rim = pond_rim_offset(center, rx, rz, angle);
                let pos = center + rim * (0.94 + self.random.unit() * 0.09);
                if water.contains(pos) {
                    let kind = if self.random.unit() < 0.65 {
                        Kind::Reed
                    } else {
                        Kind::Grass
                    };
                    let scale = if kind == Kind::Reed {
                        0.85 + self.random.unit() * 0.45
                    } else {
                        1.15 + self.random.unit() * 0.55
                    };
                    self.place(kind, pos, scale);
                }
            }
            let rock_steps = (perimeter / 2.6).round().max(5.0) as usize;
            for step in 0..rock_steps {
                if self.random.unit() < 0.22 {
                    continue;
                }
                let angle = TAU * (step as f32 + self.random.unit() * 0.65) / rock_steps as f32;
                let rim = pond_rim_offset(center, rx, rz, angle);
                let pos = center + rim * (0.92 + self.random.unit() * 0.06);
                if water.contains(pos) {
                    let scale = 0.34 + self.random.unit() * 0.34;
                    self.place(Kind::Rock, pos, scale);
                }
            }
            let fern_steps = (perimeter / 3.0).round().max(4.0) as usize;
            for step in 0..fern_steps {
                let angle = TAU * (step as f32 + self.random.unit() * 0.8) / fern_steps as f32;
                let rim = pond_rim_offset(center, rx, rz, angle);
                let pos = center + rim * 1.02;
                if water.contains(pos) {
                    let scale = 0.65 + self.random.unit() * 0.35;
                    self.place(Kind::Fern, pos, scale);
                }
            }
            // Floating lily pad clusters in the calmer interior of the pond.
            let pad_count = ((rx * rz) / 2.2).round().clamp(3.0, 9.0) as usize;
            for _ in 0..pad_count {
                let angle = self.random.unit() * TAU;
                let radial = 0.22 + self.random.unit() * 0.46;
                let pos = center + pond_rim_offset(center, rx, rz, angle) * radial;
                if water.contains(pos) {
                    let scale = 0.78 + self.random.unit() * 0.44;
                    self.place(Kind::LilyPad, pos, scale);
                }
            }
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

    /// Low grass, wildflowers and ferns where characters walk; meadows and
    /// obstacle edges grow lush while keeping paths clean and readable.
    fn cover(&mut self) {
        let bounds = self.layout.bounds;
        let area = bounds.width() * bounds.height();
        let mut plants = vec![
            (Kind::Grass, (area / 5.5) as usize, (0.62, 0.65)),
            (Kind::Flower, (area / 22.0) as usize, (0.70, 0.45)),
            (Kind::Fern, (area / 26.0) as usize, (0.60, 0.50)),
        ];
        // Tuck lush grass and wildflowers snugly around boulder/obstacle rims.
        for solid in self.layout.solids.clone() {
            let expanded = inset(solid, -0.55);
            for _ in 0..14 {
                let side = (self.random.pick() % 4) as usize;
                let t = self.random.unit();
                let at = match side {
                    0 => Vec2::new(expanded.min.x + t * expanded.width(), expanded.min.y),
                    1 => Vec2::new(expanded.min.x + t * expanded.width(), expanded.max.y),
                    2 => Vec2::new(expanded.min.x, expanded.min.y + t * expanded.height()),
                    _ => Vec2::new(expanded.max.x, expanded.min.y + t * expanded.height()),
                };
                self.cover_at(Kind::Grass, at, (0.80, 0.55));
            }
        }
        for meadow in self.layout.meadows.clone() {
            let count = (meadow.width() * meadow.height() / 1.9) as usize;
            for _ in 0..count {
                let at = self.random.within(meadow);
                let kind = if self.random.unit() < 0.16 {
                    Kind::Flower
                } else {
                    Kind::Grass
                };
                self.cover_at(kind, at, (0.75, 0.62));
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
            || (kind == Kind::Fern
                && self
                    .layout
                    .expansion_plots
                    .iter()
                    .any(|plot| plot.contains(at)))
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
            .territories()
            .iter()
            .filter_map(|territory| region.spawn_pad_position(territory.home_pad_key())),
    );
    // Natural dirt spur to the front porch steps of every declarative building.
    for structure in region.structures() {
        if structure.kind() == StructureKind::Building {
            let porch = match structure.footprint() {
                Some(bounds) => Position::new(
                    (bounds.min().x_cm + bounds.max().x_cm) / 2,
                    bounds.max().z_cm + 160,
                ),
                None => Position::new(structure.position().x_cm, structure.position().z_cm + 420),
            };
            if region.is_walkable(porch, 150) {
                goals.push(porch);
            }
        }
    }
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

/// Organic perturbed oval offset from a pond center at `angle`, staying inside
/// the authored `water` rectangle so shoreline props match the water silhouette.
pub(super) fn pond_rim_offset(center: Vec2, rx: f32, rz: f32, angle: f32) -> Vec2 {
    let phase = center.x * 0.37 + center.y * 0.53;
    let wobble =
        0.88 + 0.065 * (angle * 3.0 + phase).sin() + 0.045 * (angle * 5.0 - phase * 1.3).cos();
    // Soft super-ellipse (p = 2.4) fills rectangular water bounds organically.
    let (c, s) = (angle.cos(), angle.sin());
    let sx = c.signum() * c.abs().powf(0.86);
    let sz = s.signum() * s.abs().powf(0.86);
    Vec2::new(sx * rx * wobble, sz * rz * wobble)
}

/// Approximate signed distance (m) outside the organic pond shoreline (<= 0 inside).
pub(super) fn pond_signed_distance(area: Rect, at: Vec2) -> f32 {
    let center = area.center();
    let rx = (area.width() * 0.5 - 0.16).max(0.4);
    let rz = (area.height() * 0.5 - 0.16).max(0.4);
    let delta = at - center;
    let angle = delta.y.atan2(delta.x);
    let rim = pond_rim_offset(center, rx, rz, angle);
    let rim_len = rim.length().max(0.1);
    delta.length() - rim_len
}

/// Distance from a point outside a rectangle to it; negative or zero inside.
pub(super) fn rect_distance(area: Rect, at: Vec2) -> f32 {
    let dx = (area.min.x - at.x).max(at.x - area.max.x).max(0.0);
    let dz = (area.min.y - at.y).max(at.y - area.max.y).max(0.0);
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
