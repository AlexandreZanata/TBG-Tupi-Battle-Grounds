//! Opt-in per-frame timeline for hitch analysis: frame pacing beside the network, fixed-step,
//! prediction and presented-motion state of the same frame. `TBG_FRAME_TIMELINE=FILE` enables
//! it; it only reads state and never includes credentials or session tickets.

use std::{
    fs::File,
    io::{BufWriter, Write},
};

use bevy::prelude::*;
use tbg_world_core::content::{Catalog, DefinitionKind};
use tbg_world_protocol::EntityLife;
use web_time::Instant;

use super::{GameCatalog, GameFrame, RenderEntity, Session, scene::WorldCamera, sync::SyncStats};
use crate::assets::{AssetInstance, InstanceState};

const HEADER: &str = "t,dt_ms,update_ms,fixed,msgs,snaps,gap_ms,sent,gated,corr,corr_cm,pending,\
rate,under,lx,lz,px,pz,cx,cy,cz,tracks,loading,entities,ahead,rid,rx,rz,\
p_id,p_gen,p_epoch,p_cut,p_latest_ms,p_play_ms,p_auth_x,p_auth_z,p_draw_x,p_draw_z";

#[derive(Default)]
struct PlayerProbe {
    public_id: Option<String>,
    epoch: u64,
    actor: Option<(u64, u64)>,
}

impl PlayerProbe {
    fn sample<'a>(&mut self, frame: &'a GameFrame, catalog: &Catalog) -> Option<&'a RenderEntity> {
        if self.epoch != frame.epoch {
            self.epoch = frame.epoch;
            self.actor = None;
        }
        let actor = if let Some(actor) = self.actor {
            actor
        } else {
            let selected = frame
                .entities
                .iter()
                .filter(|entity| !entity.local && entity.life == EntityLife::Live)
                // C006/C007 publish living explorers as riders or ridden mounts. A
                // parked mount has a different life state. A public name is optional.
                .filter(|entity| {
                    catalog
                        .definition_id(entity.content_ref)
                        .is_some_and(|content| {
                            matches!(content.kind, DefinitionKind::Rider | DefinitionKind::Mount)
                        })
                })
                .filter(|entity| {
                    self.public_id.as_deref().is_none_or(|id| {
                        frame
                            .public_identity(entity)
                            .is_some_and(|identity| id == identity.player_id.as_str())
                    })
                })
                .min_by_key(|entity| entity.id)?;
            let selected = (selected.id, selected.generation);
            self.actor = Some(selected);
            selected
        };
        frame.entities.iter().find(|entity| {
            !entity.local
                && entity.life == EntityLife::Live
                && (entity.id, entity.generation) == actor
        })
    }
}

#[derive(Resource)]
struct Timeline {
    file: BufWriter<File>,
    update_started: Option<Instant>,
    fixed_steps: u32,
    last: SyncStats,
    rows: u32,
    /// One remote entity, followed while it keeps moving, to judge interpolation.
    probe: Option<u64>,
    /// One confirmed remote player followed even while stopped or outside this view.
    player: PlayerProbe,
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
        player: PlayerProbe {
            public_id: std::env::var("TBG_FRAME_REMOTE_PLAYER_ID")
                .ok()
                .filter(|id| !id.is_empty()),
            ..default()
        },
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
    catalog: Res<GameCatalog>,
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
    let player = timeline.player.sample(&frame, catalog.0.as_ref());
    let (p_id, p_gen, p_cut, p_latest_ms, p_play_ms, p_auth_x, p_auth_z, p_draw_x, p_draw_z) =
        player
            .zip(
                session
                    .sync
                    .timeline_remote_clock(session.frame_time(&time)),
            )
            .map_or(
                (0, 0, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0),
                |(player, (latest, playback))| {
                    (
                        player.id,
                        player.generation,
                        player.travel.cut,
                        latest,
                        playback,
                        player.x_cm,
                        player.z_cm,
                        player.draw_x_cm,
                        player.draw_z_cm,
                    )
                },
            );
    let snaps = stats.snapshots - previous.snapshots;
    let corrections = stats.corrections - previous.corrections;
    let _ = writeln!(
        timeline.file,
        "{:.5},{:.3},{:.3},{},{},{},{:.1},{},{},{},{:.1},{},{:.3},{},{:.2},{:.2},{:.0},{:.0},{:.4},{:.4},{:.4},{},{},{},{},{},{:.2},{:.2},\
         {},{},{},{},{},{:.3},{:.0},{:.0},{:.2},{:.2}",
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
        p_id,
        p_gen,
        frame.epoch,
        p_cut,
        p_latest_ms,
        p_play_ms,
        p_auth_x,
        p_auth_z,
        p_draw_x,
        p_draw_z,
    );
    timeline.rows += 1;
    if timeline.rows % 512 == 0 {
        let _ = timeline.file.flush();
    }
}
