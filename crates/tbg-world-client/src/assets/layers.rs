//! Upper-body action masking over locomotion & mounted gaits (ADR-0025, ADR-0028, MOTION05).
//!
//! - Creatures mask leg bones out of `attack` / `attack_low` so bites layer over Walk/Run.
//! - Humanoids mask `pelvis` + legs + feet out of BOTH on-foot (`aim`, `shoot`, `reload`)
//!   AND mounted (`ride_aim`, `ride_shoot`, `ride_reload`) upper-body weapon clips so
//!   aiming, shooting, and reloading never freeze, snap, or restart lower-body riding
//!   or walking locomotion.

use std::collections::BTreeMap;

use bevy::{
    animation::{AnimationTargetId, graph::AnimationNodeIndex},
    prelude::*,
};

const LEGS: u32 = 0;
/// Humanoid lower-body mask group (pelvis + legs + feet) preserved during weapon actions.
const HUMAN_LEGS: u32 = 1;
/// Bone name prefixes that belong to locomotion, for bipeds and quadrupeds.
const LEG_BONES: &[&str] = &[
    "thigh", "shin", "foot", "toe", "upperarm", "forearm", "arm_", "hand", "finger",
];
/// Lower-body bones preserved while humanoid upper-body weapon clips layer on top.
const BIPED_LOWER_BODY: &[&str] = &["pelvis", "thigh", "shin", "foot", "toe"];
/// Creature states layered over locomotion.
pub const LAYERED_STATES: &[&str] = &["attack", "attack_low"];
/// Humanoid weapon states layered over BOTH on-foot (walk/run/idle) AND mounted
/// (ride_idle/ride_walk/ride_run) base layers (MOTION05).
pub const HUMAN_UPPER_STATES: &[&str] = &[
    "aim",
    "shoot",
    "reload",
    "ride_aim",
    "ride_shoot",
    "ride_reload",
];

pub(super) fn mask_strikes<'a>(
    graph: &mut AnimationGraph,
    nodes: &BTreeMap<String, AnimationNodeIndex>,
    bones: impl Iterator<Item = (&'a str, AnimationTargetId)>,
) {
    if !graph.mask_groups.is_empty() {
        return;
    }
    for (name, target) in bones {
        if LEG_BONES.iter().any(|prefix| name.starts_with(prefix)) {
            graph.add_target_to_mask_group(target, LEGS);
        }
        if BIPED_LOWER_BODY
            .iter()
            .any(|prefix| name.starts_with(prefix))
        {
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
