//! Native start screen for the Origins beta: play online, train offline or quit.
//!
//! winit allows one event loop per process, so the launcher starts the chosen
//! mode as a fresh process of the same executable and then closes itself.

mod account;

use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

use bevy::{asset::AssetMetaCheck, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};

use crate::game::{i18n, settings};

/// The protected preview server (ADR-0023); `TBG_ORIGINS_SERVER` overrides it.
pub const PREVIEW_ENDPOINT: &str = "wss://api.tupibg.com/ws";
const BACKGROUND: Color = Color::srgb(0.07, 0.10, 0.08);
const PANEL: Color = Color::srgba(0.10, 0.15, 0.11, 0.92);
const BUTTON: Color = Color::srgb(0.18, 0.30, 0.18);
const BUTTON_HOVER: Color = Color::srgb(0.27, 0.43, 0.24);
const BUTTON_DISABLED: Color = Color::srgb(0.20, 0.22, 0.20);
const ACCENT: Color = Color::srgb(0.93, 0.74, 0.36);
const TEXT: Color = Color::srgb(0.92, 0.95, 0.90);
const MUTED: Color = Color::srgb(0.66, 0.74, 0.66);

/// Where the launcher sends the player.
#[derive(Clone, Debug, Resource)]
pub struct LauncherOptions {
    pub endpoint: String,
    pub token_file: PathBuf,
    pub asset_root: PathBuf,
}

impl LauncherOptions {
    /// Defaults: the preview server and `$XDG_CONFIG_HOME/tbg-origins/credential.token`.
    pub fn from_environment(asset_root: PathBuf) -> Self {
        let endpoint =
            env::var("TBG_ORIGINS_SERVER").unwrap_or_else(|_| PREVIEW_ENDPOINT.to_owned());
        let config = windows_appdata_dir()
            .or_else(|| env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
            .or_else(|| env::var_os("HOME").map(|home| Path::new(&home).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            endpoint,
            token_file: config.join("tbg-origins").join("credential.token"),
            asset_root,
        }
    }

    fn has_credential(&self) -> bool {
        self.token_file.is_file()
    }
}

fn windows_appdata_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        return env::var_os("APPDATA").map(PathBuf::from);
    }
    #[cfg(not(target_os = "windows"))]
    None
}

#[derive(Clone, Copy, Component, Debug, Eq, PartialEq)]
enum Choice {
    Online,
    Training,
    Account,
    Quit,
}

#[derive(Component)]
struct Feedback;

pub fn run(options: LauncherOptions) -> AppExit {
    let settings = settings::storage::load();
    let locale = settings.active_locale();
    App::new()
        .add_plugins(
            DefaultPlugins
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
                }),
        )
        .insert_resource(ClearColor(BACKGROUND))
        .insert_resource(options)
        .insert_resource(settings)
        .add_systems(Startup, setup)
        .add_systems(Update, (hover, account::dropped, choose).chain())
        .run()
}

fn setup(
    mut commands: Commands,
    options: Res<LauncherOptions>,
    settings: Res<settings::SettingsState>,
    asset_server: Res<AssetServer>,
) {
    let locale = settings.active_locale();
    let font = i18n::UiFont(asset_server.load("ui/fonts/ui_sans.ttf"));
    commands.spawn(Camera2d);
    let credential = if options.has_credential() {
        i18n::tr(locale, i18n::TextKey::LauncherCredentialFound)
    } else {
        i18n::tr(locale, i18n::TextKey::LauncherNoCredential)
    };
    let root = commands
        .spawn(Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(14),
            ..default()
        })
        .id();
    let panel = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(56), px(40)),
                row_gap: px(14),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(PANEL),
            ChildOf(root),
        ))
        .id();
    text(&mut commands, panel, "TBG ORIGINS", 54.0, ACCENT, &font);
    text(
        &mut commands,
        panel,
        i18n::tr(locale, i18n::TextKey::LauncherSubtitle),
        20.0,
        MUTED,
        &font,
    );
    spacer(&mut commands, panel, 10.0);
    button(
        &mut commands,
        panel,
        Choice::Online,
        &format!(
            "{}  [Enter]",
            i18n::tr(locale, i18n::TextKey::LauncherPlayOnline)
        ),
        options.has_credential(),
        &font,
    );
    button(
        &mut commands,
        panel,
        Choice::Account,
        account::wording(locale, "Explorer account  [A]", "Conta do explorador  [A]"),
        true,
        &font,
    );
    button(
        &mut commands,
        panel,
        Choice::Training,
        &format!(
            "{}  [T]",
            i18n::tr(locale, i18n::TextKey::LauncherOfflineTraining)
        ),
        true,
        &font,
    );
    button(
        &mut commands,
        panel,
        Choice::Quit,
        &format!("{}  [Esc]", i18n::tr(locale, i18n::TextKey::LauncherQuit)),
        true,
        &font,
    );
    spacer(&mut commands, panel, 10.0);
    text(
        &mut commands,
        panel,
        &format!(
            "{} {}",
            i18n::tr(locale, i18n::TextKey::LauncherServerPrefix),
            options.endpoint
        ),
        15.0,
        MUTED,
        &font,
    );
    let feedback = text(&mut commands, panel, credential, 15.0, MUTED, &font);
    commands.entity(feedback).insert(Feedback);
}

