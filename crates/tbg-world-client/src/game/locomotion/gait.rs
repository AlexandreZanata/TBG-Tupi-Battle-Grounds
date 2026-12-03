//! Stride-phase-locked walk/run/idle/graze gait blending (`ADR-0024`).

use bevy::animation::graph::AnimationNodeIndex;

use super::{Clips, Locomotion};
use crate::assets::AnimationBinding;

#[derive(Clone, Copy)]
pub(super) struct Gait {
    pub contacts: Option<super::contacts::Contacts>,
    pub rest: f32,
    pub speed: f32,
    pub distance: f32,
    pub reversed: bool,
    pub stride_factor: f32,
    pub scale: f32,
    pub walk_mps: f32,
    pub run_mps: Option<f32>,
    pub run_state: &'static str,
    /// The living layer's scheduled idle state, weight and time. `None` without a living layer.
    pub idle_action: Option<Option<(&'static str, f32, f32)>>,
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
    let clip = |state| {
        let node = binding.node(state)?;
        Some((node, clips.duration(node)?))
    };
    let walk = clip("walk");
    let run = clip(gait.run_state);
    let speed_weight = smoothstep(0.12, 0.55, gait.speed);
    let walk_mps = gait.walk_mps * gait.scale;
    let (run_share, run_mps) = match (run, gait.run_mps) {
        (Some(_), Some(run_mps)) if run_mps > gait.walk_mps => {
            let run_mps = run_mps * gait.scale;
            (smoothstep(walk_mps, run_mps, gait.speed), run_mps)
        }
        _ => (0.0, walk_mps),
    };
    // Small velocity changes at a network tick must not immediately replace one support pair
    // with the other. Keep stride distance exact as the weights settle.
    let run_share = if gait.contacts.is_some() {
        locomotion.run_blend + (run_share - locomotion.run_blend) * (1.0 - (-dt * 17.0).exp())
    } else {
        run_share
    };
    locomotion.run_blend = run_share;
    locomotion.idle_time += dt;
    if let Some((walk_node, walk_duration)) = walk {
        let walk_stride = walk_mps * walk_duration;
        let run_stride = run.map_or(walk_stride, |(_, duration)| run_mps * duration);
        let stride = (walk_stride + (run_stride - walk_stride) * run_share) * gait.stride_factor;
        locomotion.plant.markers = gait
            .contacts
            .map_or([0.0, 0.5, 0.0, 0.5], |c| c.landing_markers(run_share));
        locomotion.plant.advance(
            &mut locomotion.phase,
            gait.distance,
            stride,
            speed_weight,
            gait.reversed,
            dt,
        );
        let moving = locomotion.plant.weight;
        locomotion.moving_blend = moving;
        let phases = if let Some(contacts) = gait.contacts {
            let phases = contacts.clip_phases(locomotion.phase, run_share, contacts.duty);
            locomotion.support = contacts
                .weights(phases, run_share)
                .map(|w| w * moving * share);
            // The human riding clips were keyed against the forest raptor.
            locomotion.rider_phases =
                contacts.clip_phases(locomotion.phase, run_share, [0.56, 0.42]);
            contacts.source_phases(phases)
        } else {
            locomotion.rider_phases = [locomotion.phase; 2];
            [locomotion.phase; 2]
        };
        if share == 0.0 {
            return;
        }
        let walk_weight = share * moving * (1.0 - run_share);
        weights.push((walk_node, walk_weight, phases[0] * walk_duration));
        if let Some((run_node, run_duration)) = run {
            weights.push((
                run_node,
                share * moving * run_share,
                phases[1] * run_duration,
            ));
        }
    }
    let still = if walk.is_some() {
        1.0 - locomotion.moving_blend
    } else {
        1.0
    };
    // A living profile schedules authored idle states; other bodies graze after a long rest.
    let scheduled = match gait.idle_action {
        Some(action) => {
            action.and_then(|(state, weight, seconds)| Some((clip(state)?, weight, seconds)))
        }
        None => clip("graze").map(|graze| {
            let weight = smoothstep(1.0, 1.8, gait.rest);
            (graze, weight, locomotion.idle_time)
        }),
    };
    let mut idle_share = 1.0;
    if let Some(((node, duration), weight, seconds)) = scheduled {
        weights.push((node, share * still * weight, seconds % duration));
        idle_share -= weight;
    }
    if let Some(idle) = binding.node("idle")
        && let Some(duration) = clips.duration(idle)
    {
        weights.push((
            idle,
            share * still * idle_share,
            locomotion.idle_time % duration,
        ));
    }
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
