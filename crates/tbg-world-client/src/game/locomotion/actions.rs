//! One-shot strikes, hits, climbs, charge windup, death holds, and on-foot upper weapon layers.

use bevy::animation::graph::AnimationNodeIndex;

use super::{Clips, LAYERED_WEIGHT, Locomotion, ONE_SHOT_IN, ONE_SHOT_OUT};
use crate::assets::AnimationBinding;
use crate::game::avatar::AvatarState;

#[derive(Clone, Copy)]
pub(in crate::game) struct OneShot {
    pub node: AnimationNodeIndex,
    pub duration: f32,
    pub elapsed: f32,
    pub layered: bool,
}

pub(super) fn start_one_shots(
    locomotion: &mut Locomotion,
    state: &mut AvatarState,
    binding: &AnimationBinding,
    clips: &Clips<'_>,
) {
    let start = |name: &str, locomotion: &mut Locomotion| {
        if let Some(node) = binding.node(name)
            && let Some(duration) = clips.duration(node)
        {
            locomotion.one_shot = Some(OneShot {
                node,
                duration,
                elapsed: 0.0,
                layered: crate::assets::layers::LAYERED_STATES.contains(&name),
            });
        }
    };
    if let Some(strike) = state.attack_pending.take() {
        let strike = if binding.node(strike).is_some() {
            strike
        } else {
            "attack"
        };
        start(strike, locomotion);
    } else if std::mem::take(&mut state.hit_pending) {
        let striking = locomotion.one_shot.is_some_and(|shot| shot.layered);
        if !striking {
            start("hit", locomotion);
        }
    }
}

pub(super) fn advance_one_shot(
    locomotion: &mut Locomotion,
    dt: f32,
    weights: &mut Vec<(AnimationNodeIndex, f32, f32)>,
) -> (f32, bool) {
    let Some(mut shot) = locomotion.one_shot else {
        return (0.0, false);
    };
    shot.elapsed += dt;
    if shot.elapsed >= shot.duration {
        locomotion.one_shot = None;
        return (0.0, false);
    }
    let weight = (shot.elapsed / ONE_SHOT_IN)
        .min((shot.duration - shot.elapsed) / ONE_SHOT_OUT)
        .clamp(0.0, 1.0);
    let scale = if shot.layered { LAYERED_WEIGHT } else { 1.0 };
    weights.push((shot.node, weight * scale, shot.elapsed));
    locomotion.one_shot = Some(shot);
    (weight, shot.layered)
}

pub(super) fn climb(
    locomotion: &mut Locomotion,
    node: AnimationNodeIndex,
    clips: &Clips<'_>,
    progress: f32,
    weights: &mut Vec<(AnimationNodeIndex, f32, f32)>,
) {
    let Some(duration) = clips.duration(node) else {
        return;
    };
    let elapsed = progress * duration;
    locomotion.climb = Some((elapsed, duration));
    weights.push((node, 1.0, elapsed.min(duration)));
}

pub(super) fn windup(
    locomotion: &mut Locomotion,
    binding: &AnimationBinding,
    clips: &Clips<'_>,
    dt: f32,
    weights: &mut Vec<(AnimationNodeIndex, f32, f32)>,
) {
    if let Some(node) = binding.node("windup").or_else(|| binding.node("roar"))
        && let Some(duration) = clips.duration(node)
    {
        let elapsed = locomotion.windup_time.map_or(0.0, |t| t + dt);
        locomotion.windup_time = Some(elapsed);
        weights.push((node, 1.0, elapsed.min(duration - 0.001)));
    }
}

pub(super) fn dead(
    locomotion: &mut Locomotion,
    binding: &AnimationBinding,
    clips: &Clips<'_>,
    dt: f32,
    weights: &mut Vec<(AnimationNodeIndex, f32, f32)>,
) {
    locomotion.one_shot = None;
    let elapsed = locomotion.dead_time.map_or(0.0, |time| time + dt);
    locomotion.dead_time = Some(elapsed);
    match binding
        .node("death")
        .zip(binding.node("death").and_then(|n| clips.duration(n)))
    {
        Some((node, duration)) => {
            locomotion.fallback_death = false;
            weights.push((node, 1.0, elapsed.min(duration - 0.001)));
        }
        None => {
            locomotion.fallback_death = true;
            if let Some(idle) = binding.node("idle") {
                weights.push((idle, 1.0, 0.0));
            }
        }
    }
}
