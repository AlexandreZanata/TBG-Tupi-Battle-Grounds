//! Compose the shared desktop game view and its authoritative connection.

mod attack_style;
mod avatar;
mod bodies;
pub(crate) mod catalog;
mod diagnostics_overlay;
mod effects;
mod hud;
mod hunter_bag_ui;
mod ik;
pub(crate) mod input;
mod locomotion;
mod minimap;
mod mount_profile;
mod mounting;
mod nameplates;
mod obstacles;
mod orders;
mod profiling;
mod riders;
mod scene;
mod secondary_motion;
mod stable_ui;
mod sync;
mod terrain;
#[cfg(not(target_arch = "wasm32"))]
mod tour;
mod transport;
mod water;
mod world_dressing;
mod world_layout;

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
    /// The authoritative or predicted position (C009).
    pub x_cm: f32,
    pub z_cm: f32,
    /// Where to draw it: the local character glides between its 20 Hz
    /// predicted steps (ADR-0024); remote entities draw where they are.
    pub draw_x_cm: f32,
    pub draw_z_cm: f32,
    pub facing_radians: f32,
    pub local: bool,
    pub hp: u16,
    pub max_hp: u16,
    pub life: EntityLife,
    /// The authoritative visible action: 0 none, 1 strike, 2 windup, 3 charge,
    /// 4 mounting, 5 dismounting, 6 shoot, 7 reload.
    pub action: u8,
    /// Equipped ranged weapon slot (0 Besta Tupi, 1 Bacamarte, 2 Carabina; ADR-0030).
    pub weapon_id: u8,
    /// Monotonic combat action sequence incremented per strike/shot (MOTION07).
    pub action_seq: u16,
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
    /// The local character's experience (ADR-0024).
    pub experience: u32,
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
    /// Engage the nearest farm creature whenever idle (ADR-0024 checks).
    pub farm: bool,
    /// Terrain proposal index: 0 A, 1 B, 2 C (ADR-0025).
    pub terrain: usize,
    /// Dismount, walk and mount again in a loop (ADR-0027 checks).
    pub ride_demo: bool,
    /// Save real in-game verification screenshots along an Explorer Outpost tour (ADR-0029).
    #[cfg(not(target_arch = "wasm32"))]
    pub outpost_tour: Option<std::path::PathBuf>,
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
    .add_systems(
        Startup,
        (
            scene::setup,
            hud::setup,
            hunter_bag_ui::setup,
            stable_ui::setup,
            diagnostics_overlay::setup,
        ),
    )
    .add_systems(PreUpdate, poll_network)
    .add_systems(Update, crate::display::toggle_fullscreen)
    .add_systems(Last, open_connection)
    .init_resource::<orders::Orders>()
    .init_resource::<mounting::Mounting>()
    .init_resource::<bodies::Bodies>()
    .init_resource::<ik::MotionPerfStats>()
    .add_plugins(MaterialPlugin::<terrain::TerrainMaterial>::default())
    .add_plugins(MaterialPlugin::<water::WaterMaterial>::default())
    .insert_resource(terrain::Terrain::new(options.terrain))
    .add_systems(Update, (terrain::select, terrain::prepare).chain())
    .init_resource::<world_dressing::Dressing>()
    .init_resource::<crate::scenery::statics::StaticProps>()
    .add_systems(
        Update,
        (
            crate::scenery::statics::load,
            crate::scenery::statics::spawn,
        )
            .chain(),
    )
    .add_systems(FixedUpdate, send_movement)
    .add_systems(
        Update,
        (
            (
                mouse_orders,
                combat_input,
                mounting::input,
                auto_strike,
                publish,
                scene::update,
                riders::equip,
                world_dressing::update,
                avatar::present,
                locomotion::drive,
                riders::pose,
                bodies::update,
                effects::update,
            )
                .chain(),
            (
                scene::highlight,
                hud::toggle_help,
                hud::update,
                hud::progress,
                hunter_bag_ui::update,
                stable_ui::update,
                minimap::update,
                nameplates::update,
                diagnostics_overlay::toggle,
                diagnostics_overlay::draw,
            )
                .chain(),
        )
            .chain(),
    )
    .add_systems(Startup, (effects::setup, minimap::setup, nameplates::setup))
    .add_systems(
        PostUpdate,
        (
            secondary_motion::apply_secondary_motion,
            riders::aim_upper_body,
            ik::solve_rider_ik,
        )
            .chain()
            .after(bevy::app::AnimationSystems)
            .before(bevy::transform::TransformSystems::Propagate),
    )
    .add_systems(
        PostUpdate,
        effects::spawn_from_muzzle_sockets.after(bevy::transform::TransformSystems::Propagate),
    )
    .init_resource::<profiling::ScriptedWalk>()
    .insert_resource(profiling::ScriptedFarm(options.farm))
    .add_systems(Update, profiling::farm.before(mouse_orders))
    .insert_resource(profiling::ScriptedRide(options.ride_demo))
    .add_systems(Update, profiling::ride.before(mounting::input));
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = options.outpost_tour {
        app.init_resource::<avatar::CameraOverride>()
            .insert_resource(tour::OutpostTour::new(dir))
            .add_systems(Update, tour::run.after(publish).before(avatar::present));
    }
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

