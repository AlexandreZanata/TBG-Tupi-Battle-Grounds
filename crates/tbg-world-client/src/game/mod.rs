//! Compose the shared desktop game view and its authoritative connection.

mod ambient_life;
mod attack_style;
mod audio;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use audio::launcher_audio;
mod arena;
mod autofarm;
mod avatar;
mod bodies;
mod body_weight;
mod camera_mode;
pub(crate) mod catalog;
mod chronicles;
mod city;
#[cfg(not(target_arch = "wasm32"))]
mod collision_capture;
mod collision_debug;
mod combat_dispatch;
mod contact_reaction;
mod counter_kit;
mod cues;
mod customization;
mod diagnostics_overlay;
mod discovery_ui;
mod effects;
mod farmers;
#[cfg(not(target_arch = "wasm32"))]
mod frame_timeline;
mod gateway;
mod ground_items;
mod hud;
mod hunter_bag;
pub(crate) mod i18n;
mod ik;
pub(crate) mod input;
mod input_orders;
mod interfaces;
pub(crate) mod lab_motion;
pub(crate) mod lab_mount;
pub(crate) mod lab_timeline;
pub(crate) mod lab_volumes;
mod landscape;
#[cfg(not(target_arch = "wasm32"))]
mod lawless_capture;
mod lawless_ui;
mod lawless_world;
mod life;
mod lighting;
mod living;
mod locomotion;
mod map;
mod market;
#[cfg(not(target_arch = "wasm32"))]
mod motion_trace;
mod mount_gear;
mod mount_profile;
pub(crate) use mount_profile::{held_weapon, starter_steed};
mod mount_status;
mod mounting;
#[cfg(not(target_arch = "wasm32"))]
mod mp_capture;
mod nameplates;
mod obstacles;
mod orders;
mod outfit;
mod pose_order;
mod presentation;
mod profiling;
mod ranch;
mod riders;
pub(crate) use riders::{install_preview_pose, preview_pose, starter_seat};
mod road_crossing;
mod roster;
mod scene;
mod secondary_motion;
mod session_loop;
pub(crate) mod settings;
mod stable;
mod still;
mod sync;
mod terrain;
mod titan_skins;
mod titans;
#[cfg(not(target_arch = "wasm32"))]
mod tour;
mod transit;
mod transport;
#[cfg(not(target_arch = "wasm32"))]
mod update_required;
mod vault;
mod water;
mod workshop;
mod world_dressing;
mod world_layout;

use std::sync::Arc;

use bevy::{asset::AssetMetaCheck, prelude::*};
use tbg_world_core::{RegionId, TICKS_PER_SECOND, content::Catalog};
use tbg_world_protocol::{EntityLife, ResultCode, RewardNotice, TransferNotice};
use web_time::Instant;

use crate::assets::{AssetRegistryPlugin, AssetSystems};
use combat_dispatch::{auto_strike, combat_input};
use input_orders::{mouse_orders, send_movement};
pub(in crate::game) use session_loop::send;
use session_loop::{open_connection, poll_network, publish};
use sync::ClientSync;
use transport::Connection;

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
    #[allow(dead_code)]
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

    pub(super) fn localized_label(self, locale: i18n::Locale) -> &'static str {
        use i18n::TextKey;
        match self {
            Self::Connecting => i18n::tr(locale, TextKey::StatusConnecting),
            Self::AwaitingRegion => i18n::tr(locale, TextKey::StatusAwaitingRegion),
            Self::AwaitingBaseline => i18n::tr(locale, TextKey::StatusAwaitingBaseline),
            Self::Active => i18n::tr(locale, TextKey::StatusConnected),
            Self::ResyncPending => i18n::tr(locale, TextKey::StatusRecovering),
            Self::Closed(reason) => transport::CloseCause::all_from_label(reason)
                .map_or(reason, |cause| cause.localized_label(locale)),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct RiderFrame {
    pub aim: Option<(u64, u64)>,
    pub parked: Option<(u64, u64)>,
    pub landing: Option<Vec3>,
    pub ticks_left: f32,
}

/// The accepted shot from the newest snapshot, independent of interpolated poses.
#[derive(Clone, Copy, Debug)]
pub(super) struct ConfirmedShot {
    pub seq: u16,
    pub weapon_id: u8,
    pub target: Option<(u64, u64)>,
}

/// Kinematics of the displayed path. Network corrections do not add to its travelled distance.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct PresentedTravel {
    pub distance_m: f64,
    pub velocity_mps: Vec2,
    pub cut: u64,
}

