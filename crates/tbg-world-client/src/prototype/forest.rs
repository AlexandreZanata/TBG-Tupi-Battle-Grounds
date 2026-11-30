//! Authored forest layout, simplified collision and shared static presentation.
//!
//! SR05: ground chunks are generated here (terrain.rs); trees, rocks, logs,
//! shrubs, ferns and grass are Asset Factory models resolved by registry ID,
//! so adding a model never needs Rust (C014, ART-012). Collision radii stay
//! in this layout, separate from the visual models.

mod geometry;
mod terrain;

use std::f32::consts::TAU;

use bevy::{
    camera::visibility::VisibilityRange,
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster},
    prelude::*,
};
use serde::Deserialize;

use self::geometry::training_target;
use crate::assets::{AssetId, spawn_asset};

const SOURCE: &str = include_str!("../../../../content/prototype/ancestral_forest.json");
const TARGET_RADIUS: f32 = 0.48;

#[derive(Resource)]
pub(super) struct Forest {
    layout: Layout,
    trail: Vec<Vec2>,
    props: Vec<Prop>,
}

/// Presentation policy for one prop: shadows and the distance it stays drawn.
#[derive(Component, Clone, Copy)]
pub(super) struct PropPresentation {
    shadows: bool,
    visible_until: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    version: u8,
    seed: u64,
    half_extent_m: f32,
    start: [f32; 2],
    target: [f32; 2],
    clearing: Clearing,
    trail_half_width_m: f32,
    trail: Vec<[f32; 2]>,
    hills: Vec<Hill>,
    props: Vec<Prop>,
    groves: Vec<Grove>,
    border_trees: u16,
    ground_cover: GroundCover,
    assets: KindAssets,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroundCover {
    grass: u16,
    fern: u16,
    pebble: u16,
    log: u8,
}

/// Registry IDs per prop kind; a prop picks one by a seeded index.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KindAssets {
    tree: Vec<String>,
    rock: Vec<String>,
    shrub: Vec<String>,
    fern: Vec<String>,
    grass: Vec<String>,
    log: Vec<String>,
}

