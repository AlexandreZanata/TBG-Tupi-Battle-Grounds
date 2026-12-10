//! The live seated rest solver for the character creator's mounted stage (ADR-0049, MOTION03).

use bevy::{
    app::AnimationSystems, ecs::schedule::common_conditions::any_with_component, prelude::*,
    transform::TransformSystems,
};

use super::AimTracker;
use crate::{
    assets::AssetId,
    game::{
        ik::{self, MotionPerfStats, OffhandTarget, RiderIkState},
        mount_profile::MountProfile,
        presentation,
        secondary_motion::AnimLodTier,
    },
};

pub(crate) fn install_preview_pose(app: &mut App) {
    app.init_resource::<MotionPerfStats>().add_systems(
        PostUpdate,
        (
            presentation::drive_components,
            ik::solve_rider_ik,
            presentation::pose_fingers,
        )
            .chain()
            .run_if(any_with_component::<RiderIkState>)
            .after(AnimationSystems)
            .before(TransformSystems::Propagate),
    );
}

pub(crate) fn preview_pose(
    commands: &mut Commands,
    rider: Entity,
    mount: &AssetId,
    saddle: Entity,
) {
    let mut ik = RiderIkState::default();
    ik.lod = AnimLodTier::Local;
    ik.profile = Some(MountProfile::for_asset_id(mount.as_str()));
    ik.saddle_entity = Some(saddle);
    ik.leg_target_weight = 1.0;
    ik.right_leg_factor = 1.0;
    ik.offhand_target = OffhandTarget::SaddleHorn;
    ik.offhand_target_weight = 0.85;
    commands.entity(rider).insert((ik, AimTracker::default()));
}