#[derive(Clone, Copy)]
pub(super) struct RenderEntity {
    pub id: u64,
    pub generation: u64,
    pub content_ref: u16,
    pub x_cm: f32,
    pub z_cm: f32,
    pub draw_x_cm: f32,
    pub draw_z_cm: f32,
    pub travel: PresentedTravel,
    pub facing_radians: f32,
    pub local: bool,
    pub hp: u16,
    pub max_hp: u16,
    pub life: EntityLife,
    pub action: u8,
    pub weapon_id: u8,
    pub action_seq: u16,
    pub confirmed_shot: Option<ConfirmedShot>,
    pub rider: RiderFrame,
    pub pvp_flags: u8,
    pub appearance: u8,
    /// Public level of a creature or ridden dinosaur; zero when none is shown (ADR-0035).
    pub level: u16,
    /// ECO06: reputation, notoriety and initiator tag of an explorer's row (ADR-0041).
    pub standing: u8,
}

/// How the region now viewed began (ADR-0061): the session's admission, or a crossing the
/// authority committed after a `Pending` passage notice. A respawn or resync of the same region
/// is neither. Recorded when the `RegionBegin` arrives, so a crossing is never missed when its
/// `Pending` notice and the new region land in one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Arrival {
    pub seq: u64,
    pub from: Option<RegionId>,
    pub to: RegionId,
    pub after_pending: bool,
}

/// The stamina of the body that carries the local character, as predicted for the newest
/// local step (ADR-0062).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StaminaGauge {
    pub left: u16,
    pub max: u16,
    /// A winded body walks until it has recovered the rule's share.
    pub winded: bool,
}

#[derive(Default, Resource)]
pub(super) struct GameFrame {
    pub region_id: Option<RegionId>,
    pub epoch: u64,
    climate: Option<sync::ClimateFrame>,
    pub entities: Vec<RenderEntity>,
    pub player_identities: Option<std::sync::Arc<tbg_world_protocol::PlayerIdentities>>,
    pub status: ClientStatus,
    pub server_tick: Option<u64>,
    pub interpolation_underrun: bool,
    pub passage: Option<TransferNotice>,
    pub passage_notice_seq: u64,
    pub arrival: Option<Arrival>,
    pub target: Option<(u64, u64)>,
    pub attack_result: Option<ResultCode>,
    pub attack_ready_tick: u64,
    pub vault: Option<std::sync::Arc<tbg_world_protocol::VaultView>>,
    /// ECO02: the private view of the merchant at the counter, and the last request's result.
    pub market: Option<std::sync::Arc<tbg_world_protocol::MarketView>>,
    pub market_result: Option<ResultCode>,
    /// ECO03: the private workshop view and the last crafting request's result.
    pub workshop: Option<std::sync::Arc<tbg_world_protocol::CraftView>>,
    pub workshop_result: Option<ResultCode>,
    /// ECO05: the stable's gear view and the last gear request's result.
    pub gear: Option<std::sync::Arc<tbg_world_protocol::GearView>>,
    pub gear_result: Option<ResultCode>,
    /// ADR-0055: cosmetic mount customization view, result code, and public AOI styles.
    pub mount_customization: Option<std::sync::Arc<tbg_world_protocol::MountCustomizationView>>,
    pub customization_result: Option<ResultCode>,
    pub mount_styles: std::collections::BTreeMap<(u64, u64), (u16, u16)>,
    /// ADR-0052: the buyer's ranch view, the last ranch request's result and the public board.
    pub ranch: Option<std::sync::Arc<tbg_world_protocol::RanchView>>,
    pub ranch_result: Option<ResultCode>,
    pub ranch_board: Option<std::sync::Arc<tbg_world_protocol::RanchBoard>>,
    /// ADR-0056: the owner's outfit and the last outfit request's terminal code.
    pub outfit: Option<std::sync::Arc<tbg_world_protocol::OutfitView>>,
    pub outfit_result: Option<ResultCode>,
    /// ECO04: the carried weapon instances, live durability and the armed position.
    pub arsenal: Option<std::sync::Arc<tbg_world_protocol::ArsenalView>>,
    /// ECO06: the owner's life view (both bodies, cooldowns, record, loot, last death) and
    /// the last page of the wanted board.
    pub life: Option<std::sync::Arc<tbg_world_protocol::LifeView>>,
    pub wanted: Option<std::sync::Arc<tbg_world_protocol::WantedView>>,
    /// ADR-0063: server-defined sRGB nameplate colors per status delivered in `Welcome`.
    pub nameplate_colors: Option<tbg_world_protocol::NameplatePalette>,
    pub inventory: Option<tbg_world_protocol::InventoryView>,
    pub drops: Vec<tbg_world_protocol::GroundDrop>,
    pub wallet_balance: Option<u64>,
    pub reward: Option<RewardNotice>,
    /// The selected mount's experience (ADR-0031).
    pub experience: u32,
    /// `None` when the catalog has no running.
    pub stamina: Option<StaminaGauge>,
    /// Every own mount that has earned experience, by public ordinal (wire 1.12).
    pub mount_experience: Vec<tbg_world_protocol::MountExperience>,
    /// The recipient's dinosaurs as individuals, authority-computed (ADR-0035, wire 1.14).
    pub mount_individuals: Vec<tbg_world_protocol::MountInstanceRow>,
    /// ADR-0057: Lawless Frontier world events, caravans, clans, parties, loot bags, and chat.
    pub world_events: Option<std::sync::Arc<tbg_world_protocol::WorldEventsView>>,
    pub caravan: Option<std::sync::Arc<tbg_world_protocol::CaravanView>>,
    pub clan: Option<std::sync::Arc<tbg_world_protocol::ClanView>>,
    pub party: Option<std::sync::Arc<tbg_world_protocol::PartyView>>,
    pub loot_bags: Option<std::sync::Arc<tbg_world_protocol::LootBagsView>>,
    pub loot_bag_detail: Option<std::sync::Arc<tbg_world_protocol::LootBagDetail>>,
    pub chat_log: Vec<tbg_world_protocol::ChatNotice>,
    pub chat_seq: u64,
    /// ADR-0064: authoritative map discovery grids and Explorer City regional chart offers.
    pub discovery: Option<std::sync::Arc<tbg_world_protocol::DiscoveryView>>,
    /// ADR-0070: the latest private Ancestral Arena view; `None` outside arena regions.
    pub arena: Option<std::sync::Arc<tbg_world_protocol::ArenaView>>,
}

