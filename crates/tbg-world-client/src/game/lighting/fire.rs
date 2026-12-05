//! Shared procedural fire, ember, and window surfaces for fixed city fixtures.

use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use super::{Conditions, Emitter, FixtureKind, IGNITION_GROUPS};
use crate::game::{
    GameFrame,
    scene::WorldCamera,
    settings::{SettingsState, quality::Detail},
};

pub(super) type FireMaterial = ExtendedMaterial<StandardMaterial, FireSurface>;

#[derive(Asset, Reflect, AsBindGroup, Clone, Debug, Default)]
pub(super) struct FireSurface {
    // Night/emitter strength, mode, phase group, and graphics detail.
    #[uniform(100)]
    light: Vec4,
    // Wind X/Z, rainfall, and fog density from the current climate projection.
    #[uniform(101)]
    weather: Vec4,
}

impl MaterialExtension for FireSurface {
    fn fragment_shader() -> ShaderRef {
        "shaders/lunar_fire.wesl".into()
    }
}

const KINDS: [FixtureKind; 4] = [
    FixtureKind::Lantern,
    FixtureKind::Hearth,
    FixtureKind::Kiln,
    FixtureKind::Window,
];

#[derive(Resource)]
pub(super) struct FireAssets {
    quad: Handle<Mesh>,
    surfaces: [[Handle<FireMaterial>; IGNITION_GROUPS]; KINDS.len()],
}

impl FireAssets {
    pub(super) fn spawn(
        &self,
        commands: &mut Commands,
        root: Entity,
        emitter: Emitter,
        rotation: Quat,
    ) {
        let kind = emitter.kind;
        let (width, height) = match kind {
            FixtureKind::Lantern => (0.35, 0.53),
            FixtureKind::Hearth => (1.45, 1.50),
            FixtureKind::Kiln => (1.05, 1.15),
            FixtureKind::Window => (0.72, 0.68),
        };
        let origin = if kind == FixtureKind::Window {
            emitter.origin
        } else {
            emitter.origin + Vec3::Y * (height * emitter.scale * 0.5)
        };
        commands.spawn((
            Name::new("City fire surface"),
            emitter,
            Mesh3d(self.quad.clone()),
            MeshMaterial3d(self.surfaces[kind as usize][emitter.group].clone()),
            Transform::from_translation(origin)
                .with_rotation(rotation)
                .with_scale(Vec3::new(width, height, 1.0) * emitter.scale),
            Visibility::Hidden,
            NotShadowCaster,
            NotShadowReceiver,
            ChildOf(root),
        ));
    }
}

pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FireMaterial>>,
) {
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    let surfaces = std::array::from_fn(|_| {
        std::array::from_fn(|_| {
            materials.add(FireMaterial {
                base: StandardMaterial {
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    unlit: true,
                    ..default()
                },
                extension: FireSurface::default(),
            })
        })
    });
    commands.insert_resource(FireAssets { quad, surfaces });
}

pub(super) fn update(
    frame: Res<GameFrame>,
    settings: Res<SettingsState>,
    assets: Res<FireAssets>,
    mut materials: ResMut<Assets<FireMaterial>>,
    camera: Query<&GlobalTransform, With<WorldCamera>>,
    mut surfaces: Query<(&Emitter, &mut Transform, &mut Visibility)>,
) {
    if surfaces.is_empty() {
        return;
    }
    let Ok(camera) = camera.single() else { return };
    let conditions = Conditions::at(&frame);
    let quality = match settings.detail {
        Detail::Low => 0.0,
        Detail::Medium => 1.0,
        Detail::High => 2.0,
        Detail::Ultra => 3.0,
    };
    let weather = conditions
        .wind
        .extend(conditions.rainfall)
        .extend(conditions.fog);
    for (emitter, mut transform, mut visibility) in &mut surfaces {
        let strength = conditions.strength(emitter.kind, emitter.group);
        let toward_eye = camera.translation() - transform.translation;
        let range = if emitter.kind == FixtureKind::Window {
            72.0
        } else {
            52.0
        };
        let active = strength > 0.002 && toward_eye.length_squared() <= range * range;
        let next = if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
        if !active {
            continue;
        }
        if emitter.kind != FixtureKind::Window {
            let rotation = Quat::from_rotation_y(toward_eye.x.atan2(toward_eye.z));
            if transform.rotation != rotation {
                transform.rotation = rotation;
            }
        }
        let handle = &assets.surfaces[emitter.kind as usize][emitter.group];
        let light = Vec4::new(
            strength,
            emitter.kind as u8 as f32,
            emitter.group as f32,
            quality,
        );
        if materials
            .get(handle)
            .is_some_and(|m| m.extension.light != light || m.extension.weather != weather)
            && let Some(mut material) = materials.get_mut(handle)
        {
            material.extension = FireSurface { light, weather };
        }
    }
}
