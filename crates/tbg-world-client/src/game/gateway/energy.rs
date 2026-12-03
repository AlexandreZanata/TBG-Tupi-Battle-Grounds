//! A two-sided veiled threshold and two inset jewel glints, sharing GPU time and stable material handles.

use bevy::{
    light::NotShadowCaster,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

pub(super) type Energy = ExtendedMaterial<StandardMaterial, Surface>;
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
pub(super) struct Surface {
    /// Strength, surface kind (veil or jewel), reserved, reserved.
    #[uniform(100)]
    tuning: Vec4,
}
impl MaterialExtension for Surface {
    fn fragment_shader() -> ShaderRef {
        "shaders/ancestral_gateway.wesl".into()
    }
}

#[derive(Resource)]
pub(super) struct Surfaces {
    veil_mesh: Handle<Mesh>,
    core_mesh: Handle<Mesh>,
    veil: [Handle<Energy>; 2],
    core: [Handle<Energy>; 2],
}
pub(super) fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Energy>>,
) {
    let mut pair = |kind| {
        [0.73, 1.06].map(|power| {
            materials.add(ExtendedMaterial {
                base: StandardMaterial {
                    base_color: Color::WHITE,
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    unlit: true,
                    ..default()
                },
                extension: Surface {
                    tuning: Vec4::new(power, kind, 0., 0.),
                },
            })
        })
    };
    commands.insert_resource(Surfaces {
        veil_mesh: meshes.add(Rectangle::new(10.24, 5.80)),
        core_mesh: meshes.add(Rectangle::new(0.60, 0.76)),
        veil: pair(0.),
        core: pair(1.),
    });
}
#[derive(Component)]
pub(super) enum Layer {
    Veil,
    Core,
}

pub(super) fn spawn(commands: &mut Commands, parent: Entity, assets: &Surfaces) {
    for (layer, mesh, handle, at) in [
        (
            Layer::Veil,
            &assets.veil_mesh,
            &assets.veil[0],
            Vec3::new(0., 3.00, 0.),
        ),
        (
            Layer::Core,
            &assets.core_mesh,
            &assets.core[0],
            Vec3::new(-5.35, 3.24, 0.95),
        ),
        (
            Layer::Core,
            &assets.core_mesh,
            &assets.core[0],
            Vec3::new(5.50, 2.78, 0.95),
        ),
    ] {
        commands.spawn((
            layer,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(handle.clone()),
            Transform::from_translation(at),
            Visibility::Hidden,
            NotShadowCaster,
            ChildOf(parent),
        ));
    }
}
impl Surfaces {
    pub(super) fn handle(&self, layer: &Layer, approaching: bool) -> &Handle<Energy> {
        let pair = match layer {
            Layer::Veil => &self.veil,
            Layer::Core => &self.core,
        };
        &pair[usize::from(approaching)]
    }
}
