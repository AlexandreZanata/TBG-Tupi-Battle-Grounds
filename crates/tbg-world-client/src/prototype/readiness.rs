//! Profiling hooks of the offline scene: when it is ready, and the scripted orbit.

use bevy::prelude::*;

use crate::{
    assets::{AssetInstance, InstanceState},
    profile::{ProfileReady, ProfileRun},
};

use super::camera::FollowCamera;
use crate::scenery::statics::StaticProps;

const ORBIT_DEGREES_PER_SECOND: f32 = 24.0;

/// Ready once the pilot and every static prop are presented.
pub(super) fn mark_ready(
    mut ready: ResMut<ProfileReady>,
    statics: Option<Res<StaticProps>>,
    instances: Query<&AssetInstance>,
) {
    ready.0 = !instances.is_empty()
        && instances
            .iter()
            .all(|instance| matches!(instance.state, InstanceState::Ready))
        && statics.is_none_or(|statics| statics.settled());
}

/// Turn the camera while recording so every direction of the scene is drawn.
pub(super) fn orbit(time: Res<Time<Real>>, run: Res<ProfileRun>, mut camera: ResMut<FollowCamera>) {
    if run.orbit() && run.recording(time.elapsed_secs()).is_some() {
        camera.orbit(ORBIT_DEGREES_PER_SECOND * time.delta_secs());
    }
}
