//! Compose the shared desktop game view and its authoritative connection.

pub(crate) mod catalog;
mod hud;
pub(crate) mod input;
mod profiling;
mod scene;
mod sync;
mod transport;

use std::sync::Arc;

use bevy::{asset::AssetMetaCheck, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::{RegionId, TICKS_PER_SECOND, content::Catalog};
use tbg_world_protocol::{
    ClientMsg, EntityLife, Hello, ProtocolErrorCode, ResultCode, RewardNotice, ServerMsg,
    TransferNotice,
};
use web_time::Instant;

use crate::assets::{AssetCatalog, AssetRegistryPlugin, CatalogState};
use sync::ClientSync;
use transport::{Connection, Event, SendError};

pub const DEFAULT_ENDPOINT: &str = "ws://127.0.0.1:8787/ws";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ClientStatus {
    #[default]
    Connecting,
    AwaitingRegion,
    AwaitingBaseline,
    Active,
    ResyncPending,
    Closed(&'static str),
}

impl ClientStatus {
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Connecting => "Connecting",
            Self::AwaitingRegion => "Waiting for region",
            Self::AwaitingBaseline => "Synchronizing",
            Self::Active => "Connected",
            Self::ResyncPending => "Recovering view",
            Self::Closed(reason) => reason,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct RenderEntity {
    pub id: u64,
    pub generation: u64,
    pub content_ref: u16,
    pub x_cm: f32,
    pub z_cm: f32,
    pub facing_radians: f32,
    pub local: bool,
    pub hp: u16,
    pub max_hp: u16,
    pub life: EntityLife,
}

#[derive(Default, Resource)]
pub(super) struct GameFrame {
    pub region_id: Option<RegionId>,
    pub epoch: u64,
    pub entities: Vec<RenderEntity>,
    pub status: ClientStatus,
    pub server_tick: Option<u64>,
    pub passage: Option<TransferNotice>,
    pub target: Option<(u64, u64)>,
    pub attack_result: Option<ResultCode>,
    pub attack_ready_tick: u64,
    pub wallet_balance: Option<u64>,
    pub reward: Option<RewardNotice>,
}

#[derive(Resource)]
pub(super) struct GameCatalog(pub Arc<Catalog>);

#[derive(Resource)]
struct Session {
    endpoint: String,
    credential: [u8; 32],
    clock: Instant,
    sync: ClientSync,
}

#[derive(Default)]
struct Link(Option<Connection>);

/// Parse the intentional local handoff without retaining its text form.
pub fn parse_credential(text: &str) -> Option<[u8; 32]> {
    let bytes = text.trim().as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut token = [0; 32];
    for (octet, hex) in token.iter_mut().zip(bytes.chunks_exact(2)) {
        *octet =
            u8::try_from(char::from(hex[0]).to_digit(16)? * 16 + char::from(hex[1]).to_digit(16)?)
                .ok()?;
    }
    Some(token)
}

/// Window and profiling choices of one online session.
#[derive(Default)]
pub struct GameOptions {
    pub fullscreen: bool,
    pub profile: Option<crate::profile::ProfileOptions>,
}

pub fn run(
    endpoint: String,
    credential: [u8; 32],
    asset_root: String,
    options: GameOptions,
) -> Result<(), &'static str> {
    let catalog = catalog::load().map_err(|_| "Gameplay catalog could not be loaded")?;
    let window = Window {
        title: "TBG Origins".to_owned(),
        resolution: (1280, 720).into(),
        mode: if options.fullscreen {
            bevy::window::WindowMode::BorderlessFullscreen(bevy::window::MonitorSelection::Primary)
        } else {
            bevy::window::WindowMode::Windowed
        },
        // Profiling measures frame cost, not the display's refresh rate.
        present_mode: if options.profile.is_some() {
            bevy::window::PresentMode::AutoNoVsync
        } else {
            bevy::window::PresentMode::default()
        },
        #[cfg(target_arch = "wasm32")]
        canvas: Some("#tbg-origins".to_owned()),
        ..default()
    };
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: asset_root,
                meta_check: AssetMetaCheck::Never,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(window),
                ..default()
            }),
    )
    .add_plugins(AssetRegistryPlugin)
    .insert_resource(GameCatalog(Arc::new(catalog)))
    .insert_resource(Session {
        endpoint,
        credential,
        clock: Instant::now(),
        sync: ClientSync::new(),
    })
    .insert_non_send(Link::default())
    .init_resource::<GameFrame>()
    .insert_resource(Time::<Fixed>::from_hz(f64::from(TICKS_PER_SECOND)))
    .add_systems(Startup, (scene::setup, hud::setup))
    .add_systems(PreUpdate, poll_network)
    .add_systems(Update, crate::display::toggle_fullscreen)
    .add_systems(Last, open_connection)
    .add_systems(FixedUpdate, send_movement)
    .add_systems(
        Update,
        (
            pointer_target,
            combat_input,
            publish,
            scene::update,
            scene::animate,
            scene::highlight,
            hud::update,
        )
            .chain(),
    )
    .init_resource::<profiling::ScriptedWalk>();
    if let Some(profile) = options.profile {
        crate::profile::install(&mut app, "online-preview", profile);
        app.add_systems(Update, (profiling::mark_ready, profiling::walk));
    }
    app.run();
    Ok(())
}

