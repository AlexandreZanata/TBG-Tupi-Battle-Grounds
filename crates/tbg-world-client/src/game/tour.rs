//! Automated in-game GPU visual verification tour (ADR-0029 & ADR-0030).
//!
//! Connects as a normal player over WebSocket (wire v1.7), waits for all props
//! and avatars to settle, then exercises and captures real GPU-rendered
//! screenshots + microsecond telemetry across every showcase front:
//!   01. Sleek Dino Storm HUD + Bottom-Left Hunter's Bag at Central Plaza
//!   02. Open Hunter's Bag drawer (2 bags + 3 3D weapons) + Carabina equipped
//!   03. Riding into Casa da Montaria yard with the 7-dinosaur Stable modal open
//!   04. Carnotaurus Crimson mounted close-up (fitted saddle + Leg IK + Bacamarte)
//!   05. Ankylosaurus Ember mounted close-up (fitted saddle + Leg IK + Carabina)
//!   06. Mounted Raptor shooting in the Hunting Farm (single muzzle shot + Target Bar)
//!   07. F8 Physical Diagnostic Lab overlay (Space Blocking rings + IK + sockets + timings)
//!   08. Settings modal in Portuguese (`Configurações` + `Português` + `Áudio`)
//!   09. Live-switched Settings modal in English (`Settings` + `Language` + `Audio`)

mod frontier;
mod rider_audit;

use std::{
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{SyncSender, sync_channel},
    },
    thread::{self, JoinHandle},
};

use bevy::{
    app::AppExit,
    ecs::system::SystemParam,
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    },
};
use tbg_world_core::{Position, RegionId};
use tbg_world_protocol::EntityLife;

use crate::{
    assets::{AssetInstance, InstanceState},
    scenery::statics::StaticProps,
};

use super::{
    ClientStatus, GameCatalog, GameFrame, Session,
    autofarm::AutoFarmState,
    avatar::CameraOverride,
    diagnostics_overlay::DiagnosticLab,
    hunter_bag::HunterBagState,
    i18n::LanguagePreference,
    ik::MotionPerfStats,
    orders::{Order, Orders},
    settings::SettingsState,
    stable::StableUiState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    WaitReady,
    CapturePlazaHud,
    TriggerBagAndCarbine,
    WaitBagAndCarbine,
    CaptureBagDrawer,
    ArsenalBag(bool),
    ArsenalInspect(u8, bool),
    ArsenalDismount,
    BeginWalkToStable,
    WalkToStable,
    OpenStableModal,
    CaptureStableModal,
    TriggerCarnotaurus,
    WaitCarnotaurus,
    CaptureCarnotaurusClose,
    TriggerAnkylosaurus,
    WaitAnkylosaurus,
    CaptureAnkylosaurusClose,
    BeginWalkFarm,
    WalkToFarm,
    EngageFarmShoot,
    CaptureFarmShooting,
    EnableDiagnosticLab,
    CaptureDiagnosticLab,
    OpenSettingsPtBr,
    CaptureSettingsPtBr,
    SwitchSettingsEnUs,
    CaptureSettingsEnUs,
    Frontier(frontier::Stop),
    Rider(rider_audit::Step),
    Finish,
}

#[derive(Resource)]
pub(super) struct OutpostTour {
    dir: PathBuf,
    stage: Stage,
    rider: rider_audit::Audit,
    stage_since: f32,
    frames: u64,
    dt_sum: f64,
    dt_max: f32,
    frame_times: Vec<f32>,
    missing: Vec<&'static str>,
    focus_since: Option<f32>,
    retry_at: f32,
    shot_seq: u16,
    ik_us_sum: u64,
    aim_us_sum: u64,
    sec_us_sum: u64,
    max_leg_ik: u16,
    max_hand_ik: u16,
    engaged: bool,
    screenshot_wait: u8,
    video: Option<TourVideo>,
}

