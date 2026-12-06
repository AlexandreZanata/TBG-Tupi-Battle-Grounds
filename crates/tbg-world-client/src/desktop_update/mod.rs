//! Shared native desktop update controls. Downloads stay off the render thread and activation requires a separate click.

use crate::frontier_ui as ui;
use crate::game::{
    i18n::{Locale, UiFont, ui_text_font},
    settings::SettingsState,
};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use std::{
    fs::File,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
};
use tbg_origins_updater::{Error, Installation, Prepared, Release, Version};

#[derive(Component)]
struct Control {
    game: bool,
}
#[derive(Component)]
struct Caption;
#[derive(Component)]
struct LauncherCaption;
#[derive(Message)]
pub(crate) struct LauncherActivation;
/// The system that writes the captions. An app that spawns the widget during a frame orders
/// this set after the spawn, so the caption is written on the widget's first frame.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Captions;

pub(crate) fn launcher_caption(commands: &mut Commands, text: Entity) {
    commands
        .entity(text)
        .insert((Text::new(""), Caption, LauncherCaption));
}
#[derive(Resource)]
struct Updater {
    install: Option<Installation>,
    state: Phase,
    incoming: Option<Mutex<mpsc::Receiver<Message>>>,
    count: Arc<AtomicU64>,
    // Keep the kernel activation lock until the outgoing client has shut down.
    handoff: Option<File>,
}
enum Phase {
    Idle,
    Checking,
    Latest,
    Found(Release),
    Downloading(Release),
    Ready(Prepared),
    Error(Error),
    Restarting,
}
enum Message {
    Checked(Result<Release, Error>),
    Downloaded(Result<Prepared, Error>),
}
pub(crate) struct Plugin;
impl bevy::app::Plugin for Plugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Updater {
            install: Installation::detect().ok(),
            state: Phase::Idle,
            incoming: None,
            count: Default::default(),
            handoff: None,
        })
        .add_message::<LauncherActivation>()
        .add_systems(Startup, tbg_origins_updater::ready)
        .add_systems(Update, update.in_set(Captions));
    }
}
pub(crate) fn widget(c: &mut Commands, parent: Entity, font: &UiFont, game: bool) {
    let button = c
        .spawn((
            Control { game },
            RelativeCursorPosition::default(),
            Node {
                min_height: px(if game { 40. } else { 30. }),
                padding: UiRect::axes(px(10), px(3)),
                border: UiRect::all(px(1)),
                border_radius: if game {
                    ui::small_radius()
                } else {
                    BorderRadius::all(px(4))
                },
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BorderColor::all(if game {
                ui::BORDER
            } else {
                Color::srgb(0.31, 0.34, 0.26)
            }),
            BackgroundColor(if game {
                ui::CARD
            } else {
                Color::srgb(0.13, 0.17, 0.14)
            }),
            ChildOf(parent),
        ))
        .id();
    c.spawn((
        Caption,
        Text::new(""),
        ui_text_font(font, if game { ui::TEXT_SIZE } else { 13.0 }),
        TextColor(if game {
            ui::IVORY
        } else {
            Color::srgb(0.88, 0.82, 0.67)
        }),
        ChildOf(button),
    ));
}
fn text(s: &Phase, version: Option<(Version, bool)>, pt: bool, bytes: u64) -> String {
    let w = |p: &'static str, e: &'static str| if pt { p } else { e };
    let Some((v, candidate)) = version else {
        return w(
            "Atualizações disponíveis na instalação oficial",
            "Updates available in official installations",
        )
        .into();
    };
    if candidate && matches!(s, Phase::Idle | Phase::Latest) {
        return format!(
            "{} v{v}  ·  {}",
            w("Prévia", "Preview"),
            w("Verificar release", "Check release")
        );
    }
    match s {
        Phase::Idle => format!(
            "v{v}  ·  {}",
            w("Verificar atualização", "Check for updates")
        ),
        Phase::Checking => w(
            "Verificando o GitHub Releases…",
            "Checking GitHub Releases…",
        )
        .into(),
        Phase::Latest => format!(
            "v{v}  ·  {}",
            w(
                "Versão atual. Verificar novamente",
                "Up to date. Check again"
            )
        ),
        Phase::Found(r) => format!(
            "{} v{}  ·  {} MiB",
            w("Baixar", "Download"),
            r.version,
            r.size.div_ceil(1 << 20)
        ),
        Phase::Downloading(r) => format!(
            "{} v{}  ·  {}%",
            w("Baixando", "Downloading"),
            r.version,
            bytes.saturating_mul(100).checked_div(r.size).unwrap_or(0)
        ),
        Phase::Ready(p) => format!(
            "v{}  ·  {}",
            p.version,
            w("Reiniciar o cliente e aplicar", "Restart client and apply")
        ),
        Phase::Restarting => w("Reiniciando…", "Restarting…").into(),
        Phase::Error(e) => format!(
            "{}  ·  {}",
            match e {
                Error::Offline => w("Sem conexão com o GitHub", "Unable to reach GitHub"),
                Error::RateLimited => w(
                    "Limite do GitHub. Aguarde",
                    "GitHub request limit. Wait a moment"
                ),
                Error::InvalidPackage => w(
                    "O pacote não passou na verificação",
                    "Package verification failed"
                ),
                Error::Storage => w("Falha ao gravar a atualização", "Unable to save the update"),
                Error::Busy => w(
                    "Outra instalação está em andamento",
                    "Another installation is in progress"
                ),
                Error::Changed => w(
                    "A instalação mudou. Reabra o jogo",
                    "Installation changed. Reopen the game"
                ),
                Error::Unsupported => w("Instalação incompatível", "Unsupported installation"),
            },
            w("Verificar novamente", "Check again")
        ),
    }
}
fn update(
    mut state: ResMut<Updater>,
    settings: Res<SettingsState>,
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<(
        &Control,
        &RelativeCursorPosition,
        &ComputedNode,
        &InheritedVisibility,
    )>,
    mut labels: Query<(&mut Text, Has<LauncherCaption>), With<Caption>>,
    mut activations: MessageReader<LauncherActivation>,
    mut exit: MessageWriter<AppExit>,
    mut prev: Local<Option<(u64, Locale)>>,
) {
    if let Some(rx) = &state.incoming {
        let msg = rx.lock().ok().and_then(|r| match r.try_recv() {
            Ok(m) => Some(m),
            Err(mpsc::TryRecvError::Disconnected) => Some(Message::Checked(Err(Error::Offline))),
            Err(_) => None,
        });
        if let Some(msg) = msg {
            state.incoming = None;
            state.state = match msg {
                Message::Checked(Ok(r))
                    if state
                        .install
                        .as_ref()
                        .is_some_and(|i| !i.accepts(r.version)) =>
                {
                    Phase::Latest
                }
                Message::Checked(Ok(r)) => Phase::Found(r),
                Message::Downloaded(Ok(p)) => Phase::Ready(p),
                Message::Checked(Err(e)) | Message::Downloaded(Err(e)) => Phase::Error(e),
            };
            *prev = None;
        }
    }
    let pressed = mouse
        .just_pressed(MouseButton::Left)
        .then(|| {
            buttons.iter().find(|(button, cursor, node, visibility)| {
                (!button.game || settings.updates_visible())
                    && visibility.get()
                    && !node.is_empty()
                    && cursor.cursor_over()
            })
        })
        .flatten();
    let game = pressed
        .map(|(btn, ..)| btn.game)
        .or_else(|| activations.read().next().map(|_| false));
    if let Some(game) = game
        && let Some(install) = state.install.clone()
    {
        let phase = std::mem::replace(&mut state.state, Phase::Idle);
        match phase {
            Phase::Idle | Phase::Latest | Phase::Error(_) => {
                let (tx, rx) = mpsc::sync_channel(1);
                state.incoming = Some(Mutex::new(rx));
                state.state = Phase::Checking;
                std::thread::spawn(move || {
                    let _ = tx.send(Message::Checked(tbg_origins_updater::latest()));
                });
            }
            Phase::Found(r) => {
                let (tx, rx) = mpsc::sync_channel(1);
                state.incoming = Some(Mutex::new(rx));
                state.count.store(0, Ordering::Relaxed);
                let progress = state.count.clone();
                state.state = Phase::Downloading(r.clone());
                std::thread::spawn(move || {
                    let p = install.prepare(&r, |n| progress.store(n, Ordering::Relaxed));
                    let _ = tx.send(Message::Downloaded(p));
                });
            }
            Phase::Ready(p) => match p.restart(game) {
                Ok(lock) => {
                    state.handoff = Some(lock);
                    state.state = Phase::Restarting;
                    exit.write(AppExit::Success);
                }
                Err(e) => state.state = Phase::Error(e),
            },
            other => state.state = other,
        }
        *prev = None;
    }
    let n = state.count.load(Ordering::Relaxed);
    let locale = settings.active_locale();
    let key = (n >> 18, locale);
    if *prev != Some(key) || labels.iter().any(|(v, _)| v.0.is_empty()) {
        let label = text(
            &state.state,
            state.install.as_ref().map(|i| (i.version, i.candidate)),
            locale == Locale::PtBr,
            n,
        );
        for (mut caption, launcher) in &mut labels {
            caption.0 = if launcher && matches!(state.state, Phase::Idle) {
                if locale == Locale::PtBr {
                    "Verificar atualizações"
                } else {
                    "Check for updates"
                }
                .to_owned()
            } else {
                label.clone()
            };
        }
        *prev = Some(key)
    }
}
