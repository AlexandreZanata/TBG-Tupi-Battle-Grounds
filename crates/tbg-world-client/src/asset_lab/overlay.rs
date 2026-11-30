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