struct TourVideo {
    tx: Option<SyncSender<(u32, u32, &'static str, Vec<u8>)>>,
    in_flight: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    next_frame_at: f32,
}

impl TourVideo {
    fn from_env() -> Option<Self> {
        let out_path = std::env::var_os("TBG_TOUR_VIDEO_OUT")?;
        if out_path.is_empty() {
            return None;
        }
        let (tx, rx) = sync_channel::<(u32, u32, &'static str, Vec<u8>)>(8);
        let worker = thread::Builder::new()
            .name("tbg-tour-ffmpeg".to_owned())
            .spawn(move || {
                let mut child = None::<std::process::Child>;
                let mut stdin = None::<std::process::ChildStdin>;
                while let Ok((w, h, pix_fmt, bytes)) = rx.recv() {
                    if child.is_none() {
                        let size = format!("{w}x{h}");
                        match Command::new("ffmpeg")
                            .args([
                                "-y",
                                "-v",
                                "warning",
                                "-f",
                                "rawvideo",
                                "-pix_fmt",
                                pix_fmt,
                                "-s",
                                &size,
                                "-r",
                                "24",
                                "-i",
                                "pipe:0",
                                "-vf",
                                "scale=trunc(iw/2)*2:trunc(ih/2)*2",
                                "-c:v",
                                "libx264",
                                "-preset",
                                "veryfast",
                                "-crf",
                                "19",
                                "-pix_fmt",
                                "yuv420p",
                                "-movflags",
                                "+faststart",
                            ])
                            .arg(&out_path)
                            .stdin(Stdio::piped())
                            .spawn()
                        {
                            Ok(mut proc) => {
                                stdin = proc.stdin.take();
                                child = Some(proc);
                            }
                            Err(err) => {
                                warn!("Tour ffmpeg spawn failed: {err}");
                                break;
                            }
                        }
                    }
                    if let Some(writer) = stdin.as_mut()
                        && writer.write_all(&bytes).is_err()
                    {
                        break;
                    }
                }
                if let Some(mut writer) = stdin.take() {
                    let _ = writer.flush();
                }
                if let Some(mut proc) = child.take() {
                    let _ = proc.wait();
                }
            })
            .ok()?;
        Some(Self {
            tx: Some(tx),
            in_flight: Arc::new(AtomicBool::new(false)),
            worker: Some(worker),
            next_frame_at: 0.0,
        })
    }

    fn maybe_capture(&mut self, commands: &mut Commands, now: f32) {
        if now < self.next_frame_at || self.in_flight.swap(true, Ordering::AcqRel) {
            return;
        }
        let Some(tx) = self.tx.clone() else {
            self.in_flight.store(false, Ordering::Release);
            return;
        };
        self.next_frame_at = now + (1.0 / 24.0);
        let in_flight = self.in_flight.clone();
        commands.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>| {
                let pix_fmt = match captured.image.texture_descriptor.format {
                    TextureFormat::Bgra8Unorm | TextureFormat::Bgra8UnormSrgb => "bgra",
                    _ => "rgba",
                };
                if let Some(bytes) = captured.image.data.clone() {
                    let _ = tx.try_send((
                        captured.image.width(),
                        captured.image.height(),
                        pix_fmt,
                        bytes,
                    ));
                }
                in_flight.store(false, Ordering::Release);
            },
        );
    }
}

impl Drop for TourVideo {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl OutpostTour {
    pub(super) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            stage: Stage::WaitReady,
            rider: Default::default(),
            stage_since: 0.0,
            frames: 0,
            dt_sum: 0.0,
            dt_max: 0.0,
            frame_times: Vec::new(),
            missing: Vec::new(),
            focus_since: None,
            retry_at: 0.0,
            shot_seq: 0,
            ik_us_sum: 0,
            aim_us_sum: 0,
            sec_us_sum: 0,
            max_leg_ik: 0,
            max_hand_ik: 0,
            engaged: false,
            screenshot_wait: 0,
            video: TourVideo::from_env(),
        }
    }

