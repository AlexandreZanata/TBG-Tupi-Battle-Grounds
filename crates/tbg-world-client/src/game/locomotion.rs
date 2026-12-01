//! Speed-matched locomotion and one-shot actions for avatars (ADR-0024).
//!
//! Walk and Run share one stride phase that advances by the presented speed
//! divided by the stride length (the clip's authored speed times its
//! duration, times the avatar's scale). Feet therefore stay planted at any
//! speed, through blends and through turns, for small and large bodies.
//! Idle fades in below walking speed. Attack and Hit play once over the
//! locomotion; Death replaces it and holds its last frame.

use bevy::{
    animation::graph::{AnimationNodeIndex, AnimationNodeType},
    prelude::*,
};
use tbg_world_protocol::EntityLife;

use super::sync::{ACTION_MOUNTING, ACTION_RELOAD, ACTION_SHOOT};

use super::avatar::{AvatarState, AvatarTarget};
use crate::assets::{AnimationBinding, AssetCatalog, AssetInstance};

/// Authored speeds used when the registry has none (SR03 Walk).
const DEFAULT_WALK_MPS: f32 = 1.4;
const ONE_SHOT_IN: f32 = 0.08;
const ONE_SHOT_OUT: f32 = 0.15;

#[derive(Clone, Copy)]
struct OneShot {
    node: AnimationNodeIndex,
    duration: f32,
    elapsed: f32,
    /// Strikes play on the upper body over the gait (assets::layers).
    layered: bool,
}

/// A layered strike outweighs the gait on the upper body; the legs keep
/// their gait because the strike clip is masked there.
const LAYERED_WEIGHT: f32 = 8.0;

#[derive(Component, Default)]
pub(super) struct Locomotion {
    phase: f32,
    idle_time: f32,
    moving_blend: f32,
    run_blend: f32,
    one_shot: Option<OneShot>,
    dead_time: Option<f32>,
    /// True when the model has no Death clip; the avatar then lies down.
    pub fallback_death: bool,
    /// Seconds into a climb onto the mount and its length (ADR-0027).
    climb: Option<(f32, f32)>,
    /// Elapsed seconds into an on-foot ranged shot or reload (ADR-0028).
    weapon_shoot: Option<f32>,
    weapon_reload: Option<f32>,
}

impl Locomotion {
    /// How far a climb onto the mount has gone, 0 to 1.
    pub fn climb_progress(&self) -> Option<f32> {
        self.climb
            .map(|(elapsed, duration)| (elapsed / duration).clamp(0.0, 1.0))
    }

    /// Real stride phase `[0.0, 1.0)` driving synchronized mounted rider motion (MOTION04).
    pub const fn stride_phase(&self) -> f32 {
        self.phase
    }

    pub const fn moving_blend(&self) -> f32 {
        self.moving_blend
    }

    pub const fn run_blend(&self) -> f32 {
        self.run_blend
    }
}

struct Clips<'a> {
    graph: &'a AnimationGraph,
    clips: &'a Assets<AnimationClip>,
}

impl Clips<'_> {
    fn duration(&self, node: AnimationNodeIndex) -> Option<f32> {
        match &self.graph.get(node)?.node_type {
            AnimationNodeType::Clip(handle) => self
                .clips
                .get(handle)
                .map(AnimationClip::duration)
                .filter(|duration| *duration > 0.0),
            _ => None,
        }
    }
}

