//! Mass-dependent neck stabilization, delayed tail response and near-field stance IK.

use super::{Locomotion, contacts::Contacts, ground};
use crate::{
    assets::{AnimalChain, AssetInstance},
    game::{
        avatar::{AvatarState, AvatarTarget},
        ik::{BoneFrames, apply_writes},
        mount_profile::MountProfile,
        scene::{Pooled, WorldCamera},
        secondary_motion::AnimLodTier,
        world_dressing::Dressing,
    },
};
use bevy::prelude::*;
use tbg_world_protocol::EntityLife;

#[derive(Default)]
pub(super) struct Inertia {
    pitch: f32,
    turn: [f32; 3],
}

impl Inertia {
    fn step(&mut self, acceleration: f32, yaw_rate: f32, speed: f32, response: f32, dt: f32) {
        let input_pitch = (acceleration * 0.016).clamp(-0.10, 0.10);
        let input_turn = (-yaw_rate * (0.40 + speed * 0.27)).clamp(-0.64, 0.64);
        let follow = 1.0 - (-dt * response).exp();
        self.pitch += (input_pitch - self.pitch) * follow;
        let mut target = input_turn;
        for value in &mut self.turn {
            *value += (target - *value) * follow;
            target = *value;
        }
    }
}

#[allow(clippy::type_complexity)]
pub(in crate::game) fn apply(
    time: Res<Time>,
    ground: Res<Dressing>,
    camera: Query<&GlobalTransform, With<WorldCamera>>,
    mut animals: Query<
        (
            &AvatarTarget,
            &AvatarState,
            &AnimalChain,
            &AssetInstance,
            &mut Locomotion,
        ),
        Without<Pooled>,
    >,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
) {
    let eye = camera.single().ok().map(GlobalTransform::translation);
    let mut frames = BoneFrames::new(&parents, &transforms);
    for (target, state, chain, instance, mut gait) in &mut animals {
        if !target.saddled || state.visual_life == EntityLife::Defeated || state.discontinuity {
            gait.feet = Default::default();
            gait.follow = Inertia::default();
            continue;
        }
        let distance = eye.map_or(f32::INFINITY, |eye| eye.distance(state.shown));
        let lod = AnimLodTier::classify(target.local, distance);
        if matches!(lod, AnimLodTier::Far) {
            gait.feet = Default::default();
            gait.follow = Inertia::default();
            continue;
        }
        let family = MountProfile::for_asset_id(instance.id.as_str()).family;
        let profile = Contacts::for_family(family);
        if matches!(lod, AnimLodTier::Local | AnimLodTier::Near) {
            ground::plant(
                &mut gait,
                chain,
                profile,
                state,
                time.delta_secs(),
                &ground,
                &mut frames,
            );
        } else {
            gait.feet = Default::default();
        }

        let dynamics = &mut gait.follow;
        dynamics.step(
            state.acceleration,
            state.yaw_rate,
            state.speed,
            profile.response,
            time.delta_secs(),
        );
        let pitch = dynamics.pitch;
        let [base, mid, tip] = dynamics.turn;
        if pitch.abs() + base.abs() + mid.abs() + tip.abs() < 0.003 {
            continue;
        }
        let right = Quat::from_rotation_y(state.yaw) * Vec3::X;
        frames.clear();
        for (bone, flex, turn) in [
            (Some(chain.neck), pitch * 0.62, base * -0.095),
            (Some(chain.head), pitch * -0.35, base * 0.15),
            (Some(chain.tail), pitch * -0.54, base * 0.18),
            (chain.tail_mid, pitch * -0.18, mid * 0.26),
            (chain.tail_tip, pitch * -0.08, tip * 0.32),
        ] {
            if let Some(bone) = bone
                && let Some(parent) = frames.parent(bone)
                && let Some(parent) = frames.world(parent)
            {
                let delta = Quat::from_rotation_y(turn) * Quat::from_axis_angle(right, flex);
                ground::rotate_in_world(bone, parent.rotation(), delta, &mut frames);
            }
        }
    }
    let mut writes = Vec::new();
    frames.take_writes(&mut writes);
    apply_writes(&mut writes, &mut transforms);
}
