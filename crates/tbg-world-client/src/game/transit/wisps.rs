//! The luminous energy mass and converging motes of an Ancestral Materialization (ADR-0061):
//! one GPU-procedural billboard mesh per travelling avatar, drawn from a per-profile budget
//! shared across simultaneous travellers, plus an optional profile-gated dynamic cyan glow.
//!
//! Each energy-core lobe and particle is a pure function of progress and index
//! (`transit_wisps.wesl`), so nothing is simulated per-particle on the CPU or sent on the wire.
//! The quad mesh is shared; each effect owns one small material for its uniforms while it plays,
//! and the number of effects is capped by the drivers (performance rule Q4, bounded exception).

use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
    light::{NotShadowCaster, NotShadowReceiver, PointLight},
    mesh::{Indices, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use super::{
    apply::{Transit, Untouched, traveller_roots},
    dissolve,
};
use crate::game::{
    gateway::Gates,
    riders::Equipped,
    settings::{SettingsState, quality::Detail},
};

pub(super) type WispStd = ExtendedMaterial<StandardMaterial, Wisp>;

/// Most motes one effect can draw: the Ultra budget. Lower profiles light fewer of them.
const MOST: u32 = 768;
/// How far from the traveller a gateway still absorbs their light, in metres.
const REACH_M: f32 = 40.0;
/// The fewest motes an effect keeps when many travellers share the budget.
const LEAST: u32 = 32;
/// Most dynamic glows lit at once (performance rule F9); further effects keep their motes.
const MOST_GLOWS: usize = 3;
/// How often an effect measures the volume of what its traveller wears.
const MEASURE_S: f32 = 0.2;

/// Per-effect parameters of the energy mass and motes (`transit_wisps.wesl`).
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, PartialEq)]
pub(super) struct Wisp {
    /// Progress (0..1), live mote count, effect seed, mote size scale.
    #[uniform(100)]
    state: Vec4,
    /// Half extents of the body + mount volume; `w` is 1.0 while `Preparing` (charging sparks).
    #[uniform(101)]
    body: Vec4,
    /// Offset of the body's centre from the feet; `w` is energy-core intensity scale.
    #[uniform(102)]
    centre: Vec4,
    /// Offset from the feet to where the gateway absorbs the light; `w` says one is known.
    #[uniform(103)]
    pull: Vec4,
    /// The biome's bright colour.
    #[uniform(104)]
    tint: Vec4,
}

impl MaterialExtension for Wisp {
    fn vertex_shader() -> ShaderRef {
        "shaders/transit_wisps.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/transit_wisps.wesl".into()
    }
}

/// The mote cloud and optional dynamic glow of one avatar, a child of its root.
#[derive(Component)]
pub(super) struct Motes {
    material: Handle<WispStd>,
    /// The uniforms the material holds, so an unchanged frame writes nothing.
    shown: Wisp,
    light: Option<Entity>,
    /// Half extents and centre (from the feet) of what the traveller wears, as last measured.
    volume: (Vec3, Vec3),
    measured_s: f32,
}

