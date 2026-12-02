//! Authored forest JSON schema, validation bounds, and path/slope math helpers.

use bevy::prelude::*;
use serde::Deserialize;

use crate::assets::AssetId;
use crate::scenery::statics::PropPresentation;

pub(super) const TARGET_RADIUS: f32 = 0.48;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Layout {
    pub(super) version: u8,
    pub(super) seed: u64,
    pub(super) half_extent_m: f32,
    pub(super) start: [f32; 2],
    pub(super) target: [f32; 2],
    pub(super) clearing: Clearing,
    pub(super) trail_half_width_m: f32,
    pub(super) trail: Vec<[f32; 2]>,
    pub(super) hills: Vec<Hill>,
    pub(super) props: Vec<Prop>,
    pub(super) groves: Vec<Grove>,
    pub(super) border_trees: u16,
    pub(super) ground_cover: GroundCover,
    pub(super) assets: KindAssets,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GroundCover {
    pub(super) grass: u16,
    pub(super) fern: u16,
    pub(super) pebble: u16,
    pub(super) log: u8,
}

/// Registry IDs per prop kind; a prop picks one by a seeded index.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct KindAssets {
    pub(super) tree: Vec<String>,
    rock: Vec<String>,
    pub(super) shrub: Vec<String>,
    pub(super) fern: Vec<String>,
    pub(super) grass: Vec<String>,
    pub(super) log: Vec<String>,
}

impl KindAssets {
    pub(super) fn of(&self, kind: Kind) -> &[String] {
        match kind {
            Kind::Tree => &self.tree,
            Kind::Rock => &self.rock,
            Kind::Shrub => &self.shrub,
            Kind::Fern => &self.fern,
            Kind::Grass => &self.grass,
            Kind::Log => &self.log,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Hill {
    pub(super) center: [f32; 2],
    pub(super) radius_m: f32,
    pub(super) height_m: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Clearing {
    pub(super) center: [f32; 2],
    pub(super) radius_m: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Grove {
    pub(super) center: [f32; 2],
    pub(super) radius_m: f32,
    pub(super) trees: u8,
    pub(super) understory: u8,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Prop {
    pub(super) kind: Kind,
    pub(super) at: [f32; 2],
    pub(super) scale: f32,
    pub(super) yaw: f32,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Kind {
    Tree,
    Rock,
    Shrub,
    Fern,
    Grass,
    Log,
}

impl Kind {
    pub(super) const ALL: [Self; 6] = [
        Self::Tree,
        Self::Rock,
        Self::Shrub,
        Self::Fern,
        Self::Grass,
        Self::Log,
    ];

    pub(super) fn collider(self) -> f32 {
        match self {
            Self::Tree => 0.42,
            Self::Rock => 0.76,
            Self::Log => 0.45,
            _ => 0.0,
        }
    }

    /// Small vegetation casts no shadow and fades out beyond the mid distance.
    pub(super) fn presentation(self) -> PropPresentation {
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

impl Layout {
    pub(super) fn validate(&self) -> Result<(), String> {
        let ids_valid = Kind::ALL.into_iter().all(|kind| {
            let ids = self.assets.of(kind);
            (1..=4).contains(&ids.len()) && ids.iter().all(|id| AssetId::parse(id).is_some())
        });
        let cover = &self.ground_cover;
        if self.version != 2
            || !ids_valid
            || self.border_trees > 80
            || cover.grass > 600
            || cover.fern > 300
            || cover.pebble > 120
            || cover.log > 12
            || !(30.0..=60.0).contains(&self.half_extent_m)
            || !(0.8..=3.0).contains(&self.trail_half_width_m)
            || !(2.5..=8.0).contains(&self.clearing.radius_m)
            || !(3..=20).contains(&self.trail.len())
            || self.hills.len() > 12
            || self.props.len() > 80
            || self.groves.len() > 8
        {
            return Err("The forest layout exceeds its declared bounds.".into());
        }
        let inside = |p: [f32; 2]| {
            p.into_iter()
                .all(|v| (-self.half_extent_m..=self.half_extent_m).contains(&v))
        };
        let landmarks = [self.start, self.target, self.clearing.center];
        if !landmarks.into_iter().all(inside) || !self.trail.iter().copied().all(inside) {
            return Err("The forest landmarks and trail must lie within the map.".into());
        }
        if self.hills.iter().any(|h| {
            !inside(h.center)
                || !(1.0..=40.0).contains(&h.radius_m)
                || !(0.0..=6.0).contains(&h.height_m)
        }) || self
            .props
            .iter()
            .any(|p| !inside(p.at) || !(0.35..=2.0).contains(&p.scale) || !p.yaw.is_finite())
            || self.groves.iter().any(|g| {
                !inside(g.center)
                    || !(2.0..=26.0).contains(&g.radius_m)
                    || g.trees > 14
                    || g.understory > 10
            })
        {
            return Err("The forest has an invalid hill, prop, or grove.".into());
        }
        Ok(())
    }
}

pub(super) fn ease(value: f32) -> f32 {
    let t = value.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn segment_distance_sq(point: Vec2, start: Vec2, end: Vec2) -> f32 {
    let step = end - start;
    let fraction =
        ((point - start).dot(step) / step.length_squared().max(f32::EPSILON)).clamp(0.0, 1.0);
    point.distance_squared(start + fraction * step)
}

pub(super) fn distance_to_path(points: &[Vec2], at: Vec2) -> f32 {
    points
        .windows(2)
        .map(|pair| segment_distance_sq(at, pair[0], pair[1]))
        .fold(f32::INFINITY, f32::min)
        .sqrt()
}

pub(super) fn entering_sphere(start: Vec3, ray: Vec3) -> Option<f32> {
    let offset = start.length_squared() - 1.0;
    if offset <= 0.0 {
        return None;
    }
    let length = ray.length_squared();
    let along = start.dot(ray);
    let discriminant = along * along - length * offset;
    if discriminant < 0.0 || length <= f32::EPSILON {
        return None;
    }
    let fraction = (-along - discriminant.sqrt()) / length;
    (0.0..1.0).contains(&fraction).then_some(fraction)
}

pub(super) fn smooth_path(points: &[[f32; 2]]) -> Vec<Vec2> {
    let point = |index: usize| Vec2::from_array(points[index.min(points.len() - 1)]);
    let mut line = Vec::with_capacity((points.len() - 1) * 8 + 1);
    for index in 0..points.len() - 1 {
        let a = point(index.saturating_sub(1));
        let b = point(index);
        let c = point(index + 1);
        let d = point(index + 2);
        for step in 0..8 {
            let t = step as f32 / 8.0;
            let t2 = t * t;
            let t3 = t2 * t;
            line.push(
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (3.0 * b - a - 3.0 * c + d) * t3),
            );
        }
    }
    line.push(point(points.len() - 1));
    line
}

pub(super) struct Seed(pub(super) u64);

impl Seed {
    pub(super) fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1_u32 << 24) as f32
    }
}
