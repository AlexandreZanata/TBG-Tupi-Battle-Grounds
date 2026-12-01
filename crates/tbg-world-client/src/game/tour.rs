//! Automated in-game visual verification tour for Explorer Outpost (ADR-0029).
//!
//! Connects as a normal player over WebSocket, waits for all props and avatars
//! to settle, then rides through the plaza, Explorer Lodge, fenced hunting
//! farm (engaging a Young Capybara in PvE), and forest-gate into Outer Forest,
//! saving real rendered screenshots and frame-time telemetry at each stop.

use std::path::PathBuf;

use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use tbg_world_core::{Position, RegionId};
use tbg_world_protocol::EntityLife;

use crate::{
    assets::{AssetInstance, InstanceState},
    scenery::statics::StaticProps,
};

use super::{
    ClientStatus, GameCatalog, GameFrame, Session,
    avatar::CameraOverride,
    orders::{Order, Orders},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    WaitReady,
    CapturePlaza,
    OverviewCamera,
    CaptureOverview,
    WalkToLodge,
    CaptureLodge,
    WalkToFarm,
    EngageFarm,
    CaptureFarm,
    WalkToForestGate,
    WaitForestArrival,
    CaptureForest,
    Finish,
}

#[derive(Resource)]
pub(super) struct OutpostTour {
    dir: PathBuf,
    stage: Stage,
    stage_since: f32,
    frames: u64,
    dt_sum: f64,
    dt_max: f32,
    engaged: bool,
    screenshot_wait: u8,
}

