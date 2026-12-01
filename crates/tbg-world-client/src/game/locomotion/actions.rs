//! One-shot strikes, hits, climbs, charge windup, death holds, and on-foot upper weapon layers.

use bevy::animation::graph::AnimationNodeIndex;

use super::{Clips, LAYERED_WEIGHT, Locomotion, ONE_SHOT_IN, ONE_SHOT_OUT};
use crate::assets::AnimationBinding;
use crate::game::{
    avatar::{AvatarState, AvatarTarget},
    sync::{ACTION_DUAL_ATTACK, ACTION_RELOAD, ACTION_SHOOT},
};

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
    dt: f32,
    weights: &mut Vec<(AnimationNodeIndex, f32, f32)>,
) {
    let Some(duration) = clips.duration(node) else {
        return;
    };
    let elapsed = locomotion.climb.map_or(0.0, |(elapsed, _)| elapsed + dt);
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
    if let Some(node) = binding.node("windup")
        && let Some(duration) = clips.duration(node)
    {
        locomotion.idle_time += dt;
        weights.push((node, 1.0, locomotion.idle_time % duration));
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

pub(super) fn weapon_upper(
    locomotion: &mut Locomotion,
    target: &AvatarTarget,
    binding: &AnimationBinding,
    clips: &Clips<'_>,
    dt: f32,
    weights: &mut Vec<(AnimationNodeIndex, f32, f32)>,
) {
    locomotion.weapon_shoot = matches!(target.action, ACTION_SHOOT | ACTION_DUAL_ATTACK)
        .then(|| locomotion.weapon_shoot.map_or(0.0, |t| t + dt));
    locomotion.weapon_reload =
        (target.action == ACTION_RELOAD).then(|| locomotion.weapon_reload.map_or(0.0, |t| t + dt));
    let (state, elapsed, looping) = if let Some(t) = locomotion.weapon_shoot {
        ("shoot", t, false)
    } else if let Some(t) = locomotion.weapon_reload {
        ("reload", t, false)
    } else if target.aim_at.is_some() {
        ("aim", locomotion.idle_time, true)
    } else {
        return;
    };
    if let Some(node) = binding.node(state)
        && let Some(duration) = clips.duration(node)
    {
        let seek = if looping {
            elapsed % duration
        } else {
            elapsed.min(duration - 0.001)
        };
        weights.push((node, LAYERED_WEIGHT, seek));
    }
}
