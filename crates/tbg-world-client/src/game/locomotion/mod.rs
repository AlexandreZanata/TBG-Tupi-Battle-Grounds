//! Speed-matched locomotion and one-shot actions for avatars (`ADR-0024`).

mod actions;
mod contacts;
mod cues;
mod follow_through;
mod foot_contact;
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
    feet: [foot_contact::FootContact; 4],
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
        if self.foot_repositioning(index) {
            0.0
        } else {
            self.authored_support(index)
        }
    }

    pub fn authored_support(&self, index: usize) -> f32 {
        self.support.get(index).copied().unwrap_or_default()
    }

    pub fn foot_repositioning(&self, index: usize) -> bool {
        self.feet
            .get(index)
            .is_some_and(|foot| foot.repositioning())
    }

    pub fn foot_landing(&self, index: usize) -> bool {
        self.feet.get(index).is_some_and(|foot| foot.landing())
    }

    /// Acquired world-space support anchor (metres), valid during the near/local stance.
    pub fn foot_anchor(&self, index: usize) -> Option<Vec3> {
        self.feet.get(index).and_then(|foot| foot.anchor())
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
    ground: Res<super::world_dressing::Dressing>,
    mut moments: ResMut<super::cues::PresentationCues>,
    graphs: Res<Assets<AnimationGraph>>,
    clips: Res<Assets<AnimationClip>>,
    mut avatars: Query<(
        &AvatarTarget,
        &mut AvatarState,
        &mut Locomotion,
        &AnimationBinding,
        &AssetInstance,
        Option<&super::living::Living>,
        Has<super::scene::Pooled>,
        Option<&crate::appearance::BodyMetrics>,
    )>,
    mut players: Query<(&mut AnimationPlayer, &AnimationGraphHandle)>,
    mut weights: Local<Vec<(AnimationNodeIndex, f32, f32)>>,
) {
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    for (target, mut state, mut locomotion, binding, instance, living, pooled, body) in &mut avatars
    {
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
            let fallen_for = locomotion.dead_time;
            dead(&mut locomotion, binding, &clips, dt, &mut weights);
            let death_clip_s = binding.node("death").and_then(|node| clips.duration(node));
            cues::body_fall(
                &mut moments,
                target,
                &state,
                &locomotion,
                fallen_for,
                death_clip_s,
                now,
            );
            apply(&mut player, binding, &weights);
            continue;
        }
        let share = if target.action == WINDUP
            && (binding.node("windup").is_some() || binding.node("roar").is_some())
        {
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
                let before = locomotion.weapon.timed_phase();
                locomotion.weapon.advance(target, &frame, &content, dt);
                let after = locomotion.weapon.timed_phase();
                cues::weapon_markers(&mut moments, target, &state, before, after, now);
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
        } else if binding.node("fast_walk").is_some() {
            "fast_walk"
        } else {
            "run"
        };
        // A pivot covers ground at the feet even while the root stands still. When a mount
        // is still facing across its new direction of travel it takes shorter, quicker steps.
        let (distance, speed, stride_factor) = if target.saddled {
            let turn_speed = state.yaw_rate.abs() * 0.28 * state.scale;
            let forward = Vec2::new(state.yaw.sin(), state.yaw.cos());
            let travel = target.travel.velocity_mps;
            let across = if travel.length_squared() > 0.12 {
                (1.0 - forward.dot(travel.normalize())).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (
                state.step_distance.hypot(turn_speed * dt),
                state.speed.hypot(turn_speed),
                1.0 - across * 0.38,
            )
        } else {
            (state.step_distance, state.speed, 1.0)
        };
        let gait = Gait {
            contacts: target.saddled.then(|| {
                contacts::Contacts::for_family(
                    super::mount_profile::MountProfile::for_asset_id(instance.id.as_str()).family,
                )
            }),
            rest: state.still_for,
            speed,
            distance,
            stride_factor,
            reversed: state.reversed,
            // A customized body's stride follows its legs, so its feet do not slide (ADR-0047).
            scale: state.scale.max(0.1) * body.map_or(1.0, |body| body.pelvis_factor),
            walk_mps: speed_of("walk").unwrap_or(DEFAULT_WALK_MPS),
            run_mps: speed_of(run_state),
            run_state,
            idle_action: living.map(super::living::Living::clip),
        };
        let stride_before = locomotion.phase;
        move_cycle(
            &mut locomotion,
            binding,
            &clips,
            gait,
            dt,
            share,
            &mut weights,
        );
        cues::footfalls(
            &mut moments,
            &ground,
            target,
            &state,
            &locomotion,
            stride_before,
            share,
            now,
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
