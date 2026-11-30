//! Native start screen for the Origins beta: play online, train offline or quit.
//!
//! winit allows one event loop per process, so the launcher starts the chosen
//! mode as a fresh process of the same executable and then closes itself.

use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};

/// The protected preview server (ADR-0023); `TBG_ORIGINS_SERVER` overrides it.
pub const PREVIEW_ENDPOINT: &str = "wss://api.tupibg.com/ws";
const TITLE: &str = "TBG Origins";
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
        let config = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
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

#[derive(Clone, Copy, Component, Debug, Eq, PartialEq)]
enum Choice {
    Online,
    Training,
    Quit,
}

#[derive(Component)]
struct Feedback;

pub fn run(options: LauncherOptions) -> AppExit {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: TITLE.to_owned(),
                resolution: (1280, 720).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(BACKGROUND))
        .insert_resource(options)
        .add_systems(Startup, setup)
        .add_systems(Update, (hover, choose).chain())
        .run()
}

fn setup(mut commands: Commands, options: Res<LauncherOptions>) {
    commands.spawn(Camera2d);
    let credential = if options.has_credential() {
        "Beta credential found. Credentials last 24 hours."
    } else {
        "No beta credential yet. Ask the operator for one (tbg-origins-credential)."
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
    text(&mut commands, panel, "TBG ORIGINS", 54.0, ACCENT);
    text(
        &mut commands,
        panel,
        "Closed beta - Ancestral Forest",
        20.0,
        MUTED,
    );
    spacer(&mut commands, panel, 10.0);
    button(
        &mut commands,
        panel,
        Choice::Online,
        "Play online  [Enter]",
        options.has_credential(),
    );
    button(
        &mut commands,
        panel,
        Choice::Training,
        "Offline raptor training  [T]",
        true,
    );
    button(&mut commands, panel, Choice::Quit, "Quit  [Esc]", true);
    spacer(&mut commands, panel, 10.0);
    text(
        &mut commands,
        panel,
        &format!("Server {}", options.endpoint),
        15.0,
        MUTED,
    );
    let feedback = text(&mut commands, panel, credential, 15.0, MUTED);
    commands.entity(feedback).insert(Feedback);
}

fn text(commands: &mut Commands, parent: Entity, value: &str, size: f32, color: Color) -> Entity {
    commands
        .spawn((
            Text::new(value),
            TextFont::from_font_size(size),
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

fn button(commands: &mut Commands, parent: Entity, choice: Choice, label: &str, enabled: bool) {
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
    buttons: Query<(&Choice, &RelativeCursorPosition)>,
    mut feedback: Single<&mut Text, With<Feedback>>,
    mut exit: MessageWriter<AppExit>,
) {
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
    if choice == Choice::Online && !options.has_credential() {
        feedback.0 = format!(
            "A credential is required at {}",
            options.token_file.display()
        );
        return;
    }
    if choice != Choice::Quit {
        if let Err(message) = launch(choice, &options) {
            feedback.0 = message;
            return;
        }
    }
    exit.write(AppExit::Success);
}

fn launch(choice: Choice, options: &LauncherOptions) -> Result<(), String> {
    let executable =
        env::current_exe().map_err(|_| "The game executable could not be located".to_owned())?;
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
        Choice::Quit => return Ok(()),
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|_| "The game could not be started".to_owned())
}