    fn enter(&mut self, next: Stage, now: f32) {
        info!("Visual tour stage {next:?}");
        self.focus_since = None;
        self.retry_at = 0.0;
        self.stage = next;
        self.stage_since = now;
    }
}

#[derive(SystemParam)]
pub(super) struct TourUi<'w> {
    bag: ResMut<'w, HunterBagState>,
    mounting: ResMut<'w, super::mounting::Mounting>,
    autofarm: ResMut<'w, AutoFarmState>,
    stable: ResMut<'w, StableUiState>,
    settings: ResMut<'w, SettingsState>,
    diag: ResMut<'w, DiagnosticLab>,
    perf: Res<'w, MotionPerfStats>,
    map: ResMut<'w, super::map::TacticalMap>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut commands: Commands,
    time: Res<Time<Real>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    props: Res<StaticProps>,
    instances: Query<&AssetInstance>,
    pending_captures: Query<(), With<Screenshot>>,
    mut session: ResMut<Session>,
    mut orders: ResMut<Orders>,
    mut camera: ResMut<CameraOverride>,
    mut ui: TourUi,
    mut tour: ResMut<OutpostTour>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    if tour.stage != Stage::WaitReady && dt > 0.0 {
        tour.frames += 1;
        tour.dt_sum += f64::from(dt);
        tour.frame_times.push(dt);
        tour.dt_max = tour.dt_max.max(dt);
        tour.ik_us_sum += u64::from(ui.perf.ik_us);
        tour.aim_us_sum += u64::from(ui.perf.aim_us);
        tour.sec_us_sum += u64::from(ui.perf.secondary_us);
        tour.max_leg_ik = tour.max_leg_ik.max(ui.perf.active_leg_ik);
        tour.max_hand_ik = tour.max_hand_ik.max(ui.perf.active_hand_ik);
    }
    if tour.screenshot_wait > 0 {
        tour.screenshot_wait -= 1;
        return;
    }
    if tour.stage != Stage::WaitReady
        && tour.stage != Stage::Finish
        && let Some(video) = tour.video.as_mut()
    {
        video.maybe_capture(&mut commands, now);
    }
    let Some(local) = frame.entities.iter().find(|e| e.local) else {
        return;
    };
    let elapsed = now - tour.stage_since;
    let at = Position::new(local.x_cm as i32, local.z_cm as i32);
    let pos_m = Vec3::new(local.draw_x_cm * 0.01, 0.0, local.draw_z_cm * 0.01);

    match tour.stage {
        Stage::WaitReady => {
            let ready = frame.status == ClientStatus::Active
                && props.settled()
                && !instances.is_empty()
                && instances
                    .iter()
                    .all(|i| !matches!(i.state, InstanceState::Loading | InstanceState::Spawning));
            if ready && tour.stage_since == 0.0 {
                tour.stage_since = now;
            }
            if ready && tour.stage_since > 0.0 && now - tour.stage_since >= 3.2 {
                let _ = std::fs::create_dir_all(&tour.dir);
                let next = if let Some(mode) = std::env::var_os("TBG_TOUR_RIDER_AUDIT") {
                    tour.rider.begin(mode == "tail", mode == "arsenal");
                    Stage::Rider(rider_audit::Step::Walk)
                } else if std::env::var("TBG_TOUR_ARSENAL").as_deref() == Ok("foot") {
                    Stage::BeginWalkFarm
                } else if std::env::var_os("TBG_TOUR_ARSENAL").is_some() {
                    Stage::ArsenalBag(false)
                } else {
                    Stage::CapturePlazaHud
                };
                tour.enter(next, now);
            }
        }
        Stage::ArsenalBag(english) => {
            let language = if english {
                LanguagePreference::EnUs
            } else {
                LanguagePreference::PtBr
            };
            if ui.settings.language != language {
                ui.settings.language = language;
                ui.settings.locale_changed_seq = ui.settings.locale_changed_seq.wrapping_add(1);
            }
            ui.bag.open = true;
            ui.bag.active_bag = 1;
            if local.weapon_id != 4 {
                if elapsed > tour.retry_at {
                    ui.bag.requested_weapon = Some(4);
                    tour.retry_at = elapsed + 0.5;
                }
                return;
            }
            if elapsed < 0.8 {
                return;
            }
            save(
                &mut commands,
                &tour.dir,
                if english {
                    "bag-en-US.png"
                } else {
                    "bag-pt-BR.png"
                },
            );
            tour.screenshot_wait = 6;
            let next = if english {
                Stage::ArsenalInspect(3, false)
            } else {
                Stage::ArsenalBag(true)
            };
            tour.enter(next, now);
        }
        Stage::ArsenalInspect(id, english) => {
            ui.bag.open = false;
            let language = if english {
                LanguagePreference::EnUs
            } else {
                LanguagePreference::PtBr
            };
            if ui.settings.language != language {
                ui.settings.language = language;
                ui.settings.locale_changed_seq = ui.settings.locale_changed_seq.wrapping_add(1);
            }
            let peer = frame.entities.iter().find(|e| {
                !e.local
                    && e.weapon_id == id
                    && e.life == EntityLife::Live
                    && catalog.0.definition_id(e.content_ref).is_some_and(|d| {
                        matches!(
                            d.kind,
                            tbg_world_core::content::DefinitionKind::Rider
                                | tbg_world_core::content::DefinitionKind::Mount
                        )
                    })
            });
            if let Some(peer) = peer {
                let key = (peer.id, peer.generation);
                if orders.order != Order::Follow(key) {
                    orders.give(Order::Follow(key));
                }
                let since = *tour.focus_since.get_or_insert(now);
                if now - since < 0.32 {
                    return;
                }
                let name = format!(
                    "remote-w{id}-{}.png",
                    if english { "en-US" } else { "pt-BR" }
                );
                save(&mut commands, &tour.dir, &name);
                tour.screenshot_wait = 5;
            } else {
                tour.focus_since = None;
                if elapsed < 12.0 {
                    return;
                }
                tour.missing.push("arsenal remote inspect");
            }
            let next = if id < 5 {
                Stage::ArsenalInspect(id + 1, english)
            } else if !english {
                Stage::ArsenalInspect(3, true)
            } else {
                Stage::BeginWalkFarm
            };
            tour.enter(next, now);
        }
        Stage::ArsenalDismount => {
            if catalog
                .0
                .definition_id(local.content_ref)
                .is_some_and(|d| d.kind == tbg_world_core::content::DefinitionKind::Rider)
                && local.action != crate::game::sync::ACTION_DISMOUNTING
            {
                tour.enter(Stage::Frontier(frontier::Stop::Equip(3)), now);
            } else if elapsed > 8.0 {
                tour.missing.push("arsenal dismount");
                tour.enter(Stage::Finish, now);
            } else if elapsed >= tour.retry_at
                && local.action != crate::game::sync::ACTION_DISMOUNTING
            {
                ui.mounting.requested = true;
                tour.retry_at = elapsed + 1.2;
            }
        }
        Stage::CapturePlazaHud => {
            // Pure closed-bag Dino Storm frontier HUD at Central Plaza.
            save(&mut commands, &tour.dir, "01-dino-storm-hud-plaza.png");
            tour.screenshot_wait = 6;
            tour.enter(Stage::TriggerBagAndCarbine, now);
        }
        Stage::TriggerBagAndCarbine => {
            ui.bag.open = true;
            ui.bag.active_bag = 1; // Showcase Mochila de Explorador (12 slots)
            ui.bag.requested_weapon = Some(2); // Equip Carabina de Explorador authoritatively!
            tour.enter(Stage::WaitBagAndCarbine, now);
        }
        Stage::WaitBagAndCarbine => {
            let settled = local.weapon_id == 2
                && instances
                    .iter()
                    .all(|i| !matches!(i.state, InstanceState::Loading | InstanceState::Spawning));
            if (settled && elapsed >= 0.8) || elapsed >= 3.5 {
                tour.enter(Stage::CaptureBagDrawer, now);
            }
        }
        Stage::CaptureBagDrawer => {
            // Open Hunter's Bag drawer cleanly below HUD crest + Carabina equipped!
            save(&mut commands, &tour.dir, "02-hunter-bag-open-carbine.png");
            tour.screenshot_wait = 6;
            tour.enter(Stage::BeginWalkToStable, now);
        }
        Stage::BeginWalkToStable => {
            ui.bag.open = false;
            orders.give(Order::MoveTo(Position::new(1550, -1180)));
            tour.enter(Stage::WalkToStable, now);
        }
        Stage::WalkToStable => {
            let dist = ((at.x_cm - 1550) as f32).hypot((at.z_cm + 1180) as f32);
            if (ui.stable.in_zone && dist < 180.0) || elapsed > 16.0 {
                orders.give(Order::Idle);
                ui.stable.open = true;
                tour.enter(Stage::OpenStableModal, now);
            } else if orders.order == Order::Idle {
                orders.give(Order::MoveTo(Position::new(1550, -1180)));
            }
        }
        Stage::OpenStableModal => {
            // Frame Casa da Montaria timber stable + yard behind the 7-dinosaur modal!
            camera.0 = Some(
                Transform::from_xyz(pos_m.x - 4.0, 5.2, pos_m.z + 7.2)
                    .looking_at(Vec3::new(15.5, 1.4, -15.5), Vec3::Y),
            );
            if elapsed >= 0.7 {
                tour.enter(Stage::CaptureStableModal, now);
            }
        }
        Stage::CaptureStableModal => {
            save(&mut commands, &tour.dir, "03-casa-da-montaria-panel.png");
            tour.screenshot_wait = 6;
            tour.enter(Stage::TriggerCarnotaurus, now);
        }
        Stage::TriggerCarnotaurus => {
            ui.stable.open = false;
            ui.stable.requested_mount = Some("carnotaurus-crimson");
            ui.bag.requested_weapon = Some(1); // Equip Bacamarte de Silex!
            tour.enter(Stage::WaitCarnotaurus, now);
        }
        Stage::WaitCarnotaurus => {
            let is_carno = catalog
                .0
                .definition_id(local.content_ref)
                .is_some_and(|id| id.key == "carnotaurus-crimson");
            let settled = is_carno
                && local.weapon_id == 1
                && instances
                    .iter()
                    .all(|i| !matches!(i.state, InstanceState::Loading | InstanceState::Spawning));
            // Close 3/4 side portrait framing rider's boots locked in stirrups + fitted saddle + Bacamarte!
            camera.0 = Some(
                Transform::from_xyz(pos_m.x + 2.8, 2.05, pos_m.z + 2.9)
                    .looking_at(Vec3::new(pos_m.x, 1.45, pos_m.z), Vec3::Y),
            );
            if (settled && elapsed >= 1.1) || elapsed >= 4.5 {
                tour.enter(Stage::CaptureCarnotaurusClose, now);
            }
        }
        Stage::CaptureCarnotaurusClose => {
            save(&mut commands, &tour.dir, "04-carnotaurus-mounted-close.png");
            tour.screenshot_wait = 6;
            tour.enter(Stage::TriggerAnkylosaurus, now);
        }
        Stage::TriggerAnkylosaurus => {
            ui.stable.requested_mount = Some("ankylosaurus-ember");
            ui.bag.requested_weapon = Some(2); // Carabina on Ankylosaurus!
            tour.enter(Stage::WaitAnkylosaurus, now);
        }
        Stage::WaitAnkylosaurus => {
            let is_anky = catalog
                .0
                .definition_id(local.content_ref)
                .is_some_and(|id| id.key == "ankylosaurus-ember");
            let settled = is_anky
                && local.weapon_id == 2
                && instances
                    .iter()
                    .all(|i| !matches!(i.state, InstanceState::Loading | InstanceState::Spawning));
            camera.0 = Some(
                Transform::from_xyz(pos_m.x + 2.9, 1.95, pos_m.z + 2.8)
                    .looking_at(Vec3::new(pos_m.x, 1.18, pos_m.z), Vec3::Y),
            );
            if (settled && elapsed >= 1.1) || elapsed >= 4.5 {
                tour.enter(Stage::CaptureAnkylosaurusClose, now);
            }
        }
        Stage::CaptureAnkylosaurusClose => {
            save(
                &mut commands,
                &tour.dir,
                "05-ankylosaurus-mounted-close.png",
            );
            tour.screenshot_wait = 6;
            tour.enter(Stage::BeginWalkFarm, now);
        }
        Stage::BeginWalkFarm => {
            ui.bag.open = false;
            camera.0 = None;
            ui.stable.requested_mount = Some("starter-mount");
            ui.bag.requested_weapon = Some(2); // Carabina de Explorador in Hunting Farm!
            orders.give(Order::MoveTo(Position::new(-1940, 1750)));
            tour.enter(Stage::WalkToFarm, now);
        }
        Stage::WalkToFarm => {
            let dist = ((at.x_cm + 1940) as f32).hypot((at.z_cm - 1750) as f32);
            if dist < 200.0 || elapsed > 24.0 {
                orders.give(Order::Idle);
                let next = if std::env::var("TBG_TOUR_ARSENAL").as_deref() == Ok("foot") {
                    Stage::ArsenalDismount
                } else if std::env::var_os("TBG_TOUR_ARSENAL").is_some() {
                    Stage::Frontier(frontier::Stop::Equip(3))
                } else {
                    Stage::EngageFarmShoot
                };
                tour.enter(next, now);
            } else if orders.order == Order::Idle {
                let next = if at.z_cm < 100 {
                    Position::new(-400, 600)
                } else {
                    Position::new(-1940, 1750)
                };
                orders.give(Order::MoveTo(next));
            }
        }
        Stage::EngageFarmShoot => {
            if !tour.engaged {
                ui.autofarm.toggle("capybara-juvenile", pos_m);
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
                    orders.melee_brawl = true;
                    tour.engaged = true;
                }
            }
            if (tour.engaged
                && (local.action == super::sync::ACTION_DUAL_ATTACK
                    || (elapsed >= 2.2
                        && matches!(
                            local.action,
                            super::sync::ACTION_SHOOT | super::sync::ACTION_DUAL_ATTACK
                        ))))
                || elapsed >= 5.2
            {
                tour.enter(Stage::CaptureFarmShooting, now);
            }
        }
        Stage::CaptureFarmShooting => {
            // Pure gameplay shooting frame (F8 NOT enabled yet!)
            save(
                &mut commands,
                &tour.dir,
                "06-raptor-shooting-farm-single-bolt.png",
            );
            tour.screenshot_wait = 6;
            tour.enter(Stage::EnableDiagnosticLab, now);
        }
        Stage::EnableDiagnosticLab => {
            ui.diag.enabled = true;
            camera.0 = Some(
                Transform::from_xyz(pos_m.x + 2.8, 2.35, pos_m.z + 3.2)
                    .looking_at(Vec3::new(pos_m.x, 1.10, pos_m.z), Vec3::Y),
            );
            if elapsed >= 0.7 {
                tour.enter(Stage::CaptureDiagnosticLab, now);
            }
        }
        Stage::CaptureDiagnosticLab => {
            save(&mut commands, &tour.dir, "07-diagnostic-lab-f8.png");
            tour.screenshot_wait = 6;
            tour.enter(Stage::OpenSettingsPtBr, now);
        }
        Stage::OpenSettingsPtBr => {
            if !ui.settings.open || ui.settings.language != LanguagePreference::PtBr {
                ui.diag.enabled = false;
                ui.settings.language = LanguagePreference::PtBr;
                ui.settings.open = true;
                ui.settings.locale_changed_seq = ui.settings.locale_changed_seq.wrapping_add(1);
            }
            if elapsed >= 0.6 {
                tour.enter(Stage::CaptureSettingsPtBr, now);
            }
        }
        Stage::CaptureSettingsPtBr => {
            save(&mut commands, &tour.dir, "08-settings-pt-br.png");
            tour.screenshot_wait = 6;
            tour.enter(Stage::SwitchSettingsEnUs, now);
        }
        Stage::SwitchSettingsEnUs => {
            if ui.settings.language != LanguagePreference::EnUs {
                ui.settings.language = LanguagePreference::EnUs;
                ui.settings.open = true;
                ui.settings.locale_changed_seq = ui.settings.locale_changed_seq.wrapping_add(1);
            }
            if elapsed >= 0.6 {
                tour.enter(Stage::CaptureSettingsEnUs, now);
            }
        }
        Stage::CaptureSettingsEnUs => {
            save(&mut commands, &tour.dir, "09-settings-en-us.png");
            tour.screenshot_wait = 8;
            tour.enter(Stage::Frontier(frontier::Stop::Equip(0)), now);
        }
        Stage::Frontier(stop) => {
            let settled = props.settled()
                && instances
                    .iter()
                    .all(|i| !matches!(i.state, InstanceState::Loading | InstanceState::Spawning));
            frontier::step(
                stop,
                &mut commands,
                now,
                &frame,
                &catalog,
                &mut session,
                &mut orders,
                &mut camera,
                &mut ui,
                &mut tour,
                pos_m,
                settled,
            );
        }
        Stage::Rider(s) => rider_audit::step(
            s,
            now,
            &frame,
            local,
            &catalog,
            &mut session,
            &mut orders,
            &mut camera,
            &mut ui,
            &mut tour,
            &mut commands,
        ),
        Stage::Finish => {
            // The render world sends asynchronous readbacks to the main world; exiting
            // immediately after a request can leave the last PNG unwritten.
            if !pending_captures.is_empty() {
                if elapsed < 12.0 {
                    return;
                }
                tour.missing.push("framebuffer-readback-timeout");
            }
            tour.video.take();
            // Restoring the previous skin would otherwise despawn the photographed rider.
            tour.rider.restore(&mut ui.settings);
            let frames = tour.frames.max(1);
            let avg_ms = (tour.dt_sum / frames as f64) * 1000.0;
            let avg_fps = if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 };
            tour.frame_times.sort_unstable_by(|a, b| b.total_cmp(a));
            let slow = &tour.frame_times[..tour.frame_times.len().div_ceil(100)];
            let low_fps = slow.len() as f64
                / slow
                    .iter()
                    .map(|t| f64::from(*t))
                    .sum::<f64>()
                    .max(f64::EPSILON);
            let report = serde_json::json!({
                "frames": tour.frames, "avg_frame_ms": avg_ms,
                "max_frame_ms": tour.dt_max * 1000.0, "avg_fps": avg_fps, "fps_1pct_low": low_fps,
                "avg_ik_us": tour.ik_us_sum as f64 / frames as f64, "avg_aim_us": tour.aim_us_sum as f64 / frames as f64,
                "avg_secondary_us": tour.sec_us_sum as f64 / frames as f64, "max_active_leg_ik": tour.max_leg_ik,
                "max_active_hand_ik": tour.max_hand_ik, "final_region": frame.region_id.map(RegionId::get), "missing_captures": tour.missing
            });
            if let Err(error) = std::fs::write(
                tour.dir.join("motion-tour-metrics.json"),
                report.to_string(),
            ) {
                error!("Could not write visual tour metrics: {error}");
            }
            exit.write(AppExit::Success);
        }
    }
}

fn save(commands: &mut Commands, dir: &std::path::Path, filename: &str) {
    let path = dir.join(filename);
    info!("Motion visual tour saving screenshot {}", path.display());
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}
