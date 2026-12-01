//! Upper-body strikes over running legs (ADR-0025).
//!
//! Leg bones join animation mask group 0 and strike clips mask that group
//! out, so a strike moves the spine, neck, head and jaw while Walk or Run
//! keep driving the legs. A chase no longer has to stop for a bite.

use std::collections::BTreeMap;

use bevy::{
    animation::{AnimationTargetId, graph::AnimationNodeIndex},
    prelude::*,
};

const LEGS: u32 = 0;
/// Biped lower-body mask group so human aim/shoot/reload layer over walk/run (ADR-0028).
const HUMAN_LEGS: u32 = 1;
/// Bone name prefixes that belong to locomotion, for bipeds and quadrupeds.
const LEG_BONES: &[&str] = &[
    "thigh", "shin", "foot", "toe", "upperarm", "forearm", "arm_", "hand", "finger",
];
/// Lower-body leg bones for humanoid upper-body weapon actions.
const BIPED_LEGS: &[&str] = &["thigh", "shin", "foot", "toe"];
/// States layered over locomotion.
pub const LAYERED_STATES: &[&str] = &["attack", "attack_low"];
/// Humanoid weapon states layered over on-foot walk/run/idle (ADR-0028).
pub const HUMAN_UPPER_STATES: &[&str] = &["aim", "shoot", "reload"];

pub(super) fn mask_strikes(
    graph: &mut AnimationGraph,
    nodes: &BTreeMap<String, AnimationNodeIndex>,
    bones: impl Iterator<Item = (String, AnimationTargetId)>,
) {
    if !graph.mask_groups.is_empty() {
        return;
    }
    for (name, target) in bones {
        if LEG_BONES.iter().any(|prefix| name.starts_with(prefix)) {
            graph.add_target_to_mask_group(target, LEGS);
        }
        if BIPED_LEGS.iter().any(|prefix| name.starts_with(prefix)) {
            graph.add_target_to_mask_group(target, HUMAN_LEGS);
        }
    }
    for state in LAYERED_STATES {
        if let Some(node) = nodes.get(*state).and_then(|node| graph.get_mut(*node)) {
            node.mask |= 1 << LEGS;
        }
    }
    for state in HUMAN_UPPER_STATES {
        if let Some(node) = nodes.get(*state).and_then(|node| graph.get_mut(*node)) {
            node.mask |= 1 << HUMAN_LEGS;
        }
    }
}