fn open_connection(
    keys: Res<ButtonInput<KeyCode>>,
    assets: Res<AssetCatalog>,
    mut session: ResMut<Session>,
    catalog: Res<GameCatalog>,
    mut link: NonSendMut<Link>,
    mut initial_attempted: Local<bool>,
) {
    // Let startup and the initial asset request yield to the browser event
    // loop before opening a socket under the normal handshake deadline.
    let requested = if *initial_attempted {
        keys.just_pressed(KeyCode::KeyR)
    } else {
        !matches!(assets.state(), CatalogState::Loading)
    };
    if requested && link.0.is_none() {
        *initial_attempted = true;
        open(&mut session, &catalog.0, &mut link);
    }
}

fn open(session: &mut Session, catalog: &Catalog, link: &mut Link) {
    session.sync = ClientSync::new();
    let hello = Hello {
        catalog_digest: catalog.digest(),
        dev_credential: session.credential,
    };
    match Connection::open(&session.endpoint, hello) {
        Ok(connection) => link.0 = Some(connection),
        Err(_) => session.sync.close("Connection could not start"),
    }
}

fn poll_network(
    mut session: ResMut<Session>,
    catalog: Res<GameCatalog>,
    mut link: NonSendMut<Link>,
) {
    let Some(connection) = link.0.as_mut() else {
        return;
    };
    let now = session.clock.elapsed();
    // The adapter buffers sixteen reliable controls and one complete view.
    for _ in 0..17 {
        let Some(event) = connection.poll() else {
            break;
        };
        if let Err(reason) = accept(event, &mut session.sync, &catalog.0, connection, now) {
            session.sync.close(reason);
            break;
        }
    }
    session.sync.advance(now);
    if let Some(request) = session.sync.prepare_resync(now) {
        send(&mut session.sync, &catalog.0, connection, &request, now);
    }
    if matches!(session.sync.status(), ClientStatus::Closed(_)) {
        link.0 = None;
    }
}

fn accept(
    event: Event,
    sync: &mut ClientSync,
    catalog: &Catalog,
    connection: &mut Connection,
    now: std::time::Duration,
) -> Result<(), &'static str> {
    match event {
        Event::Closed(cause) => Err(cause.label()),
        Event::Message(ServerMsg::Ping { nonce }) => connection
            .try_send(&ClientMsg::Pong { nonce })
            .map_err(|_| "Heartbeat could not be sent"),
        Event::Message(ServerMsg::ProtocolError(code)) => Err(protocol_failure(code)),
        Event::Message(message) => sync
            .receive(catalog, message, now)
            .map_err(|error| error.label()),
    }
}

fn protocol_failure(code: ProtocolErrorCode) -> &'static str {
    match code {
        ProtocolErrorCode::UnsupportedVersion => "The server uses a different protocol version",
        ProtocolErrorCode::CatalogMismatch => "The server uses a different gameplay catalog",
        ProtocolErrorCode::AdmissionDenied => "Development credential rejected",
        ProtocolErrorCode::RateLimited => "Connection rate limited",
        ProtocolErrorCode::Unavailable => "Server unavailable",
        _ => "The server closed the session",
    }
}

fn send_movement(
    keys: Res<ButtonInput<KeyCode>>,
    scripted: Res<profiling::ScriptedWalk>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut session: ResMut<Session>,
    catalog: Res<GameCatalog>,
    mut link: NonSendMut<Link>,
) {
    let Some(connection) = link.0.as_mut() else {
        return;
    };
    let focused = window.single().is_ok_and(|window| window.focused);
    let (x, z) = scripted
        .0
        .unwrap_or_else(|| input::direction(&keys, focused));
    let now = session.clock.elapsed();
    if let Some(movement) = session.sync.prepare_movement(x, z, now) {
        send(&mut session.sync, &catalog.0, connection, &movement, now);
    }
    if matches!(session.sync.status(), ClientStatus::Closed(_)) {
        link.0 = None;
    }
}

fn pointer_target(
    clicks: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    panels: Query<&RelativeCursorPosition>,
    camera: Single<(&Camera, &GlobalTransform), With<scene::WorldCamera>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut session: ResMut<Session>,
) {
    if clicks.just_pressed(MouseButton::Left)
        && window.focused
        && !panels.iter().any(RelativeCursorPosition::cursor_over)
        && let Some(cursor) = window.cursor_position()
    {
        let (camera, transform) = camera.into_inner();
        let target = scene::pointer_target(&frame, &catalog, camera, transform, cursor);
        let now = session.clock.elapsed();
        session.sync.select_pointer_target(&catalog.0, target, now);
    }
}

fn combat_input(
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut session: ResMut<Session>,
    catalog: Res<GameCatalog>,
    mut link: NonSendMut<Link>,
) {
    if !window.single().is_ok_and(|window| window.focused) {
        return;
    }
    let now = session.clock.elapsed();
    if keys.just_pressed(KeyCode::Tab) {
        session.sync.select_target(&catalog.0, now);
    }
    if keys.just_pressed(KeyCode::Space)
        && let Some(connection) = link.0.as_mut()
        && let Some(attack) = session.sync.prepare_attack(now)
    {
        send(&mut session.sync, &catalog.0, connection, &attack, now);
    }
}

fn send(
    sync: &mut ClientSync,
    catalog: &Catalog,
    connection: &mut Connection,
    message: &ClientMsg,
    now: std::time::Duration,
) {
    match connection.try_send(message) {
        Ok(()) => {
            if let Err(error) = sync.record_sent(catalog, message, now) {
                sync.close(error.label());
            }
        }
        Err(SendError::Busy) => {}
        Err(_) => sync.close("Connection could not send"),
    }
}

fn publish(session: Res<Session>, mut frame: ResMut<GameFrame>) {
    *frame = session.sync.frame(session.clock.elapsed());
}
