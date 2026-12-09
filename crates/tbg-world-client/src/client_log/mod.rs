//! Keeps each desktop session's log, and any panic, in a file the player can send.
//!
//! On Windows the console window closes with the process, so a freeze that ends in a crash left
//! nothing to read. The launcher and the game each write their own file next to `settings.json`
//! (`%APPDATA%\tbg-origins\logs` on Windows, `$XDG_STATE_HOME/tbg-origins/logs` or
//! `~/.local/state/tbg-origins/logs` on Linux), and the previous session's file is kept beside it.
//! The file holds the same lines as the console: the client never logs credentials.

mod panic_hook;
mod path;
mod session;

use bevy::{
    log::{BoxedLayer, tracing_subscriber::fmt},
    prelude::*,
};

pub use path::log_dir;

/// Which process writes the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Launcher,
    Game,
}

impl Role {
    fn stem(self) -> &'static str {
        match self {
            Role::Launcher => "launcher",
            Role::Game => "game",
        }
    }
}

/// `LogPlugin::custom_layer` for the launcher process.
pub fn launcher_layer(_: &mut App) -> Option<BoxedLayer> {
    layer(Role::Launcher)
}

/// `LogPlugin::custom_layer` for the game process.
pub fn game_layer(_: &mut App) -> Option<BoxedLayer> {
    layer(Role::Game)
}

/// Opens the session file and catches panics into it. Without a writable directory the game
/// still runs, logging to the console only.
fn layer(role: Role) -> Option<BoxedLayer> {
    let dir = log_dir()?;
    let log = match session::SessionLog::open(&dir, role.stem()) {
        Ok(log) => log,
        Err(error) => {
            eprintln!(
                "The session log could not be opened in {}: {error}",
                dir.display()
            );
            return None;
        }
    };
    panic_hook::install(log.clone());
    Some(Box::new(
        fmt::layer()
            .with_ansi(false)
            .with_thread_names(true)
            .with_writer(log),
    ))
}