/// `MOST` camera-facing quads; the particle index rides in the second UV channel.
fn quads() -> Mesh {
    let corners = [[-1.0f32, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let (mut position, mut normal, mut uv, mut index, mut id) =
        (vec![], vec![], vec![], vec![], vec![]);
    for k in 0..MOST {
        for corner in corners {
            position.push([corner[0], corner[1], 0.0]);
            normal.push([0.0, 0.0, 1.0]);
            uv.push([(corner[0] + 1.0) * 0.5, (corner[1] + 1.0) * 0.5]);
            id.push([k as f32, 0.0]);
        }
        let base = k * 4;
        index.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, position)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, id)
    .with_inserted_indices(Indices::U32(index))
}

/// The share of the profile's budget one effect gets while `active` travellers dissolve.
pub(super) fn share(budget: u32, active: usize) -> u32 {
    (budget / u32::try_from(active.max(1)).unwrap_or(1)).clamp(LEAST.min(budget), budget.min(MOST))
}

/// Few motes are drawn larger, so a Low profile still shows a full dissolve.
pub(super) fn size_scale(live: u32) -> f32 {
    (f64::from(MOST) / f64::from(live.max(1))).powf(0.32) as f32
}

/// World-axis extents of everything a traveller wears: body, mount, saddle, armor and weapon.
fn volume(
    root: Entity,
    equipped: Option<&Equipped>,
    feet: Vec3,
    children: &Query<&Children>,
    bounds: &Query<(&Aabb, &GlobalTransform), (With<Mesh3d>, Without<Untouched>)>,
) -> (Vec3, Vec3) {
    let mut found: Option<(Vec3, Vec3)> = None;
    for subroot in traveller_roots(root, equipped).into_iter().flatten() {
        for entity in std::iter::once(subroot).chain(children.iter_descendants(subroot)) {
            let Ok((aabb, global)) = bounds.get(entity) else {
                continue;
            };
            let matrix = global.affine().matrix3.abs();
            let half = matrix * Vec3::from(aabb.half_extents);
            let at = global.transform_point(Vec3::from(aabb.center));
            let (min, max) = (at - half, at + half);
            found = Some(match found {
                Some((low, high)) => (low.min(min), high.max(max)),
                None => (min, max),
            });
        }
    }
    match found {
        Some((min, max)) => {
            let half = ((max - min) * 0.5).clamp(Vec3::splat(0.32), Vec3::new(3.8, 3.2, 3.8));
            (half, (min + max) * 0.5 - feet)
        }
        None => (Vec3::new(0.55, 1.05, 0.55), Vec3::new(0.0, 1.05, 0.0)),
    }
}

fn light_lumens(detail: Detail, amount: f32, charging: bool) -> f32 {
    let profile = match detail {
        Detail::Low => 0.0,
        Detail::Medium => 18_000.0,
        Detail::High => 42_000.0,
        Detail::Ultra => 58_000.0,
    };
    if profile <= 0.0 {
        return 0.0;
    }
    let curve = if charging {
        amount * 0.65
    } else {
        (amount.clamp(0.0, 1.0) * std::f32::consts::PI).sin()
    };
    profile * curve
}

fn core_boost(detail: Detail) -> f32 {
    match detail {
        Detail::Low => 0.85,
        Detail::Medium => 1.0,
        Detail::High => 1.15,
        Detail::Ultra => 1.28,
    }
}

/// Run condition of [`sync`]: an effect plays, or a cloud is still there to remove.
pub(super) fn owed(effects: Query<(), Or<(With<Transit>, With<Motes>)>>) -> bool {
    !effects.is_empty()
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn sync(
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<SettingsState>,
    gates: Gates,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WispStd>>,
    mut cloud: Local<Option<Handle<Mesh>>>,
    roots: Query<(Entity, &GlobalTransform, &Transit, Option<&Equipped>)>,
    children: Query<&Children>,
    bounds: Query<(&Aabb, &GlobalTransform), (With<Mesh3d>, Without<Untouched>)>,
    mut motes: Query<(Entity, &mut Motes, &ChildOf)>,
    mut lights: Query<(&mut PointLight, &mut Transform)>,
) {
    let mut glows = 0;
    for (entity, existing, parent) in &motes {
        if roots
            .get(parent.parent())
            .is_ok_and(|(_, _, fx, _)| !fx.release)
        {
            glows += usize::from(existing.light.is_some());
            continue;
        }
        if let Some(light) = existing.light {
            commands.entity(light).despawn();
        }
        commands.entity(entity).despawn();
    }
    let active = roots.iter().filter(|(_, _, fx, _)| !fx.release).count();
    if active == 0 {
        return;
    }
    let detail = settings.detail;
    let live = share(detail.budget().transit_particles, active);
    let dt = time.delta_secs();
    for (root, global, fx, equipped) in &roots {
        if fx.release {
            continue;
        }
        let feet = global.translation();
        let bright = dissolve::bright(fx.palette);
        let pull = gates
            .nearest_veil(feet, REACH_M)
            .map_or(Vec4::ZERO, |veil| {
                Vec3::new(veil.x - feet.x, 1.75, veil.z - feet.z).extend(1.0)
            });
        let uniforms = |(half, centre): (Vec3, Vec3)| Wisp {
            state: Vec4::new(fx.amount, live as f32, fx.seed as f32, size_scale(live)),
            body: half.extend(if fx.charging { 1.0 } else { 0.0 }),
            centre: centre.extend(core_boost(detail)),
            pull,
            tint: bright.extend(1.0),
        };
        let lumens = light_lumens(detail, fx.amount, fx.charging);
        if let Some((_, mut existing, _)) = motes
            .iter_mut()
            .find(|(_, _, parent)| parent.parent() == root)
        {
            existing.measured_s += dt;
            if existing.measured_s >= MEASURE_S {
                existing.measured_s = 0.0;
                existing.volume = volume(root, equipped, feet, &children, &bounds);
            }
            let wanted = uniforms(existing.volume);
            if existing.shown != wanted {
                if let Some(mut material) = materials.get_mut(&existing.material) {
                    material.extension = wanted.clone();
                }
                existing.shown = wanted;
            }
            if let Some(light_entity) = existing.light
                && let Ok((mut light, mut tf)) = lights.get_mut(light_entity)
            {
                if (light.intensity - lumens).abs() > 1.0 {
                    light.intensity = lumens;
                }
                let color = Color::linear_rgb(bright.x, bright.y, bright.z);
                if light.color != color {
                    light.color = color;
                }
                let toward_gate = if fx.charging || pull.w < 0.5 {
                    0.0
                } else {
                    ((fx.amount - 0.65) / 0.35).clamp(0.0, 1.0)
                };
                let at = existing.volume.1.lerp(pull.truncate(), toward_gate);
                if tf.translation != at {
                    tf.translation = at;
                }
            }
            continue;
        }
        let measured = volume(root, equipped, feet, &children, &bounds);
        let shown = uniforms(measured);
        let material = materials.add(ExtendedMaterial {
            base: StandardMaterial {
                base_color: Color::WHITE,
                alpha_mode: AlphaMode::Add,
                cull_mode: None,
                unlit: true,
                fog_enabled: false,
                ..default()
            },
            extension: shown.clone(),
        });
        let light = (detail != Detail::Low && glows < MOST_GLOWS).then(|| {
            glows += 1;
            commands
                .spawn((
                    Name::new("Ancestral transit glow"),
                    PointLight {
                        color: Color::linear_rgb(bright.x, bright.y, bright.z),
                        intensity: lumens,
                        range: 9.5,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_translation(measured.1),
                    ChildOf(root),
                ))
                .id()
        });
        let mesh = cloud.get_or_insert_with(|| meshes.add(quads())).clone();
        commands.spawn((
            Name::new("Ancestral motes"),
            Motes {
                material: material.clone(),
                shown,
                light,
                volume: measured,
                measured_s: 0.0,
            },
            Untouched,
            Mesh3d(mesh),
            MeshMaterial3d(material),
            NotShadowCaster,
            NotShadowReceiver,
            // The shader places every core lobe and mote in world space.
            Aabb::from_min_max(Vec3::splat(-18.0), Vec3::splat(18.0)),
            Transform::IDENTITY,
            Visibility::Inherited,
            ChildOf(root),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simultaneous_travellers_share_the_profile_budget() {
        assert_eq!(share(384, 1), 384);
        assert_eq!(share(384, 2), 192);
        assert_eq!(share(384, 4), 96);
        assert_eq!(share(384, 200), LEAST);
        assert_eq!(share(96, 1), 96);
        assert_eq!(share(96, 100), LEAST);
        assert!(share(768, 1) <= MOST);
    }

    #[test]
    fn fewer_motes_are_drawn_larger() {
        assert!((size_scale(MOST) - 1.0).abs() < 1e-3);
        assert!(size_scale(96) > size_scale(384));
        assert!(size_scale(32) < 3.5);
    }

    #[test]
    fn the_cloud_mesh_carries_every_index() {
        let mesh = quads();
        assert_eq!(mesh.count_vertices(), (MOST * 4) as usize);
        assert_eq!(mesh.indices().map(Indices::len), Some((MOST * 6) as usize));
    }

    #[test]
    fn dynamic_transit_light_respects_graphics_profiles() {
        assert_eq!(light_lumens(Detail::Low, 0.5, false), 0.0);
        assert!(light_lumens(Detail::Medium, 0.5, false) > 0.0);
        assert!(light_lumens(Detail::High, 0.5, false) > light_lumens(Detail::Medium, 0.5, false));
        assert!(light_lumens(Detail::Ultra, 0.5, false) > light_lumens(Detail::High, 0.5, false));
    }
}
