//! Shared analytical pond materials reflect both celestial lights in the existing pass.

use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use super::scene::CelestialLight;

pub(super) type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterSurface>;

const SHADER: &str = "shaders/water.wesl";

#[derive(Clone, Copy, Debug, ShaderType, Reflect)]
pub(super) struct WaterParams {
    /// Deep pond center linear RGB + ripple normal strength in `w`.
    pub deep_color: Vec4,
    /// Shallow muddy shore linear RGB + animation speed in `w`.
    pub shallow_color: Vec4,
    /// Reflected open sky linear RGB + wispy cloud intensity in `w`.
    pub sky_color: Vec4,
    sun: Vec4,
    moon: Vec4,
    moon_color: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(super) struct WaterSurface {
    #[uniform(100)]
    pub params: WaterParams,
}

impl MaterialExtension for WaterSurface {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub(super) struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default())
            .add_systems(Startup, setup)
            .add_systems(PostUpdate, reflect_celestial_light);
    }
}

/// Reuse the two depth palettes for every pond and across passages.
#[derive(Resource)]
pub(super) struct WaterMaterials {
    pond: Handle<WaterMaterial>,
    wallow: Handle<WaterMaterial>,
}

impl WaterMaterials {
    pub(super) fn shore(&self, muddy: bool) -> Handle<WaterMaterial> {
        if muddy {
            self.wallow.clone()
        } else {
            self.pond.clone()
        }
    }
}

fn setup(mut commands: Commands, mut materials: ResMut<Assets<WaterMaterial>>) {
    commands.insert_resource(WaterMaterials {
        pond: materials.add(pond_material(false)),
        wallow: materials.add(pond_material(true)),
    });
}

fn reflect_celestial_light(
    lighting: Res<CelestialLight>,
    shared: Res<WaterMaterials>,
    mut materials: ResMut<Assets<WaterMaterial>>,
) {
    if !lighting.is_changed() {
        return;
    }
    let sun = lighting.sun_direction.extend(lighting.sun_strength);
    let moon = lighting.moon_direction.extend(lighting.moon_strength);
    let moon_color = lighting.moon_color.extend(0.0);
    for handle in [&shared.pond, &shared.wallow] {
        let Some(existing) = materials.get(handle) else {
            continue;
        };
        let old = existing.extension.params;
        if old.sun == sun && old.moon == moon && old.moon_color == moon_color {
            continue;
        }
        if let Some(mut material) = materials.get_mut(handle) {
            material.extension.params.sun = sun;
            material.extension.params.moon = moon;
            material.extension.params.moon_color = moon_color;
        }
    }
}

fn pond_material(wallow: bool) -> WaterMaterial {
    ExtendedMaterial {
        base: StandardMaterial {
            base_color: Color::srgba(0.10, 0.22, 0.28, 0.92),
            perceptual_roughness: 0.07,
            reflectance: 0.72,
            alpha_mode: AlphaMode::Blend,
            ..default()
        },
        extension: WaterSurface {
            params: WaterParams {
                deep_color: if wallow {
                    Vec4::new(0.058, 0.072, 0.036, 0.82)
                } else {
                    Vec4::new(0.008, 0.058, 0.052, 1.18)
                },
                shallow_color: if wallow {
                    Vec4::new(0.125, 0.088, 0.044, 0.48)
                } else {
                    Vec4::new(0.140, 0.125, 0.062, 0.78)
                },
                sky_color: Vec4::new(0.26, 0.44, 0.58, 0.46),
                sun: Vec3::Y.extend(1.0),
                moon: Vec3::NEG_Y.extend(0.0),
                moon_color: Vec4::ONE,
            },
        },
    }
}
