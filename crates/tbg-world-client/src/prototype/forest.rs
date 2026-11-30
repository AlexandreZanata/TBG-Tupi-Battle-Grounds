//! Authored forest layout, simplified collision and shared static presentation.

mod geometry;

use std::f32::consts::TAU;

use bevy::prelude::*;
use serde::Deserialize;

use self::geometry::{ground, path, prop_mesh, training_pad, training_target};

const SOURCE: &str = include_str!("../../../../content/prototype/ancestral_forest.json");
const TARGET_RADIUS: f32 = 0.48;

#[derive(Resource)]
pub(super) struct Forest {
    layout: Layout,
    trail: Vec<Vec2>,
    props: Vec<Prop>,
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
}

impl Kind {
    const ALL: [Self; 5] = [Self::Tree, Self::Rock, Self::Shrub, Self::Fern, Self::Grass];

    fn collider(self) -> f32 {
        match self {
            Self::Tree => 0.32,
            Self::Rock => 0.76,
            _ => 0.0,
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
        ground * ease(flat_distance / 5.0) + ridge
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
            let (elevation, radii) = match prop.kind {
                Kind::Tree => (4.9, Vec3::new(1.85, 1.25, 1.85)),
                Kind::Rock => (0.54, Vec3::new(0.96, 0.71, 0.83)),
                _ => continue,
            };
            let center = Vec3::new(x, self.height(x, z) + elevation * scale, z);
            let radii = radii * scale + Vec3::splat(0.20);
            if let Some(hit) = entering_sphere((focus - center) / radii, ray / radii) {
                fraction = fraction.min((hit - 0.03).max(0.06));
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
        // Vertex colors carry the local palette so every terrain piece,
        // prop instance and target can share a single material.
        let material = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.97,
            reflectance: 0.14,
            ..default()
        });
        let models = Kind::ALL.map(|kind| meshes.add(prop_mesh(kind)));
        for mesh in [ground(self), path(self), training_pad(self)] {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
            ));
        }
        let target = self.target();
        commands.spawn((
            Name::new("Training totem"),
            Mesh3d(meshes.add(training_target())),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(target.x, self.height(target.x, target.y), target.y),
        ));
        for prop in &self.props {
            let [x, z] = prop.at;
            commands.spawn((
                Mesh3d(models[prop.kind as usize].clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_xyz(x, self.height(x, z), z)
                    .with_rotation(Quat::from_rotation_y(prop.yaw))
                    .with_scale(Vec3::splat(prop.scale)),
            ));
        }
        commands.insert_resource(ClearColor(Color::srgb(0.30, 0.43, 0.39)));
        commands.insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.77, 0.87, 1.0),
            brightness: 370.0,
            ..default()
        });
        commands.spawn((
            DirectionalLight {
                color: Color::srgb(1.0, 0.91, 0.73),
                illuminance: 3_900.0,
                ..default()
            },
            Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, -0.75, -0.9, 0.0)),
        ));
    }

    fn scatter(&mut self) {
        let mut random = Seed(self.layout.seed);
        for grove in &self.layout.groves {
            let center = Vec2::from_array(grove.center);
            for index in 0..(grove.trees + grove.understory) {
                let kind = if index < grove.trees {
                    Kind::Tree
                } else {
                    let choices = [Kind::Rock, Kind::Shrub, Kind::Fern, Kind::Grass];
                    choices[index as usize % choices.len()]
                };
                let scale = 0.72 + random.unit() * 0.62;
                for _ in 0..12 {
                    let angle = random.unit() * TAU;
                    let distance = random.unit().sqrt() * grove.radius_m;
                    let at = center + Vec2::from_angle(angle) * distance;
                    if at.abs().max_element() > self.layout.half_extent_m - 1.8
                        || at.distance(Vec2::from_array(self.layout.clearing.center)) < 7.5
                        || distance_to_path(&self.trail, at) < self.layout.trail_half_width_m + 1.5
                        || self.props.iter().any(|prop| {
                            let separation =
                                if matches!(kind, Kind::Tree) && matches!(prop.kind, Kind::Tree) {
                                    2.8
                                } else {
                                    0.7
                                };
                            at.distance_squared(prop.at.into()) < separation * separation
                        })
                    {
                        continue;
                    }
                    self.props.push(Prop {
                        kind,
                        at: at.to_array(),
                        scale,
                        yaw: random.unit() * TAU,
                    });
                    break;
                }
            }
        }
    }
}

impl Layout {
    fn validate(&self) -> Result<(), String> {
        if self.version != 1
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
        assert!(!forest.walkable(Vec2::new(-8.0, 1.3), Vec2::new(-5.0, 1.3), 0.36,));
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
