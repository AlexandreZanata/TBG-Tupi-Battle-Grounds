//! Automated native-only live VPS multiplayer screenshot & interaction capture
//! (`TBG_LIVE_SNAP_DIR`). Keeps zero overhead in normal player sessions.

use std::path::PathBuf;

use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use tbg_world_core::{RegionId, content::DefinitionKind};
use tbg_world_protocol::EntityLife;

use super::{
    ClientStatus, GameCatalog, GameFrame, Session,
    orders::{Order, Orders},
};
use crate::assets::{AssetCatalog, CatalogState};

const PEER_WAIT_TIMEOUT_S: f32 = 22.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    WaitPeerNearby,
    CapturePeers,
    BeginFollow,
    WaitFollowApproach,
    CaptureFollowing,
    Finish,
}

#[derive(Resource)]
pub(super) struct LiveMpCapture {
    dir: PathBuf,
    stage: Stage,
    stage_since: f32,
    frames: u32,
    dt_sum: f64,
    screenshot_wait: u8,
    followed_id: Option<(u64, u64)>,
    local_id: Option<(u64, u64)>,
    nearby_peers: usize,
}

impl LiveMpCapture {
    pub(super) fn from_env() -> Option<Self> {
        let dir = std::env::var_os("TBG_LIVE_SNAP_DIR").map(PathBuf::from)?;
        let _ = std::fs::create_dir_all(&dir);
        Some(Self {
            dir,
            stage: Stage::WaitPeerNearby,
            stage_since: 0.0,
            frames: 0,
            dt_sum: 0.0,
            screenshot_wait: 0,
            followed_id: None,
            local_id: None,
            nearby_peers: 0,
        })
    }

    fn enter(&mut self, next: Stage, now: f32) {
        self.stage = next;
        self.stage_since = now;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut commands: Commands,
    time: Res<Time<Real>>,
    frame: Res<GameFrame>,
    asset_catalog: Res<AssetCatalog>,
    catalog: Res<GameCatalog>,
    mut session: ResMut<Session>,
    mut orders: ResMut<Orders>,
    mut cap: ResMut<LiveMpCapture>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    if cap.stage != Stage::WaitPeerNearby && dt > 0.0 {
        cap.frames += 1;
        cap.dt_sum += f64::from(dt);
    }
    if cap.screenshot_wait > 0 {
        cap.screenshot_wait -= 1;
        return;
    }
    let elapsed = now - cap.stage_since;

    if cap.stage == Stage::WaitPeerNearby && elapsed >= PEER_WAIT_TIMEOUT_S {
        let _ = std::fs::write(
            cap.dir.join("live-mp-metrics.json"),
            "{\"error\":\"timed out waiting for nearby live peer\"}\n",
        );
        exit.write(AppExit::error());
        return;
    }

    let Some(local) = frame.entities.iter().find(|e| e.local) else {
        return;
    };
    cap.local_id = Some((local.id, local.generation));

    let local_pos = Vec2::new(local.draw_x_cm, local.draw_z_cm) * 0.01;
    let mut nearby_live_peers: Vec<((u64, u64), f32)> = frame
        .entities
        .iter()
        .filter(|e| {
            !e.local
                && e.life == EntityLife::Live
                && catalog.0.definition_id(e.content_ref).is_some_and(|id| {
                    matches!(id.kind, DefinitionKind::Mount | DefinitionKind::Rider)
                })
        })
        .filter_map(|e| {
            let pos = Vec2::new(e.draw_x_cm, e.draw_z_cm) * 0.01;
            let dist = pos.distance(local_pos);
            (dist <= 18.0).then_some(((e.id, e.generation), dist))
        })
        .collect();
    nearby_live_peers.sort_by(|a, b| a.1.total_cmp(&b.1));
    cap.nearby_peers = nearby_live_peers.len();

    match cap.stage {
        Stage::WaitPeerNearby => {
            if frame.status == ClientStatus::Active
                && !matches!(asset_catalog.state(), CatalogState::Loading)
                && !nearby_live_peers.is_empty()
                && elapsed >= 1.5
            {
                cap.followed_id = Some(nearby_live_peers[0].0);
                cap.enter(Stage::CapturePeers, now);
            }
        }
        Stage::CapturePeers => {
            if elapsed >= 0.4 {
                save(&mut commands, &cap.dir, "01-live-vps-peers-nameplates.png");
                cap.screenshot_wait = 6;
                cap.enter(Stage::BeginFollow, now);
            }
        }
        Stage::BeginFollow => {
            if let Some(peer) = cap
                .followed_id
                .filter(|k| nearby_live_peers.iter().any(|(pk, _)| pk == k))
                .or_else(|| nearby_live_peers.first().map(|(k, _)| *k))
            {
                cap.followed_id = Some(peer);
                session.sync.clear_target();
                orders.give(Order::Follow(peer));
            }
            cap.enter(Stage::WaitFollowApproach, now);
        }
        Stage::WaitFollowApproach => {
            if elapsed >= 1.8 {
                cap.enter(Stage::CaptureFollowing, now);
            }
        }
        Stage::CaptureFollowing => {
            save(&mut commands, &cap.dir, "02-live-vps-following-player.png");
            cap.screenshot_wait = 6;
            cap.enter(Stage::Finish, now);
        }
        Stage::Finish => {
            let frames = cap.frames.max(1);
            let avg_ms = (cap.dt_sum / frames as f64) * 1000.0;
            let avg_fps = if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 };
            let report = format!(
                "{{\n  \"frames\": {},\n  \"avg_fps\": {:.1},\n  \"region\": {:?},\n  \"local_entity\": {:?},\n  \"followed_peer\": {:?},\n  \"nearby_live_peers\": {}\n}}\n",
                cap.frames,
                avg_fps,
                frame.region_id.map(RegionId::get),
                cap.local_id,
                cap.followed_id,
                cap.nearby_peers,
            );
            let _ = std::fs::write(cap.dir.join("live-mp-metrics.json"), report);
            exit.write(AppExit::Success);
        }
    }
}

fn save(commands: &mut Commands, dir: &std::path::Path, filename: &str) {
    let path = dir.join(filename);
    info!("Live MP capture saving screenshot {}", path.display());
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}
