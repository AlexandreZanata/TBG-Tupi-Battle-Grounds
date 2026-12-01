//! Offline prototype forest Bevy scene setup, terrain spawn, and camera raycast clearance.

use bevy::{
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap},
    prelude::*,
};

use super::super::camera;
use super::Forest;
use super::geometry::training_target;
use super::schema::{Kind, entering_sphere};
use super::terrain;
use crate::assets::AssetId;
use crate::scenery::statics;

impl Forest {
    pub(in crate::prototype) fn camera_position(&self, focus: Vec3, desired: Vec3) -> Vec3 {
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

    pub(in crate::prototype) fn spawn(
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
        let mut placements = Vec::with_capacity(self.props.len());
        for (index, prop) in self.props.iter().enumerate() {
            let choices = self.layout.assets.of(prop.kind);
            let Some(id) = AssetId::parse(&choices[index % choices.len()]) else {
                continue;
            };
            let [x, z] = prop.at;
            placements.push(statics::Placement {
                id,
                transform: Transform::from_xyz(x, self.height(x, z) - 0.04, z)
                    .with_rotation(Quat::from_rotation_y(prop.yaw))
                    .with_scale(Vec3::splat(prop.scale)),
                presentation: prop.kind.presentation(),
            });
        }
        commands.insert_resource(statics::StaticProps::new(placements));
        commands.insert_resource(ClearColor(camera::HAZE));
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
}
