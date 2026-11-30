//! Gizmo overlays: ground reference, world axes, skeletons and sockets.

use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;

use super::subject::LabState;
use crate::assets::ResolvedSockets;

/// Skeleton and socket lines draw over the model; the ground grid stays depth-tested.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub(super) struct OnTop;

pub(super) fn setup(mut store: ResMut<GizmoConfigStore>) {
    store.config_mut::<OnTop>().0.depth_bias = -1.0;
}

pub(super) fn draw(
    mut gizmos: Gizmos,
    mut overlay: Gizmos<OnTop>,
    state: Res<LabState>,
    skinned: Query<&SkinnedMesh>,
    transforms: Query<&GlobalTransform>,
    parents: Query<&ChildOf>,
    sockets: Query<&ResolvedSockets>,
) {
    // One-meter ground grid and world axes: X red, Y green, Z blue.
    let grid = Color::srgb(0.28, 0.31, 0.36);
    for step in -5..=5 {
        let offset = step as f32;
        gizmos.line(
            Vec3::new(offset, 0.0, -5.0),
            Vec3::new(offset, 0.0, 5.0),
            grid,
        );
        gizmos.line(
            Vec3::new(-5.0, 0.0, offset),
            Vec3::new(5.0, 0.0, offset),
            grid,
        );
    }
    gizmos.line(Vec3::ZERO, Vec3::X, Color::srgb(0.9, 0.2, 0.2));
    gizmos.line(Vec3::ZERO, Vec3::Y, Color::srgb(0.2, 0.8, 0.2));
    gizmos.line(Vec3::ZERO, Vec3::Z, Color::srgb(0.25, 0.45, 1.0));

    if state.show_skeleton {
        for skin in &skinned {
            for joint in &skin.joints {
                let Ok(parent) = parents.get(*joint).map(ChildOf::parent) else {
                    continue;
                };
                if let (true, Ok(from), Ok(to)) = (
                    skin.joints.contains(&parent),
                    transforms.get(parent),
                    transforms.get(*joint),
                ) {
                    overlay.line(
                        from.translation(),
                        to.translation(),
                        Color::srgb(1.0, 0.85, 0.2),
                    );
                }
            }
        }
    }
    if state.show_sockets {
        for resolved in &sockets {
            for socket in resolved.entities.values() {
                if let Ok(transform) = transforms.get(*socket) {
                    overlay.axes(*transform, 0.25);
                }
            }
        }
    }
}

/// Show the loaded topology of the first unskinned subject without requiring
/// a backend polygon mode. Skinned geometry needs post-deformation vertices.
pub(super) fn draw_wireframe(
    mut gizmos: Gizmos<OnTop>,
    state: Res<LabState>,
    children: Query<&Children>,
    surfaces: Query<(&Mesh3d, &GlobalTransform), Without<SkinnedMesh>>,
    meshes: Res<Assets<Mesh>>,
) {
    if !state.show_wireframe {
        return;
    }
    let Some(&subject) = state.subjects.first() else {
        return;
    };
    let color = Color::srgb(0.33, 0.79, 0.90);
    for entity in children.iter_descendants(subject) {
        let Ok((handle, transform)) = surfaces.get(entity) else {
            continue;
        };
        let Some(mesh) = meshes.get(&handle.0) else {
            continue;
        };
        for triangle in static_triangles(mesh) {
            let [a, b, c] = triangle.map(|point| transform.transform_point(Vec3::from(point)));
            gizmos.linestrip([a, b, c, a], color);
        }
    }
}

fn static_triangles(mesh: &Mesh) -> impl Iterator<Item = [[f32; 3]; 3]> + '_ {
    use bevy::mesh::VertexAttributeValues;

    let positions = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(points)) => points.as_slice(),
        _ => &[],
    };
    let mut indices = mesh
        .indices()
        .into_iter()
        .flat_map(|indices| indices.iter());
    // The ART-010 creature ceiling bounds this explicit inspection overlay.
    std::iter::from_fn(move || {
        let a = indices.next()?;
        let b = indices.next()?;
        let c = indices.next()?;
        Some([*positions.get(a)?, *positions.get(b)?, *positions.get(c)?])
    })
    .take(10_000)
}
