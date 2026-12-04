//! Pose the fingers of armed bodies from their hand goals (ART-004 0.2.0, ART-015): a smooth
//! blend from the clip's fingers to the grip the IK chose, joint by joint.

use bevy::prelude::*;

use super::hands::{HANDS, HandPose};
use crate::assets::HandBones;
use crate::game::{ik::RiderIkState, secondary_motion::AnimLodTier};

/// The blended finger state of one body (left, right).
#[derive(Component, Default)]
pub(in crate::game) struct HandBlend {
    poses: [HandPose; 2],
    weights: [f32; 2],
}

/// Runs after the hand solve, before transform propagation.
pub(in crate::game) fn pose_fingers(
    time: Res<Time>,
    mut commands: Commands,
    mut bodies: Query<(Entity, &HandBones, &RiderIkState, Option<&mut HandBlend>)>,
    mut transforms: Query<&mut Transform>,
) {
    let dt = time.delta_secs().min(1.0 / 20.0);
    // Fingers settle in about 80 ms: quick enough for a trigger squeeze, never a snap.
    let rate = 1.0 - (-dt * 28.0).exp();
    for (entity, hands, ik, blend) in &mut bodies {
        let Some(mut blend) = blend else {
            commands.entity(entity).insert(HandBlend::default());
            continue;
        };
        // Far bodies keep the clip's fingers; nobody can see a knuckle there.
        let far = ik.lod == AnimLodTier::Far;
        for side in 0..2 {
            let goal = ik.hand_goal[side].filter(|_| !far);
            if let Some(goal) = goal {
                blend.poses[side] = if blend.weights[side] < 0.01 {
                    goal
                } else {
                    blend.poses[side].lerp(&goal, rate)
                };
            }
            let target = if goal.is_some() { 1.0 } else { 0.0 };
            blend.weights[side] += (target - blend.weights[side]) * rate;
            let weight = blend.weights[side];
            if weight < 0.005 {
                continue;
            }
            for (index, &joint) in hands.joints[side].iter().enumerate() {
                let posed = HANDS.local(side, index, &blend.poses[side]);
                if let Ok(mut tf) = transforms.get_mut(joint) {
                    tf.rotation = tf.rotation.slerp(posed, weight).normalize();
                }
            }
        }
    }
}
