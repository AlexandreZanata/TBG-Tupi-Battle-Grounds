//! Native-only env-gated collision audit screenshot capture (`TBG_COLLISION_SNAP_DIR`).
//! Drives the local character up against a chosen target category with the F8 diagnostic
//! overlay active, frames an oblique close-up, and saves screenshots + measured distances.

use std::path::PathBuf;

use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

use super::{
    ClientStatus, GameCatalog, GameFrame, RenderEntity, Session,
    avatar::CameraOverride,
    bodies::Bodies,
    catalog::footprint,
    diagnostics_overlay::DiagnosticLab,
    orders::{Order, Orders},
    profiling::ScriptedWalk,
};
use crate::assets::{AssetCatalog, CatalogState};

/// Seconds after start before the press begins, so streamed models are on screen.
const WARM_UP_S: f32 = 6.0;
const WAIT_ACTIVE_TIMEOUT_S: f32 = 40.0;
const SAVE_TIMEOUT_S: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetKind {
    Peer,
    Parked,
    Farmer,
    Fauna,
    PilotDetour,
}

impl TargetKind {
    fn from_env() -> Self {
        match std::env::var("TBG_COLLISION_SNAP_TARGET")
            .unwrap_or_else(|_| "peer".to_owned())
            .as_str()
        {
            "parked" => Self::Parked,
            "farmer" => Self::Farmer,
            "fauna" => Self::Fauna,
            "pilot_detour" => Self::PilotDetour,
            _ => Self::Peer,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    WaitActive,
    Approach,
    HoldPressed,
    SnapOblique,
    SnapTop,
    Finish,
}

#[derive(Resource)]
pub(super) struct CollisionCapture {
    dir: PathBuf,
    kind: TargetKind,
    stage: Stage,
    since: f32,
    wait_frames: u8,
    target_key: Option<(u64, u64)>,
    dismount_sent: bool,
    pilot_issued: bool,
    top_view: bool,
}

impl CollisionCapture {
    pub(super) fn from_env() -> Option<Self> {
        let dir = std::env::var_os("TBG_COLLISION_SNAP_DIR").map(PathBuf::from)?;
        let _ = std::fs::create_dir_all(&dir);
        Some(Self {
            dir,
            kind: TargetKind::from_env(),
            stage: Stage::WaitActive,
            since: 0.0,
            wait_frames: 0,
            target_key: None,
            dismount_sent: false,
            pilot_issued: false,
            top_view: false,
        })
    }

    fn enter(&mut self, next: Stage, now: f32) {
        self.stage = next;
        self.since = now;
    }
}

fn matches_target(
    kind: TargetKind,
    e: &RenderEntity,
    catalog: &tbg_world_core::content::Catalog,
) -> bool {
    if e.local || e.life == EntityLife::Defeated {
        return false;
    }
    let def = catalog.definition_id(e.content_ref).map(|id| id.kind);
    match kind {
        TargetKind::Peer => {
            e.life == EntityLife::Live
                && matches!(def, Some(DefinitionKind::Mount | DefinitionKind::Rider))
        }
        TargetKind::Parked => e.life == EntityLife::Parked,
        TargetKind::Farmer => def == Some(DefinitionKind::Farmer),
        TargetKind::Fauna | TargetKind::PilotDetour => def == Some(DefinitionKind::Creature),
    }
}

fn frame_camera(
    cam: &mut CameraOverride,
    local: &RenderEntity,
    target: Option<&RenderEntity>,
    top: bool,
) {
    let lx = local.draw_x_cm * 0.01;
    let lz = local.draw_z_cm * 0.01;
    let mid = match target {
        Some(t) => Vec3::new(
            (lx + t.draw_x_cm * 0.01) * 0.5,
            0.75,
            (lz + t.draw_z_cm * 0.01) * 0.5,
        ),
        None => Vec3::new(lx, 0.75, lz),
    };
    let eye = if top {
        mid + Vec3::new(0.0, 5.4, 0.6)
    } else {
        mid + Vec3::new(3.2, 2.3, 3.6)
    };
    cam.0 = Some(Transform::from_translation(eye).looking_at(mid, Vec3::Y));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut commands: Commands,
    time: Res<Time<Real>>,
    frame: Res<GameFrame>,
    asset_catalog: Res<AssetCatalog>,
    catalog: Res<GameCatalog>,
    bodies: Res<Bodies>,
    mut lab: ResMut<DiagnosticLab>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<super::Link>,
    mut orders: ResMut<Orders>,
    mut walk: ResMut<ScriptedWalk>,
    mut cam: ResMut<CameraOverride>,
    mut cap: ResMut<CollisionCapture>,
    mut exit: MessageWriter<AppExit>,
) {
    lab.enabled = true;
    let now = time.elapsed_secs();
    if cap.wait_frames > 0 {
        cap.wait_frames -= 1;
        return;
    }
    let elapsed = now - cap.since;
    if cap.stage == Stage::WaitActive && elapsed > WAIT_ACTIVE_TIMEOUT_S {
        let _ = std::fs::write(cap.dir.join("metrics.json"), "{\"error\":\"timeout\"}\n");
        exit.write(AppExit::error());
        return;
    }

    let Some(local) = frame.entities.iter().find(|e| e.local) else {
        return;
    };

    if cap.kind == TargetKind::Parked && !cap.dismount_sent && frame.status == ClientStatus::Active
    {
        let now_dur = session.clock.elapsed();
        if let Some(conn) = link.0.as_mut()
            && let Some(msg) = session.sync.prepare_ride(false, now_dur)
        {
            super::send(&mut session.sync, &catalog.0, conn, &msg, now_dur);
            cap.dismount_sent = true;
        }
        return;
    }
    let on_foot = catalog
        .0
        .definition_id(local.content_ref)
        .is_some_and(|d| d.kind == DefinitionKind::Rider);
    if cap.kind == TargetKind::Parked && !on_foot {
        return;
    }

    let local_pos = Vec2::new(local.x_cm, local.z_cm);
    let target = cap
        .target_key
        .and_then(|k| frame.entities.iter().find(|e| (e.id, e.generation) == k))
        .or_else(|| {
            frame
                .entities
                .iter()
                .filter(|e| matches_target(cap.kind, e, &catalog.0))
                .min_by(|a, b| {
                    let da = Vec2::new(a.x_cm, a.z_cm).distance_squared(local_pos);
                    let db = Vec2::new(b.x_cm, b.z_cm).distance_squared(local_pos);
                    da.total_cmp(&db)
                })
        });

    if cap.stage != Stage::WaitActive {
        frame_camera(&mut cam, local, target, cap.top_view);
    }

    match cap.stage {
        Stage::WaitActive => {
            if frame.status == ClientStatus::Active
                && !matches!(asset_catalog.state(), CatalogState::Loading)
                && target.is_some()
                && elapsed >= WARM_UP_S
            {
                cap.target_key = target.map(|t| (t.id, t.generation));
                cap.enter(Stage::Approach, now);
            }
        }
        Stage::Approach => {
            let Some(t) = target else {
                return;
            };
            let dx = (t.x_cm - local.x_cm).round() as i32;
            let dz = (t.z_cm - local.z_cm).round() as i32;
            let dist = ((dx as f32).hypot(dz as f32)).round() as i32;
            if cap.kind == TargetKind::PilotDetour {
                if !cap.pilot_issued {
                    // Right-click a point 2.2 m directly behind the target to visualize Pilot's early detour box.
                    let dir = Vec2::new(dx as f32, dz as f32).normalize_or(Vec2::Y);
                    let goal = tbg_world_core::Position::new(
                        t.x_cm.round() as i32 + (dir.x * 220.0) as i32,
                        t.z_cm.round() as i32 + (dir.y * 220.0) as i32,
                    );
                    orders.give(Order::MoveTo(goal));
                    cap.pilot_issued = true;
                }
                if elapsed >= 2.2 {
                    cap.enter(Stage::HoldPressed, now);
                }
            } else {
                let steer = tbg_world_core::Direction::toward(
                    tbg_world_core::Position::new(
                        local.x_cm.round() as i32,
                        local.z_cm.round() as i32,
                    ),
                    tbg_world_core::Position::new(t.x_cm.round() as i32, t.z_cm.round() as i32),
                );
                walk.heading = Some(steer.components());
                walk.pace = tbg_world_core::Pace::Walk;
                let r_local = footprint(&catalog.0, local.content_ref).unwrap_or(40);
                let r_other = footprint(&catalog.0, t.content_ref).unwrap_or(40);
                if dist <= r_local + r_other + 22 || elapsed >= 4.0 {
                    cap.enter(Stage::HoldPressed, now);
                }
            }
        }
        Stage::HoldPressed => {
            if cap.kind != TargetKind::PilotDetour
                && let Some(t) = target
            {
                let steer = tbg_world_core::Direction::toward(
                    tbg_world_core::Position::new(
                        local.x_cm.round() as i32,
                        local.z_cm.round() as i32,
                    ),
                    tbg_world_core::Position::new(t.x_cm.round() as i32, t.z_cm.round() as i32),
                );
                walk.heading = Some(steer.components());
                walk.pace = tbg_world_core::Pace::Walk;
            }
            if elapsed >= 0.45 {
                cap.enter(Stage::SnapOblique, now);
            }
        }
        Stage::SnapOblique => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(cap.dir.join("oblique.png")));
            cap.wait_frames = 5;
            cap.top_view = true;
            cap.enter(Stage::SnapTop, now);
        }
        Stage::SnapTop => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(cap.dir.join("top.png")));
            cap.wait_frames = 5;
            cap.enter(Stage::Finish, now);
        }
        Stage::Finish => {
            walk.heading = None;
            walk.pace = tbg_world_core::Pace::Walk;
            // Screenshots are read back asynchronously; exiting first drops them.
            let saved = ["oblique.png", "top.png"]
                .iter()
                .all(|name| cap.dir.join(name).exists());
            if !saved && elapsed < SAVE_TIMEOUT_S {
                return;
            }
            let baseline = session.sync.local_baseline_position();
            let pred_cm = (local.x_cm.round() as i32, local.z_cm.round() as i32);
            let base_cm = baseline.map_or(pred_cm, |p| (p.x_cm, p.z_cm));
            let drift_cm = ((pred_cm.0 - base_cm.0) as f32).hypot((pred_cm.1 - base_cm.1) as f32);
            let r_local = footprint(&catalog.0, local.content_ref).unwrap_or(40);
            let report = if let Some(t) = target {
                let tx = t.x_cm.round() as i32;
                let tz = t.z_cm.round() as i32;
                let r_other = footprint(&catalog.0, t.content_ref).unwrap_or(40);
                let center_pred_cm = ((tx - pred_cm.0) as f32).hypot((tz - pred_cm.1) as f32);
                let center_base_cm = ((tx - base_cm.0) as f32).hypot((tz - base_cm.1) as f32);
                let touch_m =
                    bodies.touch_distance((local.id, local.generation), (t.id, t.generation));
                let target_key_str = catalog
                    .0
                    .definition_id(t.content_ref)
                    .map_or("unknown", |d| d.key);
                format!(
                    "{{\n  \"kind\": \"{:?}\",\n  \"local_radius_cm\": {},\n  \"target_key\": \"{}\",\n  \"target_radius_cm\": {},\n  \"local_predicted_cm\": [{}, {}],\n  \"local_baseline_cm\": [{}, {}],\n  \"target_cm\": [{}, {}],\n  \"center_pred_cm\": {:.1},\n  \"center_base_cm\": {:.1},\n  \"prediction_drift_cm\": {:.1},\n  \"bodies_touch_cm\": {}\n}}\n",
                    cap.kind,
                    r_local,
                    target_key_str,
                    r_other,
                    pred_cm.0,
                    pred_cm.1,
                    base_cm.0,
                    base_cm.1,
                    tx,
                    tz,
                    center_pred_cm,
                    center_base_cm,
                    drift_cm,
                    touch_m.map_or("null".to_owned(), |m| format!("{:.1}", m * 100.0)),
                )
            } else {
                "{\"error\":\"target lost\"}\n".to_owned()
            };
            let _ = std::fs::write(cap.dir.join("metrics.json"), report);
            exit.write(AppExit::Success);
        }
    }
}
