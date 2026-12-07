//! Footprint instances (`ADR-0067` §7): one shared procedural print mesh and a handful of shared
//! unlit blue materials (opacity steps for the subtle and bright styles), drawn by a bounded pool
//! of entities spawned on first use. The pool is written only when the prints change.

use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};

use super::footprints::Print;
use crate::game::{chronicles::prefs::TrailMode, world_dressing::Dressing};

/// Prints drawn at most: the longest trail at the print spacing.
pub(super) const POOL: usize = 84;
const STEPS: usize = 5;
/// Height of a print above the ground, in metres.
const LIFT_M: f32 = 0.035;

#[derive(Component)]
pub(in crate::game) struct FootPrint;

#[derive(Default)]
pub(super) struct PrintPool {
    art: Option<(Handle<Mesh>, [[Handle<StandardMaterial>; STEPS]; 2])>,
    entities: Vec<Entity>,
    shown: usize,
}

/// A bare foot, heel at the origin and toes towards +X, flat on the ground plane.
fn foot_mesh() -> Mesh {
    // Sole outline: a narrow heel widening to the ball of the foot, then a rounded toe edge.
    let outline: [[f32; 2]; 12] = [
        [0.00, 0.000],
        [0.02, 0.034],
        [0.08, 0.040],
        [0.15, 0.048],
        [0.21, 0.052],
        [0.25, 0.040],
        [0.27, 0.010],
        [0.26, -0.020],
        [0.21, -0.040],
        [0.14, -0.036],
        [0.07, -0.034],
        [0.02, -0.030],
    ];
    let centre = [0.13_f32, 0.004];
    let mut positions = vec![[centre[0], 0., centre[1]]];
    positions.extend(outline.iter().map(|[x, z]| [*x, 0., *z]));
    let n = outline.len() as u32;
    let mut indices = Vec::with_capacity(outline.len() * 3);
    for i in 0..n {
        indices.extend([0, 1 + i, 1 + (i + 1) % n]);
    }
    let count = positions.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; count])
    .with_inserted_indices(bevy::mesh::Indices::U32(indices))
}

fn material(alpha: f32, glow: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(0.42, 0.74, 1.0, alpha),
        emissive: LinearRgba::rgb(0.18 * glow, 0.46 * glow, 1.0 * glow),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    }
}

fn step(fade: f32) -> usize {
    ((fade.clamp(0., 1.) * (STEPS - 1) as f32).round() as usize).min(STEPS - 1)
}

/// Lay the prints on the ground, spawning pool entities the first time they are needed.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply(
    commands: &mut Commands,
    pool: &mut PrintPool,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    ground: &Dressing,
    prints: &[Print],
    mode: TrailMode,
    transforms: &mut Query<
        (
            &mut Transform,
            &mut Visibility,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        With<FootPrint>,
    >,
) {
    let used = prints.len().min(POOL);
    if used > 0 && pool.art.is_none() {
        let mesh = meshes.add(foot_mesh());
        let subtle = std::array::from_fn(|i| {
            materials.add(material(0.10 + 0.30 * i as f32 / (STEPS - 1) as f32, 0.35))
        });
        let bright = std::array::from_fn(|i| {
            materials.add(material(0.20 + 0.65 * i as f32 / (STEPS - 1) as f32, 1.0))
        });
        pool.art = Some((mesh, [subtle, bright]));
    }
    let Some((mesh, sets)) = pool.art.clone() else {
        return;
    };
    let set = usize::from(mode == TrailMode::Bright);
    let placed = |print: &Print| {
        let height = ground.height_at(print.at).unwrap_or(0.) + LIFT_M;
        let side = if print.left { 1. } else { -1. };
        Transform::from_xyz(print.at.x, height, print.at.y)
            .with_rotation(Quat::from_rotation_y(-print.heading))
            .with_scale(Vec3::new(1., 1., side))
    };
    for (index, print) in prints.iter().take(used).enumerate() {
        let wanted = &sets[set][step(print.fade)];
        let Some(id) = pool.entities.get(index) else {
            let id = commands
                .spawn((
                    FootPrint,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(wanted.clone()),
                    placed(print),
                    Visibility::Visible,
                    bevy::light::NotShadowCaster,
                ))
                .id();
            pool.entities.push(id);
            continue;
        };
        if let Ok((mut transform, mut visibility, mut handle)) = transforms.get_mut(*id) {
            transform.set_if_neq(placed(print));
            visibility.set_if_neq(Visibility::Visible);
            if handle.0 != *wanted {
                handle.0 = wanted.clone();
            }
        }
    }
    for id in pool.entities.iter().skip(used) {
        if let Ok((_, mut visibility, _)) = transforms.get_mut(*id) {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
    pool.shown = used;
}

impl PrintPool {
    pub(super) fn shown(&self) -> bool {
        self.shown > 0
    }
}