fn text(
    commands: &mut Commands,
    parent: Entity,
    value: &str,
    size: f32,
    color: Color,
    font: &i18n::UiFont,
) -> Entity {
    commands
        .spawn((
            Text::new(value),
            i18n::ui_text_font(font, size),
            TextColor(color),
            ChildOf(parent),
        ))
        .id()
}

fn spacer(commands: &mut Commands, parent: Entity, height: f32) {
    commands.spawn((
        Node {
            height: px(height),
            ..default()
        },
        ChildOf(parent),
    ));
}

fn button(
    commands: &mut Commands,
    parent: Entity,
    choice: Choice,
    label: &str,
    enabled: bool,
    font: &i18n::UiFont,
) {
    let button = commands
        .spawn((
            choice,
            RelativeCursorPosition::default(),
            Node {
                width: px(420),
                height: px(54),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(if enabled { BUTTON } else { BUTTON_DISABLED }),
            ChildOf(parent),
        ))
        .id();
    text(
        commands,
        button,
        label,
        22.0,
        if enabled { TEXT } else { MUTED },
        font,
    );
}

fn hover(
    options: Res<LauncherOptions>,
    mut buttons: Query<(&Choice, &RelativeCursorPosition, &mut BackgroundColor)>,
) {
    for (choice, cursor, mut background) in &mut buttons {
        let enabled = *choice != Choice::Online || options.has_credential();
        background.0 = match (enabled, cursor.cursor_over()) {
            (false, _) => BUTTON_DISABLED,
            (true, true) => BUTTON_HOVER,
            (true, false) => BUTTON,
        };
    }
}

fn choose(
    window: Single<&Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    options: Res<LauncherOptions>,
    settings: Res<settings::SettingsState>,
    buttons: Query<(&Choice, &RelativeCursorPosition)>,
    mut feedback: Single<&mut Text, With<Feedback>>,
    mut exit: MessageWriter<AppExit>,
) {
    let locale = settings.active_locale();
    if !window.focused {
        return;
    }
    let clicked = mouse
        .just_pressed(MouseButton::Left)
        .then(|| {
            buttons
                .iter()
                .find(|(_, cursor)| cursor.cursor_over())
                .map(|(choice, _)| *choice)
        })
        .flatten();
    let pressed = if keys.just_pressed(KeyCode::Enter) {
        Some(Choice::Online)
    } else if keys.just_pressed(KeyCode::KeyA) {
        Some(Choice::Account)
    } else if keys.just_pressed(KeyCode::KeyT) {
        Some(Choice::Training)
    } else if keys.just_pressed(KeyCode::Escape) {
        Some(Choice::Quit)
    } else {
        None
    };
    let Some(choice) = clicked.or(pressed) else {
        return;
    };
    if choice == Choice::Account {
        feedback.0 = if account::open(&options.endpoint) {
            account::wording(
                locale,
                "After signing in, download your session and drop it here.",
                "Depois de entrar, baixe a sessão e arraste o arquivo para cá.",
            )
        } else {
            account::wording(
                locale,
                "The account portal could not open.",
                "Não foi possível abrir o portal da conta.",
            )
        }
        .to_owned();
        return;
    }
    if choice == Choice::Online && !options.has_credential() {
        feedback.0 = format!(
            "{} ({})",
            i18n::tr(locale, i18n::TextKey::LauncherNeedCredentialToPlay),
            options.token_file.display()
        );
        return;
    }
    if choice != Choice::Quit {
        if let Err(message) = launch(choice, &options, locale) {
            feedback.0 = message;
            return;
        }
    }
    exit.write(AppExit::Success);
}

fn launch(choice: Choice, options: &LauncherOptions, locale: i18n::Locale) -> Result<(), String> {
    let executable = env::current_exe()
        .map_err(|_| i18n::tr(locale, i18n::TextKey::LauncherFailedStart).to_owned())?;
    let mut command = Command::new(executable);
    match choice {
        Choice::Online => {
            command
                .arg("--connect")
                .arg(&options.endpoint)
                .arg("--token-file")
                .arg(&options.token_file)
                .arg("--asset-root")
                .arg(&options.asset_root);
        }
        Choice::Training => {
            command
                .arg("--raptor-prototype")
                .arg("--asset-root")
                .arg(&options.asset_root);
        }
        Choice::Account | Choice::Quit => return Ok(()),
    }
    #[cfg(target_os = "linux")]
    if env::var_os("TBG_ORIGINS_LOCAL_LAUNCHER_EXEC").as_deref() == Some(std::ffi::OsStr::new("1"))
    {
        use std::os::unix::process::CommandExt;
        command.env_remove("TBG_ORIGINS_LOCAL_LAUNCHER_EXEC");
        let _ = command.exec();
        return Err(i18n::tr(locale, i18n::TextKey::LauncherFailedStart).to_owned());
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|_| i18n::tr(locale, i18n::TextKey::LauncherFailedStart).to_owned())
}
