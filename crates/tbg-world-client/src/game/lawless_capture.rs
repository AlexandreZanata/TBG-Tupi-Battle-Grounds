//! Automated native-only Lawless Frontier visual verification capture (`TBG_LAWLESS_SNAP_DIR`).
//! Zero overhead in normal player sessions (only installed when the env var is set).

use std::path::PathBuf;

use bevy::{
    app::AppExit,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use tbg_world_core::RegionId;
use tbg_world_protocol::{
    CaravanAction, ChatAction, ChatChannel, ClanAction, PartyAction, WorldEventAction,
};

use super::{
    ClientStatus, GameCatalog, GameFrame, Link, Session,
    lawless_ui::{LawlessModal, LawlessUiState},
    map::TacticalMap,
    send,
};
use crate::assets::{AssetCatalog, CatalogState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    WaitActive,
    CaptureHudChat,
    OpenMapGreen,
    CaptureMapGreen,
    ShowMapRed,
    CaptureMapRed,
    OpenEvents,
    CaptureEvents,
    OpenCaravan,
    CaptureCaravan,
    OpenClan,
    CaptureClan,
    OpenParty,
    CaptureParty,
    Finish,
}

#[derive(Resource)]
pub(super) struct LawlessCapture {
    dir: PathBuf,
    stage: Stage,
    since: f32,
    wait_frames: u8,
}

impl LawlessCapture {
    pub(super) fn from_env() -> Option<Self> {
        let dir = std::env::var_os("TBG_LAWLESS_SNAP_DIR").map(PathBuf::from)?;
        let _ = std::fs::create_dir_all(&dir);
        Some(Self {
            dir,
            stage: Stage::WaitActive,
            since: 0.0,
            wait_frames: 0,
        })
    }

    fn enter(&mut self, next: Stage, now: f32) {
        self.stage = next;
        self.since = now;
    }
}

fn shoot(commands: &mut Commands, dir: &std::path::Path, file: &str) {
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(dir.join(file)));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut commands: Commands,
    time: Res<Time<Real>>,
    frame: Res<GameFrame>,
    assets: Res<AssetCatalog>,
    catalog: Res<GameCatalog>,
    mut images: ResMut<Assets<Image>>,
    mut map: ResMut<TacticalMap>,
    mut ui: ResMut<LawlessUiState>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
    mut cap: ResMut<LawlessCapture>,
    mut exit: MessageWriter<AppExit>,
) {
    if cap.wait_frames > 0 {
        cap.wait_frames -= 1;
        return;
    }
    let now = time.elapsed_secs();
    let elapsed = now - cap.since;

    if cap.stage == Stage::WaitActive && elapsed > 30.0 {
        exit.write(AppExit::error());
        return;
    }

    match cap.stage {
        Stage::WaitActive => {
            if frame.status == ClientStatus::Active
                && frame.region_id.is_some()
                && !matches!(assets.state(), CatalogState::Loading)
                && elapsed >= 2.2
            {
                let t = session.clock.elapsed();
                if let Some(conn) = link.0.as_mut() {
                    if let Some(m) = session.sync.prepare_chat(
                        ChatAction::Send {
                            channel: ChatChannel::Local,
                            text: "Fronteira Sem Lei verificada ao vivo!".into(),
                        },
                        t,
                    ) {
                        send(&mut session.sync, &catalog.0, conn, &m, t);
                    }
                    if let Some(m) = session
                        .sync
                        .prepare_world_event(WorldEventAction::Inspect, t)
                    {
                        send(&mut session.sync, &catalog.0, conn, &m, t);
                    }
                }
                cap.enter(Stage::CaptureHudChat, now);
            }
        }
        Stage::CaptureHudChat => {
            if elapsed >= 0.8 {
                shoot(&mut commands, &cap.dir, "01-city-green-hud-chat.png");
                cap.wait_frames = 8;
                cap.enter(Stage::OpenMapGreen, now);
            }
        }
        Stage::OpenMapGreen => {
            map.open = true;
            cap.enter(Stage::CaptureMapGreen, now);
        }
        Stage::CaptureMapGreen => {
            if elapsed >= 0.6 {
                shoot(&mut commands, &cap.dir, "02-full-map-city-green.png");
                cap.wait_frames = 8;
                cap.enter(Stage::ShowMapRed, now);
            }
        }
        Stage::ShowMapRed => {
            if let Some(local) = frame.region_id
                && let Some(highlands) = RegionId::new(4)
            {
                map.show(highlands, local, &catalog.0, &mut images);
            }
            cap.enter(Stage::CaptureMapRed, now);
        }
        Stage::CaptureMapRed => {
            if elapsed >= 0.7 {
                shoot(
                    &mut commands,
                    &cap.dir,
                    "03-full-map-highlands-red-events.png",
                );
                cap.wait_frames = 8;
                cap.enter(Stage::OpenEvents, now);
            }
        }
        Stage::OpenEvents => {
            map.open = false;
            ui.open_modal(LawlessModal::Events);
            let t = session.clock.elapsed();
            if let Some(conn) = link.0.as_mut()
                && let Some(m) = session
                    .sync
                    .prepare_world_event(WorldEventAction::Inspect, t)
            {
                send(&mut session.sync, &catalog.0, conn, &m, t);
            }
            cap.enter(Stage::CaptureEvents, now);
        }
        Stage::CaptureEvents => {
            if elapsed >= 0.7 {
                shoot(&mut commands, &cap.dir, "04-world-events-modal.png");
                cap.wait_frames = 8;
                cap.enter(Stage::OpenCaravan, now);
            }
        }
        Stage::OpenCaravan => {
            ui.open_modal(LawlessModal::Caravan);
            let t = session.clock.elapsed();
            if let Some(conn) = link.0.as_mut()
                && let Some(m) = session.sync.prepare_caravan(0, CaravanAction::Inspect, t)
            {
                send(&mut session.sync, &catalog.0, conn, &m, t);
            }
            cap.enter(Stage::CaptureCaravan, now);
        }
        Stage::CaptureCaravan => {
            if elapsed >= 0.7 {
                shoot(&mut commands, &cap.dir, "05-caravan-contracts-modal.png");
                cap.wait_frames = 8;
                cap.enter(Stage::OpenClan, now);
            }
        }
        Stage::OpenClan => {
            ui.open_modal(LawlessModal::Clan);
            let t = session.clock.elapsed();
            if let Some(conn) = link.0.as_mut()
                && let Some(m) = session.sync.prepare_clan(
                    0,
                    ClanAction::Create {
                        name: "Fronteira Livre".into(),
                        tag: "FRL".into(),
                        emblem: 1,
                        description: "Cla de verificacao ADR-0057".into(),
                    },
                    t,
                )
            {
                send(&mut session.sync, &catalog.0, conn, &m, t);
            }
            cap.enter(Stage::CaptureClan, now);
        }
        Stage::CaptureClan => {
            if elapsed >= 0.9 {
                shoot(&mut commands, &cap.dir, "06-clan-hall-modal.png");
                cap.wait_frames = 8;
                cap.enter(Stage::OpenParty, now);
            }
        }
        Stage::OpenParty => {
            ui.open_modal(LawlessModal::Party);
            let t = session.clock.elapsed();
            if let Some(conn) = link.0.as_mut()
                && let Some(m) = session.sync.prepare_party(0, PartyAction::Create, t)
            {
                send(&mut session.sync, &catalog.0, conn, &m, t);
            }
            cap.enter(Stage::CaptureParty, now);
        }
        Stage::CaptureParty => {
            if elapsed >= 0.8 {
                shoot(&mut commands, &cap.dir, "07-party-modal.png");
                cap.wait_frames = 10;
                cap.enter(Stage::Finish, now);
            }
        }
        Stage::Finish => {
            ui.close_modal();
            exit.write(AppExit::Success);
        }
    }
}
