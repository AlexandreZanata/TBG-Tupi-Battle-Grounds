//! A two-sided veiled threshold and inset jewel glints per biome look, sharing GPU time and stable material handles.

use super::catalog::Look;
use bevy::{
    light::{NotShadowCaster, PointLight},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use std::collections::HashMap;

pub(super) type Energy = ExtendedMaterial<StandardMaterial, Surface>;
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
pub(super) struct Surface {
    /// Strength, surface kind (veil or jewel), veil shape code, reserved.
    #[uniform(100)]
    tuning: Vec4,
    /// Veil width and height in metres, mote density, mote rise in metres per second.
    #[uniform(101)]
    size: Vec4,
    /// Shaded and lit ends of the biome's blue/cyan ramp.
    #[uniform(102)]
    deep: Vec4,
    #[uniform(103)]
    bright: Vec4,
}
impl MaterialExtension for Surface {
    fn fragment_shader() -> ShaderRef {
        "shaders/ancestral_gateway.wesl".into()
    }
}

/// Visual intensity tier of a gateway's veil, jewels and road glow.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Intensity {
    Active = 0,
    Approaching = 1,
    InTransit = 2,
}

/// The meshes and the three strengths (resting, approached, surging in transit) of each look.
struct Set {
    veil_mesh: Handle<Mesh>,
    core_meshes: Vec<Handle<Mesh>>,
    veil: [Handle<Energy>; 3],
    core: [Handle<Energy>; 3],
}

#[derive(Resource)]
pub(super) struct Surfaces(HashMap<&'static str, Set>);

pub(super) fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Energy>>,
) {
    let sets = super::catalog::looks()
        .map(|(name, look)| {
            let mut tiers = |kind: f32| {
                [0.78, 1.14, 1.68].map(|power| {
                    materials.add(ExtendedMaterial {
                        base: StandardMaterial {
                            base_color: Color::WHITE,
                            alpha_mode: AlphaMode::Blend,
                            cull_mode: None,
                            unlit: true,
                            ..default()
                        },
                        extension: Surface {
                            tuning: Vec4::new(power, kind, look.veil.shape.code(), 0.),
                            size: Vec4::new(
                                look.veil.size[0],
                                look.veil.size[1],
                                look.motes.density,
                                look.motes.rise_m,
                            ),
                            deep: Vec3::from_array(look.palette.deep).extend(1.),
                            bright: Vec3::from_array(look.palette.bright).extend(1.),
                        },
                    })
                })
            };
            let set = Set {
                veil_mesh: meshes.add(Rectangle::new(look.veil.size[0], look.veil.size[1])),
                core_meshes: look
                    .jewels
                    .iter()
                    .map(|jewel| meshes.add(Rectangle::new(jewel.size[0], jewel.size[1])))
                    .collect(),
                veil: tiers(0.),
                core: tiers(1.),
            };
            (name, set)
        })
        .collect();
    commands.insert_resource(Surfaces(sets));
}

#[derive(Component)]
pub(super) enum Layer {
    Veil,
    Core,
}

/// The single light a portal casts on its road while its energy is shown.
#[derive(Component)]
pub(super) struct Glow {
    pub(super) base_lumens: f32,
}

pub(super) fn spawn(
    commands: &mut Commands,
    parent: Entity,
    surfaces: &Surfaces,
    name: &str,
    look: &Look,
) {
    let Some(set) = surfaces.0.get(name) else {
        return;
    };
    commands.spawn((
        Layer::Veil,
        Mesh3d(set.veil_mesh.clone()),
        MeshMaterial3d(set.veil[0].clone()),
        Transform::from_translation(Vec3::from_array(look.veil.at)),
        Visibility::Hidden,
        NotShadowCaster,
        ChildOf(parent),
    ));
    for (jewel, mesh) in look.jewels.iter().zip(&set.core_meshes) {
        commands.spawn((
            Layer::Core,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(set.core[0].clone()),
            Transform::from_translation(Vec3::from_array(jewel.at)),
            Visibility::Hidden,
            NotShadowCaster,
            ChildOf(parent),
        ));
    }
    let glow = &look.light;
    commands.spawn((
        Glow {
            base_lumens: glow.lumens,
        },
        PointLight {
            color: Color::linear_rgb(glow.color[0], glow.color[1], glow.color[2]),
            intensity: glow.lumens,
            range: glow.range_m,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0., glow.height_m, 1.4),
        Visibility::Hidden,
        ChildOf(parent),
    ));
}

impl Surfaces {
    pub(super) fn handle(
        &self,
        look: &str,
        layer: &Layer,
        intensity: Intensity,
    ) -> &Handle<Energy> {
        let set = &self.0[look];
        let tiers = match layer {
            Layer::Veil => &set.veil,
            Layer::Core => &set.core,
        };
        &tiers[intensity as usize]
    }
}