impl GameFrame {
    pub(in crate::game) fn nameplate_palette(&self) -> tbg_world_protocol::NameplatePalette {
        self.nameplate_colors
            .unwrap_or(tbg_world_core::Reputation::DEFAULT_NAMEPLATE_RGB)
    }

    fn public_identity(
        &self,
        entity: &RenderEntity,
    ) -> Option<&tbg_world_protocol::PlayerIdentityRow> {
        let rows = &self.player_identities.as_ref()?.rows;
        let index = rows
            .binary_search_by_key(&entity.id, |row| row.entity_id)
            .ok()?;
        let row = &rows[index];
        (row.generation == entity.generation).then_some(row)
    }
}

#[derive(Resource)]
pub(super) struct GameCatalog(pub Arc<Catalog>);

#[derive(Resource)]
pub(in crate::game) struct Session {
    pub endpoint: String,
    pub credential: [u8; 32],
    pub clock: Instant,
    pub sync: ClientSync,
}

impl Session {
    /// The session clock at the instant Bevy stamped the current frame. Receiving, stepping
    /// and presenting all read this one value: a clock sampled where each system happens to
    /// run moves by the work done before it and shows up as uneven motion.
    pub(in crate::game) fn frame_time(&self, time: &Time<Real>) -> std::time::Duration {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(at) = time.last_update() {
            return at.saturating_duration_since(self.clock);
        }
        let _ = time;
        self.clock.elapsed()
    }
}

#[derive(Default)]
pub(super) struct Link(pub Option<Connection>);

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
    pub farm: bool,
    pub terrain: usize,
    pub ride_demo: bool,
    pub diagnostics: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub outpost_tour: Option<std::path::PathBuf>,
    /// Profile-only deterministic still screenshot (see `still`).
    #[cfg(not(target_arch = "wasm32"))]
    pub still: Option<std::path::PathBuf>,
}

