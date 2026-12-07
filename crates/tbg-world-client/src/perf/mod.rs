//! Frame performance core: how a frame's systems run and how their cost is audited (ADR-0059, ADR-0060).
//!
//! Every app that runs a play session calls [`install`] once, after its last plugin and before
//! it runs. A new module builds on this core and does not choose its own threading, clock or
//! timing tools. The rules it is held to are in `docs/perf/RULES.md`;
//! `scripts/check-frame-rules.py` checks the mechanical ones on every pull request.
//!
//! - `executor`: the frame's schedules run in order on the thread that owns their world.
//! - `system_trace`: wall time of every system and schedule (`--features system-trace`).
//! - `write_census`: which components a frame wrote, and on which entities (same feature).
//! - `hidden_ui`: the UI subtrees that are laid out but not shown (same feature).

mod executor;
#[cfg(feature = "system-trace")]
mod hidden_ui;
#[cfg(feature = "system-trace")]
pub mod system_trace;
#[cfg(feature = "system-trace")]
mod write_census;

use bevy::prelude::*;

/// Installs the frame core. Schedules added after this call keep Bevy's default executor, so
/// it comes after every plugin.
pub fn install(app: &mut App) {
    #[cfg(feature = "system-trace")]
    {
        system_trace::install(app);
        write_census::install(app);
        hidden_ui::install(app);
    }
    executor::install(app);
}
