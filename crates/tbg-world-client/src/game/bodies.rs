//! Body shapes read from each model's bones (ADR-0025): where the mouth is
//! and how far the body reaches. Approach and strike distances, bite styles
//! and the minimap use them, so a large mouth meets a small body and a
//! small mouth meets a large one. Presentation only.

use std::collections::HashMap;

use bevy::prelude::*;

use super::avatar::{AvatarState, AvatarTarget};
use crate::assets::{AssetId, AssetInstance, InstanceState};

/// Flesh around the bones, so a mouth meets skin rather than the skeleton.
const FLESH_M: f32 = 0.12;

/// A body in its own model space at scale 1 (forward is +Z).
#[derive(Clone, Copy, Debug)]
pub(super) struct Shape {
    /// How far in front of the body's center the mouth is.
    pub mouth_forward: f32,
    pub mouth_height: f32,
    pub front: f32,
    pub back: f32,
    pub half_width: f32,
    pub top: f32,
}

impl Shape {
    pub fn scaled(self, scale: f32) -> Self {
        Self {
            mouth_forward: self.mouth_forward * scale,
            mouth_height: self.mouth_height * scale,
            front: self.front * scale,
            back: self.back * scale,
            half_width: self.half_width * scale,
            top: self.top * scale,
        }
    }

    /// Distance from the body's center to its skin, seen from `angle`
    /// radians off its forward axis.
    pub fn radius_toward(self, angle: f32) -> f32 {
        let (sin, cos) = angle.sin_cos();
        let along = if cos >= 0.0 { self.front } else { self.back };
        ((along * cos).powi(2) + (self.half_width * sin).powi(2)).sqrt()
    }
}

#[derive(Resource, Default)]
pub(super) struct Bodies {
    shapes: HashMap<AssetId, Shape>,
    /// Shape, scale, position and yaw of every visible avatar.
    pub by_key: HashMap<(u64, u64), (Shape, f32, Vec3, f32)>,
}

impl Bodies {
    pub fn shape(&self, key: (u64, u64)) -> Option<Shape> {
        self.by_key
            .get(&key)
            .map(|(shape, scale, ..)| shape.scaled(*scale))
    }

    /// Center distance at which `attacker`'s mouth touches `target`'s skin.
    pub fn touch_distance(&self, attacker: (u64, u64), target: (u64, u64)) -> Option<f32> {
        let (shape, scale, from, _) = *self.by_key.get(&attacker)?;
        let (target_shape, target_scale, to, target_yaw) = *self.by_key.get(&target)?;
        let toward = from - to;
        let angle = toward.x.atan2(toward.z) - target_yaw;
        Some(
            shape.scaled(scale).mouth_forward
                + target_shape.scaled(target_scale).radius_toward(angle),
        )
    }
}

/// Measure each model once from its bones, then index every avatar.
pub(super) fn update(
    mut bodies: ResMut<Bodies>,
    avatars: Query<(Entity, &AvatarTarget, &AvatarState, &AssetInstance)>,
    children: Query<&Children>,
    bones: Query<(&Name, &GlobalTransform)>,
    globals: Query<&GlobalTransform>,
) {
    bodies.by_key.clear();
    for (entity, target, state, instance) in &avatars {
        if !bodies.shapes.contains_key(&instance.id)
            && instance.state == InstanceState::Ready
            && let Some(shape) = measure(entity, state.scale, &children, &bones, &globals)
        {
            bodies.shapes.insert(instance.id.clone(), shape);
        }
        if let Some(shape) = bodies.shapes.get(&instance.id).copied() {
            bodies
                .by_key
                .insert(target.key, (shape, state.scale, state.shown, state.yaw));
        }
    }
}

fn measure(
    root: Entity,
    scale: f32,
    children: &Query<&Children>,
    bones: &Query<(&Name, &GlobalTransform)>,
    globals: &Query<&GlobalTransform>,
) -> Option<Shape> {
    let world_to_model = globals.get(root).ok()?.affine().inverse();
    let mut mouth = None;
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for entity in children.iter_descendants(root) {
        let Ok((name, global)) = bones.get(entity) else {
            continue;
        };
        let at = world_to_model.transform_point3(global.translation()) / scale.max(0.01);
        if matches!(name.as_str(), "jaw" | "head") && mouth.is_none_or(|(_, kind)| kind != "jaw") {
            mouth = Some((
                at,
                if name.as_str() == "jaw" {
                    "jaw"
                } else {
                    "head"
                },
            ));
        }
        min = min.min(at);
        max = max.max(at);
    }
    let (mouth, _) = mouth?;
    (max.z > min.z).then(|| Shape {
        mouth_forward: mouth.z + FLESH_M,
        mouth_height: mouth.y,
        front: max.z + FLESH_M,
        back: -min.z + FLESH_M,
        half_width: max.x.abs().max(min.x.abs()) + FLESH_M * 1.5,
        top: max.y + FLESH_M,
    })
}
