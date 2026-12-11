//! Native online entry point. The same launcher handles account recovery and gameplay on Linux and Windows.

mod account;
mod account_view;
mod api;
mod components;
pub(crate) mod form;
mod input;
mod labels;
mod onboarding;
mod view;

use crate::game::{i18n, settings};
use bevy::{asset::AssetMetaCheck, prelude::*};
use form::{Field, Form, Page};
use sha2::{Digest, Sha256};
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

pub const PREVIEW_ENDPOINT: &str = "wss://api.tupibg.com/ws";

#[derive(Clone, Debug, Resource)]
pub struct LauncherOptions {
    pub endpoint: String,
    pub token_file: PathBuf,
    pub asset_root: PathBuf,
}
impl LauncherOptions {
    pub fn from_environment(asset_root: PathBuf) -> Self {
        let endpoint = env::var("TBG_ORIGINS_SERVER").unwrap_or_else(|_| PREVIEW_ENDPOINT.into());
        let config = if cfg!(target_os = "windows") {
            env::var_os("APPDATA")
        } else {
            None
        }
        .map(PathBuf::from)
        .or_else(|| env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| env::var_os("HOME").map(|home| Path::new(&home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
        let dir = config.join("tbg-origins");
        // Keep existing public sessions exactly where older installers put them.
        // Credentials from an explicitly configured alternative server are scoped to its origin.
        let dir = if endpoint == PREVIEW_ENDPOINT
            || env::var_os("TBG_ORIGINS_LOCAL_LAUNCHER_EXEC").as_deref()
                == Some(std::ffi::OsStr::new("1"))
        {
            dir
        } else {
            let digest = Sha256::digest(endpoint.as_bytes());
            dir.join("servers").join(format!("{digest:x}"))
        };
        Self {
            endpoint,
            token_file: dir.join("credential.token"),
            asset_root,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Component)]
enum Choice {
    Account,
    Updates,
    Mute,
    Quieter,
    Louder,
    Play,
    Quit,
    Back,
    Signup,
    EditIdentity,
    SuggestPlayerId,
    Renew,
    Logout,
    Web,
    Language,
    Submit,
    Copy,
    Paste,
    Backup,
    Reveal,
    Look(usize),
    /// ADR-0035 onboarding: the index of an offered starter dinosaur or weapon.
    Mount(usize),
    Weapon(usize),
    /// ADR-0047 character creator controls.
    Creator(onboarding::creator::Action),
    Go(Page),
    Focus(Field),
}

pub fn run(options: LauncherOptions) -> AppExit {
    let settings = settings::storage::load();
    let locale = settings.active_locale();
    let mut form = Form::new(account::read(&options.token_file).is_some());
    form.appearance = form::look_index(&settings.appearance).unwrap_or(0);
    // ADR-0047: a saved session shows its recorded look before any request.
    if form.signed_in {
        form.onboarding.identity = onboarding::creator::stored::read(&options.token_file);
    }
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(crate::gpu_quirks::render_plugin())
                .set(AssetPlugin {
                    file_path: options.asset_root.to_string_lossy().into_owned(),
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: i18n::tr(locale, i18n::TextKey::GameTitle).to_owned(),
                        resolution: (1280, 720).into(),
                        ..default()
                    }),
                    ..default()
                })
                .set(bevy::log::LogPlugin {
                    custom_layer: crate::client_log::launcher_layer,
                    ..default()
                }),
        )
        .add_plugins(crate::gpu_quirks::Plugin)
        .add_plugins(crate::desktop_update::Plugin { in_game: false })
        .add_plugins(crate::menu_scene::MenuScenePlugin)
        .add_plugins(crate::game::launcher_audio::Plugin(
            options.asset_root.clone(),
        ))
        .insert_resource(ClearColor(Color::srgb(0.035, 0.055, 0.046)))
        .insert_resource(options)
        .insert_resource(settings)
        .insert_resource(form)
        .init_resource::<api::Requests>()
        .insert_non_send(input::ClipboardState::default())
        .add_systems(Startup, view::setup)
        .add_systems(
            Update,
            (
                input::poll,
                input::dropped,
                input::controls,
                (
                    onboarding::creator::drag,
                    onboarding::creator::keys,
                    onboarding::creator::steer,
                ),
                view::rebuild,
                (onboarding::creator::refresh, onboarding::creator::mirror),
                account_view::field_text,
                components::hover,
                components::tooltip,
                view::resize,
                view::motion,
                view::scroll,
            )
                .chain(),
        )
        .run()
}
fn launch(options: &LauncherOptions) -> std::io::Result<()> {
    let mut command = Command::new(env::current_exe()?);
    command
        .arg("--connect")
        .arg(&options.endpoint)
        .arg("--token-file")
        .arg(&options.token_file)
        .arg("--asset-root")
        .arg(&options.asset_root);
    #[cfg(target_os = "linux")]
    if env::var_os("TBG_ORIGINS_LOCAL_LAUNCHER_EXEC").as_deref() == Some(std::ffi::OsStr::new("1"))
    {
        use std::os::unix::process::CommandExt;
        command.env_remove("TBG_ORIGINS_LOCAL_LAUNCHER_EXEC");
        return Err(command.exec());
    }
    command.spawn().map(|_| ())
}
