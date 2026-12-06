//! Opt-in per-frame timeline for hitch analysis: frame pacing beside the network, fixed-step,
//! prediction and presented-motion state of the same frame. `TBG_FRAME_TIMELINE=FILE` enables
//! it; it only reads state and never includes credentials or session tickets.

use std::{
    fs::File,
    io::{BufWriter, Write},
};

use bevy::prelude::*;
use web_time::Instant;

use super::{GameFrame, RenderEntity, Session, scene::WorldCamera, sync::SyncStats};
use crate::assets::{AssetInstance, InstanceState};

const HEADER: &str = "t,dt_ms,update_ms,fixed,msgs,snaps,gap_ms,sent,gated,corr,corr_cm,pending,\
rate,under,lx,lz,px,pz,cx,cy,cz,tracks,loading,entities,ahead,rid,rx,rz";

#[derive(Resource)]
struct Timeline {
    file: BufWriter<File>,
    update_started: Option<Instant>,
    fixed_steps: u32,
    last: SyncStats,
    rows: u32,
    /// One remote entity, followed while it keeps moving, to judge interpolation.
    probe: Option<u64>,
}

pub(super) fn install(app: &mut App) {
    let Some(path) = std::env::var_os("TBG_FRAME_TIMELINE").filter(|p| !p.is_empty()) else {
        return;
    };
    let Ok(file) = File::create(path) else {
        warn!("Could not open the frame timeline");
        return;
    };
    let mut file = BufWriter::with_capacity(1 << 16, file);
    if writeln!(file, "{HEADER}").is_err() {
        return;
    }
    app.insert_resource(Timeline {
        file,
        update_started: None,
        fixed_steps: 0,
        last: SyncStats::default(),
        rows: 0,
        probe: None,
    })
    .add_systems(First, begin)
    .add_systems(FixedUpdate, count_fixed_step)
    .add_systems(Last, record);
}

fn begin(mut timeline: ResMut<Timeline>) {
    timeline.update_started = Some(Instant::now());
}

fn count_fixed_step(mut timeline: ResMut<Timeline>) {
    timeline.fixed_steps += 1;
}

fn record(
    time: Res<Time<Real>>,
    session: Res<Session>,
    frame: Res<GameFrame>,
    camera: Query<&Transform, With<WorldCamera>>,
    instances: Query<&AssetInstance>,
    entities: Query<Entity>,
    mut timeline: ResMut<Timeline>,
) {
    let stats = session.sync.stats();
    let previous = std::mem::replace(&mut timeline.last, stats);
    let (pending, rate, ahead) = session.sync.timeline_probe();
    let update_ms = timeline
        .update_started
        .map_or(0.0, |started| started.elapsed().as_secs_f32() * 1000.0);
    let fixed = std::mem::take(&mut timeline.fixed_steps);
    let local = frame.entities.iter().find(|entity| entity.local);
    let (lx, lz, px, pz) = local.map_or((0.0, 0.0, 0.0, 0.0), |entity| {
        (entity.draw_x_cm, entity.draw_z_cm, entity.x_cm, entity.z_cm)
    });
    let eye = camera
        .iter()
        .next()
        .map_or(Vec3::ZERO, |transform| transform.translation);
    let loading = instances
        .iter()
        .filter(|instance| {
            matches!(
                instance.state,
                InstanceState::Loading | InstanceState::Spawning
            )
        })
        .count();
    let moving = |e: &&RenderEntity| !e.local && e.travel.velocity_mps.length_squared() > 0.25;
    let remote = timeline
        .probe
        .and_then(|id| frame.entities.iter().find(|e| e.id == id).filter(moving))
        .or_else(|| frame.entities.iter().filter(moving).min_by_key(|e| e.id));
    timeline.probe = remote.map(|entity| entity.id);
    let (rid, rx, rz) = remote.map_or((0, 0.0, 0.0), |e| (e.id, e.draw_x_cm, e.draw_z_cm));
    let snaps = stats.snapshots - previous.snapshots;
    let corrections = stats.corrections - previous.corrections;
    let _ = writeln!(
        timeline.file,
        "{:.5},{:.3},{:.3},{},{},{},{:.1},{},{},{},{:.1},{},{:.3},{},{:.2},{:.2},{:.0},{:.0},{:.4},{:.4},{:.4},{},{},{},{},{},{:.2},{:.2}",
        time.elapsed_secs_f64(),
        time.delta_secs() * 1000.0,
        update_ms,
        fixed,
        stats.messages - previous.messages,
        snaps,
        if snaps > 0 {
            stats.snapshot_gap_ms
        } else {
            0.0
        },
        stats.moves_sent - previous.moves_sent,
        stats.moves_gated - previous.moves_gated,
        corrections,
        if corrections > 0 {
            stats.correction_cm
        } else {
            0.0
        },
        pending,
        rate,
        u8::from(frame.interpolation_underrun),
        lx,
        lz,
        px,
        pz,
        eye.x,
        eye.y,
        eye.z,
        frame.entities.len(),
        loading,
        entities.iter().len(),
        ahead,
        rid,
        rx,
        rz,
    );
    timeline.rows += 1;
    if timeline.rows % 512 == 0 {
        let _ = timeline.file.flush();
    }
}