/// Scripted profile walk, then movement keys, then mouse orders (ADR-0024).
fn send_movement(
    keys: Res<ButtonInput<KeyCode>>,
    scripted: Res<profiling::ScriptedWalk>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut session: ResMut<Session>,
    mut orders: ResMut<orders::Orders>,
    bodies: Res<bodies::Bodies>,
    catalog: Res<GameCatalog>,
    mut link: NonSendMut<Link>,
) {
    let Some(connection) = link.0.as_mut() else {
        return;
    };
    let focused = window.single().is_ok_and(|window| window.focused);
    let now = session.clock.elapsed();
    let keyed = input::direction(&keys, focused);
    if keyed != (0, 0) {
        orders.cancel();
    }
    // The pilot advances one step per sent movement (ADR-0026), not per frame.
    let due = session.sync.movement_due(now);
    // ADR-0027: the character holds still while it climbs on or off.
    let climbing = session.sync.local_climbing();
    let steer = match scripted.0 {
        _ if climbing => due.then_some((0, 0)),
        Some(walk) => Some(walk),
        None if keyed != (0, 0) => Some(keyed),
        None if due => Some(orders.steering(&session.sync, &catalog, &bodies)),
        None => None,
    };
    if let Some((x, z)) = steer
        && let Some(movement) = session.sync.prepare_movement(x, z, now)
    {
        send(&mut session.sync, &catalog.0, connection, &movement, now);
    }
    if matches!(session.sync.status(), ClientStatus::Closed(_)) {
        link.0 = None;
    }
}

/// Right click moves; left click targets a creature or follows a player.
fn mouse_orders(
    clicks: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    panels: Query<(&RelativeCursorPosition, &Node)>,
    camera: Single<(&Camera, &GlobalTransform), With<scene::WorldCamera>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut session: ResMut<Session>,
    mut orders: ResMut<orders::Orders>,
) {
    let (left, right) = (
        clicks.just_pressed(MouseButton::Left),
        clicks.just_pressed(MouseButton::Right),
    );
    if !(left || right)
        || !window.focused
        || panels
            .iter()
            .any(|(cursor, node)| node.display != Display::None && cursor.cursor_over())
    {
        return;
    }
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let (camera, transform) = camera.into_inner();
    let now = session.clock.elapsed();
    if right {
        if let Some(point) = orders::ground_point(camera, transform, cursor) {
            orders.give(orders::Order::MoveTo(point));
            orders.marker = Some((point, now));
        }
        return;
    }
    match scene::pointer_target(&frame, &catalog, camera, transform, cursor) {
        Some((key, true)) => {
            session
                .sync
                .select_pointer_target(&catalog.0, Some(key), now);
            if session.sync.target() == Some(key) {
                orders.give(orders::Order::Engage(key));
            }
        }
        Some((key, false)) => orders.give(orders::Order::Follow(key)),
        None => {}
    }
}

/// Fire the Besta Tupi at the engaged target whenever in weapon reach and clear line of sight.
fn auto_strike(
    mut session: ResMut<Session>,
    orders: Res<orders::Orders>,
    bodies: Res<bodies::Bodies>,
    catalog: Res<GameCatalog>,
    mut strikes: ResMut<effects::Strikes>,
    mut link: NonSendMut<Link>,
) {
    let Some(connection) = link.0.as_mut() else {
        return;
    };
    let now = session.clock.elapsed();
    // The order owns the target: restore a selection a snapshot dropped
    // while the target was briefly out of the view or not live.
    if let orders::Order::Engage(key) = orders.order
        && session.sync.target() != Some(key)
    {
        session
            .sync
            .select_pointer_target(&catalog.0, Some(key), now);
    }
    if !session.sync.attack_ready() {
        return;
    }
    if orders.shoot_target(&session.sync, &catalog).is_some()
        && let Some(shot) = session.sync.prepare_shoot(now)
    {
        send(&mut session.sync, &catalog.0, connection, &shot, now);
        strikes.local_shot = Some(now);
    } else if orders
        .strike_target(&session.sync, &catalog, &bodies)
        .is_some()
        && let Some(attack) = session.sync.prepare_attack(now)
    {
        send(&mut session.sync, &catalog.0, connection, &attack, now);
        strikes.local_started = Some(now);
    }
}

fn combat_input(
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut session: ResMut<Session>,
    mut orders: ResMut<orders::Orders>,
    mut strikes: ResMut<effects::Strikes>,
    catalog: Res<GameCatalog>,
    mut link: NonSendMut<Link>,
) {
    if !window.single().is_ok_and(|window| window.focused) {
        return;
    }
    let now = session.clock.elapsed();
    if keys.just_pressed(KeyCode::Tab) {
        session.sync.select_target(&catalog.0, now);
        if let Some(key) = session.sync.target() {
            orders.give(orders::Order::Engage(key));
        }
    }
    if keys.just_pressed(KeyCode::Escape) {
        orders.cancel();
        session.sync.clear_target();
    }
    if keys.just_pressed(KeyCode::Space)
        && let Some(connection) = link.0.as_mut()
        && let Some(shot) = session.sync.prepare_shoot(now)
    {
        send(&mut session.sync, &catalog.0, connection, &shot, now);
        strikes.local_shot = Some(now);
    }
    if keys.just_pressed(KeyCode::KeyE)
        && let Some(connection) = link.0.as_mut()
        && let Some(attack) = session.sync.prepare_attack(now)
    {
        send(&mut session.sync, &catalog.0, connection, &attack, now);
        strikes.local_started = Some(now);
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