pub fn run(
    endpoint: String,
    credential: [u8; 32],
    asset_root: String,
    options: GameOptions,
) -> Result<(), &'static str> {
    let catalog = catalog::load().map_err(|_| "Gameplay catalog could not be loaded")?;
    // `TBG_PROFILE_VSYNC` keeps the player's present mode while profiling, to study pacing.
    #[cfg(not(target_arch = "wasm32"))]
    let measure_frames = (options.profile.is_some() || options.outpost_tour.is_some())
        && std::env::var_os("TBG_PROFILE_VSYNC").is_none();
    #[cfg(target_arch = "wasm32")]
    let measure_frames = options.profile.is_some();
    let window = Window {
        title: "TBG Origins".to_owned(),
        resolution: (1280, 720).into(),
        mode: if options.fullscreen {
            bevy::window::WindowMode::BorderlessFullscreen(bevy::window::MonitorSelection::Primary)
        } else {
            bevy::window::WindowMode::Windowed
        },
        present_mode: if measure_frames {
            bevy::window::PresentMode::AutoNoVsync
        } else {
            bevy::window::PresentMode::default()
        },
        #[cfg(target_arch = "wasm32")]
        canvas: Some("#tbg-origins".to_owned()),
        ..default()
    };
    let audio_root = asset_root.clone();
    let mut app = App::new();
    app.insert_resource(audio::AudioAssetRoot(audio_root))
        .add_plugins(
            DefaultPlugins
                .set(crate::gpu_quirks::render_plugin())
                .set(AssetPlugin {
                    file_path: asset_root,
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(window),
                    ..default()
                })
                .set(log_plugin()),
        )
        .add_plugins(crate::gpu_quirks::Plugin)
        .add_plugins(AssetRegistryPlugin)
        .add_plugins(roster::RosterPlugin)
        .add_plugins(mount_status::MountStatusPlugin)
        .add_systems(
            Update,
            settings::audio::update.after(settings::panel::update),
        )
        .add_systems(Update, counter_kit::scroll)
        // The renderer exists by now and the world camera is built in Startup.
        .add_systems(PreStartup, settings::hardware::resolve)
        .add_systems(
            Update,
            (
                settings::calibrate::calibrate
                    .run_if(not(resource_exists::<crate::profile::ProfileRun>)),
                scene::apply_render_budget,
                scene::light_shadows,
                scene::apply_render_scale,
            ),
        )
        .add_plugins(MaterialPlugin::<crate::scenery::wind::Foliage>::default())
        .add_plugins(scene::AtmospherePlugin)
        .add_plugins(lighting::LightingPlugin)
        .add_plugins(ambient_life::AmbientLifePlugin)
        .add_plugins(audio::AudioPlugin)
        .add_plugins(effects::ShotVisualsPlugin)
        .add_plugins(life::LifePlugin)
        .init_resource::<map::TacticalMap>()
        .insert_resource(GameCatalog(Arc::new(catalog)))
        .insert_resource(Session {
            endpoint,
            credential,
            clock: Instant::now(),
            sync: ClientSync::new(),
        })
        .insert_non_send(Link::default())
        .init_resource::<GameFrame>()
        .insert_resource(settings::storage::load())
        .insert_resource(Time::<Fixed>::from_hz(f64::from(TICKS_PER_SECOND)))
        .add_systems(PreStartup, init_ui_font)
        .add_systems(
            Startup,
            (
                scene::setup,
                hud::setup,
                hunter_bag::setup,
                autofarm::setup,
                stable::setup,
                city::setup,
                ranch::inspect_setup,
                ranch::trade_setup,
                vault::setup,
                market::setup,
                workshop::setup,
                mount_gear::setup,
                outfit::setup,
                farmers::setup,
                settings::panel::preload,
                diagnostics_overlay::setup,
            ),
        )
        .add_systems(
            Update,
            (
                vault::update.after(publish).before(hunter_bag::update),
                market::update.after(publish).before(hunter_bag::update),
                workshop::update.after(publish).before(hunter_bag::update),
                mount_gear::update.after(publish).before(hunter_bag::update),
                ranch::trade.after(publish).before(hunter_bag::update),
                outfit::update
                    .after(publish)
                    .after(mount_gear::update)
                    .before(hunter_bag::update),
            ),
        )
        // Retire counter actors before the asset systems inspect their sockets and mesh children.
        .add_systems(PreUpdate, city::dress)
        .init_resource::<ranch::Ranch>()
        .add_systems(
            PreUpdate,
            (ranch::refresh, (ranch::exhibits, ranch::hands)).chain(),
        )
        .add_systems(
            Update,
            (ranch::inspect.after(city::route), ranch::inspect_card).chain(),
        )
        .add_systems(Update, city::route.before(map::input))
        .add_systems(
            Update,
            (
                city::work_plumes.after(world_dressing::update),
                city::work_sounds,
                city::paint
                    .after(vault::update)
                    .after(market::update)
                    .after(workshop::update)
                    .after(mount_gear::update)
                    .after(ranch::trade)
                    .after(stable::update)
                    .after(farmers::update),
            ),
        )
        .add_systems(PreUpdate, poll_network)
        .add_systems(Update, crate::display::toggle_fullscreen)
        .init_resource::<crate::photo::PhotoMode>()
        .add_systems(
            Update,
            (
                crate::photo::toggle,
                // After the HUD chain, so a panel spawned this frame is hidden on its first one.
                crate::photo::hide_roots.after(apply_ui_font),
            )
                .chain(),
        )
        .add_systems(Last, open_connection)
        .init_resource::<orders::Orders>()
        .init_resource::<mounting::Mounting>()
        .init_resource::<combat_dispatch::StrikeRequested>()
        .init_resource::<bodies::Bodies>()
        .init_resource::<scene::FittedMeshes>()
        .add_systems(
            Update,
            (scene::invalidate_pick_rigs, scene::build_pick_rigs)
                .chain()
                .after(bodies::update),
        )
        .init_resource::<effects::ImpactTiming>()
        .init_resource::<cues::PresentationCues>()
        .init_resource::<ik::MotionPerfStats>()
        .insert_resource(diagnostics_overlay::DiagnosticLab {
            enabled: options.diagnostics || std::env::var_os("TBG_DIAGNOSTICS").is_some(),
        })
        .add_plugins(MaterialPlugin::<terrain::TerrainMaterial>::default())
        .add_plugins(water::WaterPlugin)
        .add_plugins(gateway::GatewayPlugin)
        .add_plugins(transit::TransitPlugin)
        .add_plugins(ground_items::GroundItemsPlugin)
        .add_plugins(lawless_world::LawlessWorldPlugin)
        .add_plugins(lawless_ui::LawlessUiPlugin)
        .add_plugins(discovery_ui::DiscoveryUiPlugin)
        .add_plugins(arena::ArenaUiPlugin)
        .add_plugins(chronicles::ChroniclesPlugin)
        .add_plugins(camera_mode::CameraModePlugin)
        .add_plugins(map::RadarPlugin)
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
                    map::input,
                    mouse_orders.run_if(map::world_input_enabled),
                    (
                        hud::selector::update,
                        combat_input
                            .run_if(map::world_input_enabled)
                            .run_if(hud::selector::world_shortcuts),
                    )
                        .chain(),
                    mounting::input.run_if(map::world_input_enabled),
                    auto_strike,
                    publish.run_if(still::live),
                    // ADR-0068: the region is dressed before its avatars sample the ground.
                    world_dressing::update,
                    scene::update,
                    riders::equip,
                    riders::customize,
                    effects::prepare_shots,
                    avatar::present,
                    living::drive,
                    locomotion::drive,
                    riders::pose,
                    bodies::update,
                    effects::update,
                )
                    .chain(),
                (
                    scene::finish_surfaces,
                    scene::highlight,
                    hud::toggle_help.run_if(map::world_input_enabled),
                    (
                        hud::look_portrait::stage,
                        hud::look_portrait::layer,
                        hud::look_portrait::settle,
                        hud::sync_perspective,
                        hud::update,
                        hud::identity::update,
                        hud::identity::update_explorer_portrait,
                    )
                        .chain(),
                    hud::progress,
                    hud::stamina::update.run_if(hud::stamina::active),
                    (hunter_bag::update, hunter_bag::refresh_live).chain(),
                    autofarm::scan_nearby,
                    autofarm::update_panel.run_if(map::world_input_enabled),
                    autofarm::drive_autopilot,
                    (stable::cards, stable::update, stable::appearance).chain(),
                    farmers::update,
                    // The modal is spawned on the frame it opens, between its input and its view.
                    (
                        settings::panel::input,
                        settings::panel::sync,
                        settings::panel::update,
                    )
                        .chain(),
                    (
                        // The atlas is spawned on the frame the map opens, before it is filled.
                        map::sync_atlas,
                        map::populate_places,
                        map::update_legend,
                        map::update,
                        map::update_places,
                        map::update_markers,
                        hud::lunar::update,
                        map::draw_route,
                        map::draw_chronicles.run_if(map::chronicles_needed),
                        map::update_zone,
                    )
                        .chain(),
                    nameplates::update,
                    diagnostics_overlay::toggle,
                    diagnostics_overlay::draw,
                    apply_ui_font,
                )
                    .chain(),
            )
                .chain(),
        )
        .add_systems(Startup, (effects::setup, map::setup, nameplates::setup))
        .configure_sets(
            Update,
            (
                AssetSystems::Pipeline
                    .after(effects::update)
                    .before(hud::look_portrait::stage),
                crate::appearance::AppearanceUpdateSystems
                    .after(AssetSystems::Pipeline)
                    .before(hud::look_portrait::stage),
                AssetSystems::BindAttachments.after(riders::equip),
            ),
        )
        .add_systems(PostUpdate, pose_order::pose_chain())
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
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(cap) = mp_capture::LiveMpCapture::from_env() {
        app.insert_resource(cap)
            .add_systems(Update, mp_capture::run.after(publish).before(hud::update));
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(cap) = landscape::capture::LandscapeCapture::from_env() {
        app.init_resource::<avatar::CameraOverride>()
            .insert_resource(cap)
            .add_systems(
                Update,
                landscape::capture::run
                    .after(publish)
                    .before(avatar::present),
            );
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(cap) = lawless_capture::LawlessCapture::from_env() {
        app.insert_resource(cap).add_systems(
            Update,
            lawless_capture::run.after(publish).before(hud::update),
        );
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(cap) = collision_capture::CollisionCapture::from_env() {
        app.init_resource::<avatar::CameraOverride>()
            .insert_resource(cap)
            .add_systems(
                Update,
                collision_capture::run
                    .after(publish)
                    .before(avatar::present),
            );
    }
    hud::look_portrait::install(&mut app);
    if let Some(profile) = options.profile {
        crate::profile::install(&mut app, "online-preview", profile);
        app.add_systems(Update, (profiling::mark_ready, profiling::walk));
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(out) = options.still {
            still::install(&mut app, out);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        motion_trace::install(&mut app);
        frame_timeline::install(&mut app);
        app.add_plugins(crate::desktop_update::Plugin { in_game: true })
            .configure_sets(
                Update,
                crate::desktop_update::Captions.after(settings::panel::sync),
            )
            .add_systems(Update, update_required::watch);
    }
    #[cfg(target_arch = "wasm32")]
    app.add_plugins(
        bevy::core_pipeline::fullscreen_material::FullscreenMaterialPlugin::<
            scene::web_sharpening::WorldSharpening,
        >::default(),
    );
    #[cfg(not(target_arch = "wasm32"))]
    crate::perf::install(&mut app);
    // Spread world meshes and textures across frames so a crowded GPU can retire
    // staging allocations while the scene loads. The authored assets keep their detail.
    #[cfg(not(target_arch = "wasm32"))]
    app.insert_resource(bevy::render::render_asset::RenderAssetBytesPerFrame::new(
        24 * 1024 * 1024,
    ));
    app.run();
    Ok(())
}

/// The default log plugin, plus the session log file on desktop and the per-system timer in
/// diagnostic builds.
fn log_plugin() -> bevy::log::LogPlugin {
    bevy::log::LogPlugin {
        #[cfg(not(target_arch = "wasm32"))]
        custom_layer: extra_log_layers,
        ..default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn extra_log_layers(app: &mut App) -> Option<bevy::log::BoxedLayer> {
    let mut layers: Vec<bevy::log::BoxedLayer> = Vec::new();
    layers.extend(crate::client_log::game_layer(app));
    #[cfg(feature = "system-trace")]
    layers.extend(crate::perf::system_trace::layer(app));
    (!layers.is_empty()).then(|| Box::new(layers) as bevy::log::BoxedLayer)
}

fn init_ui_font(mut commands: Commands, asset_server: Res<AssetServer>) {
    let font = asset_server.load("ui/fonts/ui_sans.ttf");
    commands.insert_resource(i18n::UiFont(font));
}

fn apply_ui_font(ui_font: Res<i18n::UiFont>, mut query: Query<&mut TextFont, Added<TextFont>>) {
    for mut tf in &mut query {
        if tf.font == Default::default() {
            tf.font = ui_font.0.clone().into();
        }
    }
}
