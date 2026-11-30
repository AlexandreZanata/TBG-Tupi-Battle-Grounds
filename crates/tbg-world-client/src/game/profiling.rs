//! Profiling hooks of the online client: when the view is ready, and a scripted walk (PERF01).

use bevy::prelude::*;

use crate::{
    assets::{AssetInstance, InstanceState},
    profile::{ProfileReady, ProfileRun},
};

use super::{ClientStatus, GameFrame};

/// Eight headings, two seconds each: a closed loop around the start.
const HEADINGS: [(i8, i8); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];
const SECONDS_PER_HEADING: f32 = 2.0;

/// Movement keys replaced while a walking profile records.
#[derive(Resource, Default)]
pub(super) struct ScriptedWalk(pub(super) Option<(i8, i8)>);

/// Ready once the server view is active and every visible model has settled
/// (presented, or showing its documented placeholder).
pub(super) fn mark_ready(
    frame: Res<GameFrame>,
    instances: Query<&AssetInstance>,
    mut ready: ResMut<ProfileReady>,
) {
    ready.0 = frame.status == ClientStatus::Active
        && frame.entities.iter().any(|entity| entity.local)
        && !instances.is_empty()
        && instances.iter().all(|instance| {
            !matches!(
                instance.state,
                InstanceState::Loading | InstanceState::Spawning
            )
        });
}

pub(super) fn walk(
    time: Res<Time<Real>>,
    run: Res<ProfileRun>,
    frame: Res<GameFrame>,
    mut walk: ResMut<ScriptedWalk>,
) {
    let heading = run
        .orbit()
        .then(|| run.recording(time.elapsed_secs()))
        .flatten()
        .map(|elapsed| HEADINGS[(elapsed / SECONDS_PER_HEADING) as usize % HEADINGS.len()]);
    // The log shows the server-confirmed position at every turn, as evidence
    // that the walk really moved the avatar.
    if heading != walk.0
        && let Some(player) = frame.entities.iter().find(|entity| entity.local)
    {
        info!(
            "Profile walk {heading:?} at ({:.1}, {:.1}) m",
            player.x_cm / 100.0,
            player.z_cm / 100.0
        );
    }
    walk.0 = heading;
}
