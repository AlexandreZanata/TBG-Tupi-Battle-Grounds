//! Stride-phase-locked walk/run/idle/graze gait blending (`ADR-0024`).

use bevy::animation::graph::AnimationNodeIndex;

use super::{Clips, Locomotion};
use crate::assets::AnimationBinding;

#[derive(Clone, Copy)]
pub(super) struct Gait {
    pub rest: f32,
    pub speed: f32,
    pub scale: f32,
    pub walk_mps: f32,
    pub run_mps: Option<f32>,
    pub run_state: &'static str,
}

pub(super) fn move_cycle(
    locomotion: &mut Locomotion,
    binding: &AnimationBinding,
    clips: &Clips<'_>,
    gait: Gait,
    dt: f32,
    share: f32,
    weights: &mut Vec<(AnimationNodeIndex, f32, f32)>,
) {
    let walk = binding
        .node("walk")
        .zip(binding.node("walk").and_then(|n| clips.duration(n)));
    let run = binding
        .node("run")
        .zip(binding.node(gait.run_state).and_then(|n| clips.duration(n)));
    let moving = smoothstep(0.12, 0.55, gait.speed);
    let walk_mps = gait.walk_mps * gait.scale;
    let (run_share, run_mps) = match (run, gait.run_mps) {
        (Some(_), Some(run_mps)) if run_mps > gait.walk_mps => {
            let run_mps = run_mps * gait.scale;
            (
                ((gait.speed - walk_mps) / (run_mps - walk_mps)).clamp(0.0, 1.0),
                run_mps,
            )
        }
        _ => (0.0, walk_mps),
    };
    locomotion.moving_blend = moving;
    locomotion.run_blend = run_share;
    if let Some((walk_node, walk_duration)) = walk {
        let walk_stride = walk_mps * walk_duration;
        let run_stride = run.map_or(walk_stride, |(_, duration)| run_mps * duration);
        let stride = walk_stride + (run_stride - walk_stride) * run_share;
        if stride > 0.01 {
            locomotion.phase = (locomotion.phase + gait.speed * dt / stride).fract();
        }
        let walk_weight = share * moving * (1.0 - run_share);
        weights.push((walk_node, walk_weight, locomotion.phase * walk_duration));
        if let Some((run_node, run_duration)) = run {
            weights.push((
                run_node,
                share * moving * run_share,
                locomotion.phase * run_duration,
            ));
        }
    }
    let still = if walk.is_some() { 1.0 - moving } else { 1.0 };
    let graze = binding
        .node("graze")
        .zip(binding.node("graze").and_then(|n| clips.duration(n)));
    let grazing = graze.map_or(0.0, |_| smoothstep(1.0, 1.8, gait.rest));
    locomotion.idle_time += dt;
    if let Some((node, duration)) = graze {
        weights.push((
            node,
            share * still * grazing,
            locomotion.idle_time % duration,
        ));
    }
    if let Some(idle) = binding.node("idle")
        && let Some(duration) = clips.duration(idle)
    {
        weights.push((
            idle,
            share * still * (1.0 - grazing),
            locomotion.idle_time % duration,
        ));
    }
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
