//! Speed-matched locomotion and one-shot actions for avatars (`ADR-0024`).

mod actions;
mod follow_through;
mod gait;
pub(super) use follow_through::apply as mount_follow_through;
mod plant;
mod weapon;

use bevy::{
    animation::graph::{AnimationNodeIndex, AnimationNodeType},
    prelude::*,
};
use tbg_world_protocol::EntityLife;

use actions::{OneShot, advance_one_shot, climb, dead, start_one_shots, windup};
use gait::{Gait, move_cycle};

use super::avatar::{AvatarState, AvatarTarget};
use super::sync::ACTION_MOUNTING;
use crate::assets::{AnimationBinding, AssetCatalog, AssetInstance};

const DEFAULT_WALK_MPS: f32 = 1.4;
pub(super) const ONE_SHOT_IN: f32 = 0.08;
pub(super) const ONE_SHOT_OUT: f32 = 0.15;
pub(super) const LAYERED_WEIGHT: f32 = 8.0;
const WINDUP: u8 = 2;
pub(super) const CHARGE: u8 = 3;

#[derive(Component, Default)]
pub(super) struct Locomotion {
    pub(super) phase: f32,
    plant: plant::FootPlant,
    pub(super) idle_time: f32,
    pub(super) moving_blend: f32,
    pub(super) run_blend: f32,
    pub(super) one_shot: Option<OneShot>,
    pub(super) dead_time: Option<f32>,
    pub fallback_death: bool,
    pub(super) climb: Option<(f32, f32)>,
    pub(in crate::game) weapon: weapon::WeaponLayers,
    pub(super) windup_time: Option<f32>,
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

pub(super) struct Clips<'a> {
    graph: &'a AnimationGraph,
    clips: &'a Assets<AnimationClip>,
}

impl Clips<'_> {
    pub(super) fn duration(&self, node: AnimationNodeIndex) -> Option<f32> {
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
    content: Res<super::GameCatalog>,
    frame: Res<super::GameFrame>,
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
        if state.discontinuity
            || (locomotion.dead_time.is_some() && target.life != EntityLife::Defeated)
        {
            *locomotion = Locomotion::default();
        }
        if target.action != WINDUP {
            locomotion.windup_time = None;
        }
        if target.life == EntityLife::Defeated {
            dead(&mut locomotion, binding, &clips, dt, &mut weights);
        } else if target.action == WINDUP && binding.node("windup").is_some() {
            locomotion.one_shot = None;
            windup(&mut locomotion, binding, &clips, dt, &mut weights);
        } else if target.action == ACTION_MOUNTING
            && let Some(node) = binding.node("mount")
        {
            locomotion.one_shot = None;
            let progress =
                1.0 - target.rider.ticks_left / f32::from(content.0.mount().rider().mount_ticks());
            climb(
                &mut locomotion,
                node,
                &clips,
                progress.clamp(0.0, 1.0),
                &mut weights,
            );
        } else {
            locomotion.climb = None;
            locomotion.dead_time = None;
            locomotion.fallback_death = false;
            start_one_shots(&mut locomotion, &mut state, binding, &clips);
            let (one, layered) = advance_one_shot(&mut locomotion, dt, &mut weights);
            let charging = target.action == CHARGE && binding.node("charge").is_some();
            let run_state = if charging { "charge" } else { "run" };
            let gait = Gait {
                rest: state.still_for,
                speed: state.speed,
                distance: state.step_distance,
                reversed: state.reversed,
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
            if target.on_foot || target.ridden {
                locomotion.weapon.advance(target, &frame, &content, dt);
                if target.on_foot {
                    locomotion.weapon.sample(
                        false,
                        binding,
                        |node| clips.duration(node),
                        &mut weights,
                    );
                }
            }
        }
        apply(&mut player, binding, &weights);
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
