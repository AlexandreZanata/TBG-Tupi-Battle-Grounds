//! A single ground-relative move confirmation shared by right-clicks and both charts.

use crate::game::{Session, orders::Orders, world_dressing::Dressing};
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};

const LIFETIME: f32 = 0.44;

#[derive(Component)]
pub(super) struct Destination;

pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Four inward-facing leaves. Vertex tint keeps the spine legible on pale soil.
    let mut points = Vec::with_capacity(24);
    let mut colors = Vec::with_capacity(24);
    for quarter in 0..4 {
        let turn = Quat::from_rotation_y(quarter as f32 * std::f32::consts::FRAC_PI_2);
        for (x, z, color) in [
            (0., 0.19, [0.86, 1., 0.65, 1.]),
            (-0.23, 0.83, [0.055, 0.52, 0.24, 1.]),
            (0., 0.61, [0.24, 0.95, 0.47, 1.]),
            (0., 0.19, [0.86, 1., 0.65, 1.]),
            (0., 0.61, [0.24, 0.95, 0.47, 1.]),
            (0.23, 0.83, [0.13, 0.76, 0.31, 1.]),
        ] {
            points.push((turn * Vec3::new(x, 0., z)).to_array());
            colors.push(color);
        }
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_computed_flat_normals();
    commands.spawn((
        Destination,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        })),
        bevy::light::NotShadowCaster,
        Visibility::Hidden,
    ));
}

fn pulse(age: f32) -> Option<(f32, f32)> {
    if !(0.0..LIFETIME).contains(&age) {
        return None;
    }
    let t = age / LIFETIME;
    Some((0.47 + 0.69 * (1. - t).powi(2), (1. - t * t).min(0.98)))
}

pub(super) fn update(
    session: Res<Session>,
    orders: Res<Orders>,
    terrain: Res<Dressing>,
    marker: Single<
        (
            &mut Transform,
            &mut Visibility,
            &MeshMaterial3d<StandardMaterial>,
        ),
        With<Destination>,
    >,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (mut transform, mut visibility, handle) = marker.into_inner();
    let Some((at, (size, opacity))) = orders.marker.and_then(|(at, start)| {
        pulse(session.clock.elapsed().saturating_sub(start).as_secs_f32()).map(|p| (at, p))
    }) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    let point = Vec2::new(at.x_cm as f32, at.z_cm as f32) * 0.01;
    transform.translation = Vec3::new(
        point.x,
        terrain.height_at(point).unwrap_or(0.) + 0.055,
        point.y,
    );
    transform.scale = Vec3::splat(size);
    visibility.set_if_neq(Visibility::Visible);
    if let Some(mut material) = materials.get_mut(handle) {
        material.base_color.set_alpha(opacity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn click_contracts_and_fades_then_disappears() {
        let first = pulse(0.).unwrap();
        let last = pulse(LIFETIME - 0.001).unwrap();
        assert!(first.0 > last.0 && first.1 > last.1 && last.1 < 0.01);
        assert!(pulse(LIFETIME).is_none());
    }
}