impl OutpostTour {
    pub(super) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            stage: Stage::WaitReady,
            stage_since: 0.0,
            frames: 0,
            dt_sum: 0.0,
            dt_max: 0.0,
            engaged: false,
            screenshot_wait: 0,
        }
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
    catalog: Res<GameCatalog>,
    props: Res<StaticProps>,
    instances: Query<&AssetInstance>,
    mut session: ResMut<Session>,
    mut orders: ResMut<Orders>,
    mut camera: ResMut<CameraOverride>,
    mut tour: ResMut<OutpostTour>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    if tour.stage != Stage::WaitReady && dt > 0.0 {
        tour.frames += 1;
        tour.dt_sum += f64::from(dt);
        tour.dt_max = tour.dt_max.max(dt);
    }
    if tour.screenshot_wait > 0 {
        tour.screenshot_wait -= 1;
        return;
    }
    let Some(local) = frame.entities.iter().find(|e| e.local) else {
        return;
    };
    let elapsed = now - tour.stage_since;
    let at = Position::new(local.x_cm as i32, local.z_cm as i32);

    match tour.stage {
        Stage::WaitReady => {
            let ready = frame.status == ClientStatus::Active
                && props.settled()
                && !instances.is_empty()
                && instances
                    .iter()
                    .all(|i| !matches!(i.state, InstanceState::Loading | InstanceState::Spawning));
            // Also wait ~3.5s after ready so juvenile capybaras finish spawning in the farm.
            if ready && tour.stage_since == 0.0 {
                tour.stage_since = now;
            }
            if ready && tour.stage_since > 0.0 && now - tour.stage_since >= 4.0 {
                let _ = std::fs::create_dir_all(&tour.dir);
                tour.enter(Stage::CapturePlaza, now);
            }
        }
        Stage::CapturePlaza => {
            save(&mut commands, &tour.dir, "01-central-plaza.png");
            tour.screenshot_wait = 6;
            tour.enter(Stage::OverviewCamera, now);
        }
        Stage::OverviewCamera => {
            // Elevated wide overview framing plaza, Explorer Lodge, fenced farm & forest exit.
            let target = Vec3::new(-3.0, 0.8, 3.0);
            camera.0 = Some(Transform::from_xyz(6.0, 32.0, 38.0).looking_at(target, Vec3::Y));
            if elapsed >= 0.4 {
                tour.enter(Stage::CaptureOverview, now);
            }
        }
        Stage::CaptureOverview => {
            save(&mut commands, &tour.dir, "02-outpost-overview.png");
            camera.0 = None;
            tour.screenshot_wait = 6;
            orders.give(Order::MoveTo(Position::new(-1250, -980)));
            tour.enter(Stage::WalkToLodge, now);
        }
        Stage::WalkToLodge => {
            let dist = ((at.x_cm + 1250) as f32).hypot((at.z_cm + 980) as f32);
            if dist < 130.0 || elapsed > 12.0 {
                orders.give(Order::Idle);
                if elapsed > 0.6 {
                    tour.enter(Stage::CaptureLodge, now);
                }
            } else if orders.order == Order::Idle {
                orders.give(Order::MoveTo(Position::new(-1250, -980)));
            }
        }
        Stage::CaptureLodge => {
            if elapsed >= 0.6 {
                save(&mut commands, &tour.dir, "03-explorer-lodge.png");
                tour.screenshot_wait = 6;
                orders.give(Order::MoveTo(Position::new(-1940, 1750)));
                tour.enter(Stage::WalkToFarm, now);
            }
        }
        Stage::WalkToFarm => {
            let dist = ((at.x_cm + 1940) as f32).hypot((at.z_cm - 1750) as f32);
            if dist < 180.0 || elapsed > 16.0 {
                orders.give(Order::Idle);
                tour.enter(Stage::EngageFarm, now);
            } else if orders.order == Order::Idle {
                orders.give(Order::MoveTo(Position::new(-1940, 1750)));
            }
        }
        Stage::EngageFarm => {
            if !tour.engaged {
                let nearest = frame
                    .entities
                    .iter()
                    .filter(|e| {
                        e.life == EntityLife::Live
                            && catalog
                                .0
                                .definition_id(e.content_ref)
                                .is_some_and(|id| id.key == "capybara-juvenile")
                    })
                    .min_by(|a, b| {
                        let d = |e: &&super::RenderEntity| {
                            (e.x_cm - local.x_cm).hypot(e.z_cm - local.z_cm)
                        };
                        d(a).total_cmp(&d(b))
                    });
                if let Some(target) = nearest {
                    let key = (target.id, target.generation);
                    let elapsed_clock = session.clock.elapsed();
                    session
                        .sync
                        .select_pointer_target(&catalog.0, Some(key), elapsed_clock);
                    orders.give(Order::Engage(key));
                    tour.engaged = true;
                }
            }
            if (tour.engaged && elapsed >= 1.6) || elapsed >= 5.0 {
                tour.enter(Stage::CaptureFarm, now);
            }
        }
        Stage::CaptureFarm => {
            save(&mut commands, &tour.dir, "04-hunting-farm-pve.png");
            tour.screenshot_wait = 6;
            orders.give(Order::MoveTo(Position::new(3200, 0)));
            tour.enter(Stage::WalkToForestGate, now);
        }
        Stage::WalkToForestGate => {
            if frame.region_id == RegionId::new(2) {
                orders.give(Order::Idle);
                tour.enter(Stage::WaitForestArrival, now);
            } else if elapsed > 28.0 {
                // Capture gate view even if transfer is still settling.
                tour.enter(Stage::CaptureForest, now);
            } else if orders.order == Order::Idle {
                // Step smoothly out of farm gate, then directly east into forest-gate.
                let next = if at.z_cm > 850 {
                    Position::new(-1940, 700)
                } else if at.x_cm < 200 {
                    Position::new(400, 0)
                } else {
                    Position::new(3200, 0)
                };
                orders.give(Order::MoveTo(next));
            }
        }
        Stage::WaitForestArrival => {
            if props.settled() && elapsed >= 1.8 {
                tour.enter(Stage::CaptureForest, now);
            }
        }
        Stage::CaptureForest => {
            save(&mut commands, &tour.dir, "05-outer-forest-transition.png");
            tour.screenshot_wait = 8;
            tour.enter(Stage::Finish, now);
        }
        Stage::Finish => {
            let avg_ms = if tour.frames > 0 {
                (tour.dt_sum / tour.frames as f64) * 1000.0
            } else {
                0.0
            };
            let avg_fps = if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 };
            let report = format!(
                "{{\n  \"frames\": {},\n  \"avg_frame_ms\": {:.2},\n  \"max_frame_ms\": {:.2},\n  \"avg_fps\": {:.1},\n  \"final_region\": {:?}\n}}\n",
                tour.frames,
                avg_ms,
                tour.dt_max * 1000.0,
                avg_fps,
                frame.region_id.map(RegionId::get)
            );
            let _ = std::fs::write(tour.dir.join("tour-metrics.json"), report);
            exit.write(AppExit::Success);
        }
    }
}

fn save(commands: &mut Commands, dir: &std::path::Path, filename: &str) {
    let path = dir.join(filename);
    info!("Outpost tour saving screenshot {}", path.display());
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}
