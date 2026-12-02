//! Speed-matched locomotion and one-shot actions for avatars (`ADR-0024`).

mod actions;
mod contacts;
mod follow_through;
mod gait;
mod ground;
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
    support: [f32; 4],
    anchors: [Option<Vec3>; 4],
    rider_phases: [f32; 2],
    follow: follow_through::Inertia,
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

    /// Current authored support strength for hind-left, hind-right, fore-left, fore-right.
    pub fn foot_support(&self, index: usize) -> f32 {
        self.support.get(index).copied().unwrap_or_default()
    }

    /// Acquired world-space support anchor (metres), valid during the near/local stance.
    pub fn foot_anchor(&self, index: usize) -> Option<Vec3> {
        self.anchors.get(index).copied().flatten()
    }

    pub const fn rider_phases(&self) -> [f32; 2] {
        self.rider_phases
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
    mut weights: Local<Vec<(AnimationNodeIndex, f32, f32)>>,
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
        let entry = catalog.entry(&instance.id);
        let speed_of = |state: &str| {
            entry?
                .locomotion_mm_per_s
                .get(state)
                .map(|mm| *mm as f32 / 1000.0)
        };
        weights.clear();
        if state.discontinuity
            || (locomotion.dead_time.is_some() && state.visual_life != EntityLife::Defeated)
        {
            *locomotion = Locomotion::default();
        }
        if target.action != WINDUP {
            locomotion.windup_time = None;
        }
        if state.visual_life == EntityLife::Defeated {
            dead(&mut locomotion, binding, &clips, dt, &mut weights);
            apply(&mut player, binding, &weights);
            continue;
        }
        let share = if target.action == WINDUP && binding.node("windup").is_some() {
            locomotion.one_shot = None;
            windup(&mut locomotion, binding, &clips, dt, &mut weights);
            0.0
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
            0.0
        } else {
            locomotion.climb = None;
            locomotion.dead_time = None;
            locomotion.fallback_death = false;
            start_one_shots(&mut locomotion, &mut state, binding, &clips);
            let (one, layered) = advance_one_shot(&mut locomotion, dt, &mut weights);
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
            if layered { 1.0 } else { 1.0 - one }
        };
        // A windup or climb can mask the animal's gait. Its rider and the
        // first frame after the action still need the current support phase.
        let run_state = if target.action == CHARGE && binding.node("charge").is_some() {
            "charge"
        } else {
            "run"
        };
        let gait = Gait {
            contacts: target.saddled.then(|| {
                contacts::Contacts::for_family(
                    super::mount_profile::MountProfile::for_asset_id(instance.id.as_str()).family,
                )
            }),
            rest: state.still_for,
            speed: state.speed,
            distance: state.step_distance,
            reversed: state.reversed,
            scale: state.scale.max(0.1),
            walk_mps: speed_of("walk").unwrap_or(DEFAULT_WALK_MPS),
            run_mps: speed_of(run_state),
            run_state,
        };
        move_cycle(
            &mut locomotion,
            binding,
            &clips,
            gait,
            dt,
            share,
            &mut weights,
        );
        apply(&mut player, binding, &weights);
    }
}

/// Every listed node plays paused at its time and weight; all others stop.
pub(super) fn apply(
    player: &mut AnimationPlayer,
    binding: &AnimationBinding,
    weights: &[(AnimationNodeIndex, f32, f32)],
) {
    for node in binding.managed_nodes() {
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
