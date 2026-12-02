//! Optional observer measurements for two-client locomotion captures.

use super::{
    GameFrame,
    avatar::{AvatarState, AvatarTarget},
    locomotion::Locomotion,
    scene::Pooled,
};
use crate::assets::AnimalChain;
use bevy::prelude::*;
use std::{
    fs::File,
    io::{BufWriter, Write},
};

#[derive(Resource)]
struct MotionTrace(BufWriter<File>);

pub(super) fn install(app: &mut App) {
    let Some(path) = std::env::var_os("TBG_REMOTE_MOTION_TRACE").filter(|p| !p.is_empty()) else {
        return;
    };
    let Ok(file) = File::create(path) else {
        warn!("Could not open the remote motion trace");
        return;
    };
    let mut file = BufWriter::new(file);
    if writeln!(file, "time,entity,generation,buffer_empty,discontinuity,root_x,root_z,speed,stride,foot,support,x,y,z,anchor_error_m,authored_support,reposition,landing").is_err() { return; }
    app.insert_resource(MotionTrace(file))
        .add_systems(Last, record);
}

fn record(
    time: Res<Time<Real>>,
    frame: Res<GameFrame>,
    mut trace: ResMut<MotionTrace>,
    riders: Query<(&AvatarTarget, &AvatarState, &Locomotion, &AnimalChain), Without<Pooled>>,
    globals: Query<&GlobalTransform>,
) {
    for (target, body, gait, chain) in &riders {
        if target.local || !target.ridden {
            continue;
        }
        for (index, joints) in chain.feet.iter().enumerate() {
            let Some(foot) = joints.and_then(|j| globals.get(j[2]).ok()) else {
                continue;
            };
            let pos = foot.translation();
            let error = gait
                .foot_anchor(index)
                .map_or(-1., |anchor| pos.xz().distance(anchor.xz()));
            let _ = writeln!(
                trace.0,
                "{:.4},{},{},{},{},{:.4},{:.4},{:.4},{:.5},{},{:.3},{:.4},{:.4},{:.4},{:.4},{:.3},{},{}",
                time.elapsed_secs(),
                target.key.0,
                target.key.1,
                u8::from(frame.interpolation_underrun),
                u8::from(body.discontinuity),
                body.shown.x,
                body.shown.z,
                body.speed,
                gait.stride_phase(),
                index,
                gait.foot_support(index),
                pos.x,
                pos.y,
                pos.z,
                error,
                gait.authored_support(index),
                u8::from(gait.foot_repositioning(index)),
                u8::from(gait.foot_landing(index)),
            );
        }
    }
}