pub(super) fn drive(
    time: Res<Time>,
    catalog: Res<AssetCatalog>,
    graphs: Res<Assets<AnimationGraph>>,
    clips: Res<Assets<AnimationClip>>,
    mut avatars: Query<(
        &AvatarTarget,
        &mut AvatarState,
        &mut Locomotion,
        &AnimationBinding,
        &AssetInstance,
        Has<super::scene::Pooled>,
    )>,
    mut players: Query<(&mut AnimationPlayer, &AnimationGraphHandle)>,
) {
    let dt = time.delta_secs();
    for (target, mut state, mut locomotion, binding, instance, pooled) in &mut avatars {
        let Ok((mut player, graph)) = players.get_mut(binding.player()) else {
            continue;
        };
        // Hidden pool members evaluate no animation at all.
        if pooled {
            if player.playing_animations().next().is_some() {
                player.stop_all();
            }
            continue;
        }
        let Some(graph) = graphs.get(graph) else {
            continue;
        };
        let clips = Clips {
            graph,
            clips: &clips,
        };
        let speeds = catalog
            .entry(&instance.id)
            .map(|entry| entry.locomotion_mm_per_s.clone())
            .unwrap_or_default();
        let speed_of = |state: &str| speeds.get(state).map(|mm| *mm as f32 / 1000.0);
        let mut weights = Vec::with_capacity(6);
        if target.life == EntityLife::Defeated {
            dead(&mut locomotion, binding, &clips, dt, &mut weights);
        } else if target.action == WINDUP && binding.node("windup").is_some() {
            locomotion.one_shot = None;
            windup(&mut locomotion, binding, &clips, dt, &mut weights);
        } else if target.action == ACTION_MOUNTING
            && let Some(node) = binding.node("mount")
        {
            locomotion.one_shot = None;
            climb(&mut locomotion, node, &clips, dt, &mut weights);
        } else {
            locomotion.climb = None;
            locomotion.dead_time = None;
            locomotion.fallback_death = false;
            start_one_shots(&mut locomotion, &mut state, binding, &clips);
            let (one, layered) = advance_one_shot(&mut locomotion, dt, &mut weights);
            // A charge replaces the run with the head-down charge clip.
            let charging = target.action == CHARGE && binding.node("charge").is_some();
            let run_state = if charging { "charge" } else { "run" };
            let gait = Gait {
                rest: state.still_for,
                speed: state.speed,
                scale: state.scale.max(0.1),
                walk_mps: speed_of("walk").unwrap_or(DEFAULT_WALK_MPS),
                run_mps: speed_of(run_state),
                run_state,
            };
            let share = if layered { 1.0 } else { 1.0 - one };
            move_cycle(
                &mut locomotion,
                binding,
                &clips,
                gait,
                dt,
                share,
                &mut weights,
            );
            // ADR-0028: on-foot Besta Tupi aim, shoot and reload layer on the upper body.
            if target.on_foot {
                weapon_upper(&mut locomotion, target, binding, &clips, dt, &mut weights);
            } else {
                locomotion.weapon_shoot = None;
                locomotion.weapon_reload = None;
            }
        }
        apply(&mut player, binding, &weights);
    }
}

/// Wire action codes (ADR-0025, ADR-0027).
const WINDUP: u8 = 2;
const CHARGE: u8 = 3;

#[derive(Clone, Copy)]
struct Gait {
    rest: f32,
    speed: f32,
    scale: f32,
    walk_mps: f32,
    run_mps: Option<f32>,
    run_state: &'static str,
}

fn start_one_shots(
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
        // A hit never interrupts the avatar's own strike.
        let striking = locomotion.one_shot.is_some_and(|shot| shot.layered);
        if !striking {
            start("hit", locomotion);
        }
    }
}

/// The one-shot's weight this frame, from its fade-in and fade-out.
fn advance_one_shot(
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

/// The charge windup: a full-body loop held while the server telegraphs.
/// The climb onto the mount plays once and holds its last pose.
fn climb(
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

fn windup(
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

fn move_cycle(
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
        // One phase for both gaits: distance covered over stride length.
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
    // Grazers lower their heads after a moment at rest.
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

fn dead(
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

fn weapon_upper(
    locomotion: &mut Locomotion,
    target: &AvatarTarget,
    binding: &AnimationBinding,
    clips: &Clips<'_>,
    dt: f32,
    weights: &mut Vec<(AnimationNodeIndex, f32, f32)>,
) {
    locomotion.weapon_shoot =
        (target.action == ACTION_SHOOT).then(|| locomotion.weapon_shoot.map_or(0.0, |t| t + dt));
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

/// Every listed node plays paused at its time and weight; all others stop.
pub(super) fn apply(
    player: &mut AnimationPlayer,
    binding: &AnimationBinding,
    weights: &[(AnimationNodeIndex, f32, f32)],
) {
    let states = [
        "idle",
        "graze",
        "walk",
        "run",
        "charge",
        "windup",
        "attack",
        "attack_low",
        "hit",
        "death",
        "mount",
        "dismount",
        "ride_idle",
        "ride_walk",
        "ride_run",
        "aim",
        "shoot",
        "reload",
        "ride_aim",
        "ride_shoot",
        "ride_reload",
    ];
    for node in states.iter().filter_map(|state| binding.node(state)) {
        match weights.iter().find(|(listed, _, _)| *listed == node) {
            Some(&(_, weight, seek)) if weight > 0.001 => {
                player
                    .play(node)
                    .set_weight(weight)
                    .pause()
                    .seek_to(seek.max(0.0));
            }
            _ => {
                if player.is_playing_animation(node) {
                    player.stop(node);
                }
            }
        }
    }
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