impl KindAssets {
    fn of(&self, kind: Kind) -> &[String] {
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
struct Hill {
    center: [f32; 2],
    radius_m: f32,
    height_m: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Clearing {
    center: [f32; 2],
    radius_m: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grove {
    center: [f32; 2],
    radius_m: f32,
    trees: u8,
    understory: u8,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Prop {
    kind: Kind,
    at: [f32; 2],
    scale: f32,
    yaw: f32,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Tree,
    Rock,
    Shrub,
    Fern,
    Grass,
    Log,
}

impl Kind {
    const ALL: [Self; 6] = [
        Self::Tree,
        Self::Rock,
        Self::Shrub,
        Self::Fern,
        Self::Grass,
        Self::Log,
    ];

    fn collider(self) -> f32 {
        match self {
            Self::Tree => 0.42,
            Self::Rock => 0.76,
            Self::Log => 0.45,
            _ => 0.0,
        }
    }

    /// Small vegetation casts no shadow and fades out beyond the mid distance.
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

impl Forest {
    pub(super) fn load() -> Result<Self, String> {
        let layout: Layout = serde_json::from_str(SOURCE).map_err(|error| error.to_string())?;
        layout.validate()?;
        let trail = smooth_path(&layout.trail);
        let mut forest = Self {
            props: layout.props.clone(),
            layout,
            trail,
        };
        forest.scatter();
        if !forest.walkable(forest.start(), forest.start(), 0.42)
            || !forest.clear_line(forest.start(), forest.target())
        {
            return Err("The forest start needs an open approach to the training target.".into());
        }
        Ok(forest)
    }

    pub(super) fn start(&self) -> Vec2 {
        self.layout.start.into()
    }

    pub(super) fn target(&self) -> Vec2 {
        self.layout.target.into()
    }

    pub(super) fn half_extent(&self) -> f32 {
        self.layout.half_extent_m
    }

    pub(super) fn trail(&self) -> &[Vec2] {
        &self.trail
    }

    pub(super) fn trail_half_width(&self) -> f32 {
        self.layout.trail_half_width_m
    }

    pub(super) fn clearing_center(&self) -> Vec2 {
        self.layout.clearing.center.into()
    }

    pub(super) fn clearing_radius(&self) -> f32 {
        self.layout.clearing.radius_m
    }

    /// 0 in the open, up to 1 under dense canopy; used to paint leaf litter.
    pub(super) fn canopy_cover(&self, at: Vec2) -> f32 {
        self.props
            .iter()
            .filter(|prop| matches!(prop.kind, Kind::Tree))
            .map(|prop| {
                let reach = 3.4 * prop.scale;
                ease(1.0 - at.distance(prop.at.into()) / reach) * 0.6
            })
            .sum::<f32>()
            .min(1.0)
    }

    pub(super) fn height(&self, x: f32, z: f32) -> f32 {
        let at = Vec2::new(x, z);
        let ground: f32 = self
            .layout
            .hills
            .iter()
            .map(|hill| {
                let radial = 1.0 - at.distance(hill.center.into()) / hill.radius_m;
                ease(radial) * hill.height_m
            })
            .sum();
        let flat_distance =
            at.distance(self.layout.clearing.center.into()) - self.layout.clearing.radius_m;
        let edge = at.abs().max_element() - self.layout.half_extent_m + 4.0;
        let ridge = ease(edge / 6.0) * (2.4 + 0.75 * (x * 0.31 - z * 0.27).cos());
        // Small undulations away from the trail and a worn, slightly sunken trail bed.
        let trail = distance_to_path(&self.trail, at) - self.layout.trail_half_width_m;
        let open = ease(flat_distance / 3.0) * ease(trail / 2.5);
        let bumps = (terrain::fractal(at * 0.21) - 0.5) * 0.9 * open;
        let worn = -0.07 * ease(-trail / 0.9);
        ground * ease(flat_distance / 5.0) + ridge + bumps + worn
    }

    pub(super) fn walkable(&self, from: Vec2, to: Vec2, radius: f32) -> bool {
        to.abs().max_element() + radius <= self.layout.half_extent_m - 1.1
            && segment_distance_sq(self.target(), from, to) >= (TARGET_RADIUS + radius).powi(2)
            && self.clear_segment(from, to, radius)
    }

    pub(super) fn clear_line(&self, from: Vec2, to: Vec2) -> bool {
        self.clear_segment(from, to, 0.0)
    }

    fn clear_segment(&self, from: Vec2, to: Vec2, margin: f32) -> bool {
        self.props.iter().all(|prop| {
            let radius = prop.kind.collider();
            radius == 0.0
                || segment_distance_sq(prop.at.into(), from, to)
                    >= (radius * prop.scale + margin).powi(2)
        })
    }

    pub(super) fn camera_position(&self, focus: Vec3, desired: Vec3) -> Vec3 {
        let ray = desired - focus;
        let mut fraction = 1.0_f32;
        for prop in &self.props {
            let [x, z] = prop.at;
            let scale = prop.scale;
            // Canopy and trunk volumes of the forest kit tree; rock and log mass.
            let volumes: &[(f32, Vec3)] = match prop.kind {
                Kind::Tree => &[
                    (8.2, Vec3::new(5.2, 2.6, 5.2)),
                    (2.6, Vec3::new(0.55, 2.8, 0.55)),
                ],
                Kind::Rock => &[(0.54, Vec3::new(0.96, 0.71, 0.83))],
                _ => continue,
            };
            for &(elevation, radii) in volumes {
                let center = Vec3::new(x, self.height(x, z) + elevation * scale, z);
                let radii = radii * scale + Vec3::splat(0.20);
                if let Some(hit) = entering_sphere((focus - center) / radii, ray / radii) {
                    fraction = fraction.min((hit - 0.03).max(0.06));
                }
            }
        }
        // Ground clearance uses the same height as character placement.
        for step in 1..=12 {
            let amount = step as f32 / 12.0;
            let at = focus + ray * amount;
            if at.y < self.height(at.x, at.z) + 0.25 {
                fraction = fraction.min(((step - 1) as f32 / 12.0).max(0.06));
                break;
            }
        }
        focus + ray * fraction
    }

    pub(super) fn spawn(
        &self,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) {
        // Vertex colors carry the ground palette, so every chunk shares one material.
        let ground = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.94,
            reflectance: 0.18,
            ..default()
        });
        for (index, mesh) in terrain::chunks(self) {
            commands.spawn((
                Name::new(format!("Ground chunk {} {}", index.x, index.y)),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(ground.clone()),
                Transform::IDENTITY,
            ));
        }
        let target = self.target();
        commands.spawn((
            Name::new("Training totem"),
            Mesh3d(meshes.add(training_target())),
            MeshMaterial3d(ground.clone()),
            Transform::from_xyz(target.x, self.height(target.x, target.y), target.y),
        ));
        for (index, prop) in self.props.iter().enumerate() {
            let choices = self.layout.assets.of(prop.kind);
            let Some(id) = AssetId::parse(&choices[index % choices.len()]) else {
                continue;
            };
            let [x, z] = prop.at;
            let transform = Transform::from_xyz(x, self.height(x, z) - 0.04, z)
                .with_rotation(Quat::from_rotation_y(prop.yaw))
                .with_scale(Vec3::splat(prop.scale));
            let entity = spawn_asset(commands, id, transform);
            commands.entity(entity).insert(prop.kind.presentation());
        }
        commands.insert_resource(ClearColor(super::camera::HAZE));
        commands.insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.76, 0.85, 0.95),
            brightness: 1_600.0,
            ..default()
        });
        commands.insert_resource(DirectionalLightShadowMap { size: 2048 });
        // One cascade: WebGL2 supports a single cascade, so every target matches.
        commands.spawn((
            DirectionalLight {
                color: Color::srgb(1.0, 0.92, 0.76),
                illuminance: 5_200.0,
                shadow_maps_enabled: true,
                ..default()
            },
            CascadeShadowConfigBuilder {
                num_cascades: 1,
                minimum_distance: 0.1,
                maximum_distance: 46.0,
                first_cascade_far_bound: 46.0,
                overlap_proportion: 0.2,
            }
            .build(),
            // A high afternoon sun keeps canopy shadows short over the clearing.
            Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, -0.65, -1.18, 0.0)),
        ));
    }

    fn scatter(&mut self) {
        let mut random = Seed(self.layout.seed);
        for index in 0..self.layout.groves.len() {
            let (center, radius, trees, understory) = {
                let grove = &self.layout.groves[index];
                (
                    Vec2::from_array(grove.center),
                    grove.radius_m,
                    grove.trees,
                    grove.understory,
                )
            };
            for item in 0..(trees + understory) {
                let kind = if item < trees {
                    Kind::Tree
                } else {
                    [Kind::Rock, Kind::Shrub, Kind::Fern, Kind::Shrub][item as usize % 4]
                };
                let scale = 0.72 + random.unit() * 0.62;
                self.place(&mut random, kind, scale, |random| {
                    center + Vec2::from_angle(random.unit() * TAU) * random.unit().sqrt() * radius
                });
            }
        }
        // A natural boundary: a loose ring of trees just inside the ridge.
        let edge = self.layout.half_extent_m;
        for _ in 0..self.layout.border_trees {
            let scale = 0.85 + random.unit() * 0.5;
            self.place(&mut random, Kind::Tree, scale, |random| {
                let along = random.unit() * 2.0 - 1.0;
                let inset = edge - 2.0 - random.unit() * 7.0;
                match (random.unit() * 4.0) as u8 {
                    0 => Vec2::new(along * edge, inset),
                    1 => Vec2::new(along * edge, -inset),
                    2 => Vec2::new(inset, along * edge),
                    _ => Vec2::new(-inset, along * edge),
                }
            });
        }
        let cover = &self.layout.ground_cover;
        let counts = [
            (Kind::Log, u16::from(cover.log), 0.8, 0.4),
            (Kind::Rock, cover.pebble, 0.35, 0.25),
            (Kind::Fern, cover.fern, 0.7, 0.6),
            (Kind::Grass, cover.grass, 0.6, 0.7),
        ];
        for (kind, count, base, spread) in counts {
            for _ in 0..count {
                let scale = (base + random.unit() * spread).min(2.0);
                self.place(&mut random, kind, scale, |random| {
                    Vec2::new(random.unit() * 2.0 - 1.0, random.unit() * 2.0 - 1.0) * edge
                });
            }
        }
    }

    /// Try up to twelve candidate points; keep the first that fits.
    fn place(
        &mut self,
        random: &mut Seed,
        kind: Kind,
        scale: f32,
        mut candidate: impl FnMut(&mut Seed) -> Vec2,
    ) {
        for _ in 0..12 {
            let at = candidate(random);
            // Ferns prefer shade and grass prefers light.
            let cover = self.canopy_cover(at);
            let liked = match kind {
                Kind::Fern => 0.25 + cover,
                Kind::Grass => 1.0 - 0.8 * cover,
                _ => 1.0,
            };
            if random.unit() > liked || !self.fits(kind, at) {
                continue;
            }
            self.props.push(Prop {
                kind,
                at: at.to_array(),
                scale,
                yaw: random.unit() * TAU,
            });
            return;
        }
    }

    fn fits(&self, kind: Kind, at: Vec2) -> bool {
        let small = matches!(kind, Kind::Grass | Kind::Fern);
        let edge = if matches!(kind, Kind::Tree) { 1.0 } else { 1.8 };
        let clearing = at.distance(Vec2::from_array(self.layout.clearing.center));
        let trail = distance_to_path(&self.trail, at);
        let width = self.layout.trail_half_width_m;
        // Tree crowns reach 4 to 5 m, so trunks keep clear of the trail and clearing.
        let (clearing_gap, trail_gap) = match kind {
            Kind::Tree => (9.5, width + 3.6),
            _ if small => (self.layout.clearing.radius_m + 0.6, width * 0.85),
            _ => (7.5, width + 1.5),
        };
        if at.abs().max_element() > self.layout.half_extent_m - edge
            || clearing < clearing_gap
            || trail < trail_gap
        {
            return false;
        }
        self.props.iter().all(|prop| {
            let separation = match (kind, prop.kind) {
                (Kind::Tree, Kind::Tree) => 2.8,
                _ if small => 0.35,
                (_, Kind::Grass | Kind::Fern) => 0.35,
                _ => 0.9,
            };
            at.distance_squared(prop.at.into()) >= separation * separation
        })
    }
}

/// Apply each prop's shadow and draw-distance policy to its model meshes as they spawn.
pub(super) fn apply_presentation(
    mut commands: Commands,
    added: Query<Entity, Added<Mesh3d>>,
    parents: Query<&ChildOf>,
    policies: Query<&PropPresentation>,
) {
    for entity in &added {
        let Some(policy) = parents
            .iter_ancestors(entity)
            .find_map(|ancestor| policies.get(ancestor).ok())
        else {
            continue;
        };
        let mut mesh = commands.entity(entity);
        if !policy.shadows {
            mesh.insert(NotShadowCaster);
        }
        if let Some(end) = policy.visible_until {
            mesh.insert(VisibilityRange {
                start_margin: 0.0..0.0,
                end_margin: (end - 6.0)..end,
                use_aabb: false,
            });
        }
    }
}

impl Layout {
    fn validate(&self) -> Result<(), String> {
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

fn ease(value: f32) -> f32 {
    let t = value.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn segment_distance_sq(point: Vec2, start: Vec2, end: Vec2) -> f32 {
    let step = end - start;
    let fraction =
        ((point - start).dot(step) / step.length_squared().max(f32::EPSILON)).clamp(0.0, 1.0);
    point.distance_squared(start + fraction * step)
}

fn distance_to_path(points: &[Vec2], at: Vec2) -> f32 {
    points
        .windows(2)
        .map(|pair| segment_distance_sq(at, pair[0], pair[1]))
        .fold(f32::INFINITY, f32::min)
        .sqrt()
}

fn entering_sphere(start: Vec3, ray: Vec3) -> Option<f32> {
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

fn smooth_path(points: &[[f32; 2]]) -> Vec<Vec2> {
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

struct Seed(u64);

impl Seed {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1_u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c022_scene_approach_is_clear_but_a_sweep_cannot_tunnel_through_a_tree() {
        let forest = Forest::load().unwrap();
        assert!(forest.clear_line(forest.start(), forest.target()));
        assert!(!forest.walkable(Vec2::new(-13.0, 1.5), Vec2::new(-10.0, 1.5), 0.36));
        assert!(!forest.walkable(Vec2::new(47.0, 0.0), Vec2::new(48.0, 0.0), 0.36));
    }

    #[test]
    fn c022_camera_stops_above_terrain() {
        let forest = Forest::load().unwrap();
        let at = forest.start();
        let focus = Vec3::new(at.x, 1.1, at.y);
        let underground = Vec3::new(at.x, -0.5, at.y);
        let resolved = forest.camera_position(focus, underground);
        assert!(resolved.y > forest.height(at.x, at.y) + 0.25);
        assert_eq!((resolved.x, resolved.z), (at.x, at.y));
    }
}
