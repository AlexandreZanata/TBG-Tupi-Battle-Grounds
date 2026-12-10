//! Chronicles of the Frontier on the client (`ADR-0067` §6–§7): the journal state fed by the
//! server's views, the intent outbox, interface acknowledgements, the NPC dialogue, the journal
//! panel, the HUD tracker and toasts, NPC markers and the Ancestral Trail. The client displays
//! the authority's state and sends intentions; it never computes progress or rewards.

mod arena_looks;
pub(in crate::game) mod catalog;
mod clock;
mod demo;
pub(in crate::game) mod dialogue;
pub(in crate::game) mod dialogue_lines;
pub(in crate::game) mod hud;
mod ingest;
pub(in crate::game) mod journal;
pub(in crate::game) mod markers;
pub(in crate::game) mod npc_looks;
pub(in crate::game) mod npcs;
mod outbox;
mod prefs;
mod settings_ui;
pub(in crate::game) mod state;
pub(in crate::game) mod trail;
mod ui_acks;

use bevy::prelude::*;

pub(in crate::game) use journal::JournalUi;
pub(in crate::game) use prefs::ChroniclePrefs;
#[cfg(test)]
pub(in crate::game) use prefs::HotKey;
pub(in crate::game) use settings_ui::{ChronicleChoice, rows as settings_rows};

pub(in crate::game) struct ChroniclesPlugin;

impl Plugin for ChroniclesPlugin {
    fn build(&self, app: &mut App) {
        if let Some(demo) = demo::Demo::from_env() {
            app.insert_resource(demo);
        }
        app.init_resource::<state::Chronicles>()
            .init_resource::<clock::ServerClock>()
            .init_resource::<outbox::ChronicleOutbox>()
            .init_resource::<ui_acks::WantedAcks>()
            .init_resource::<journal::JournalUi>()
            .init_resource::<dialogue::DialogueUi>()
            .init_resource::<markers::ChronicleMarks>()
            .init_resource::<trail::TrailGoal>()
            .init_resource::<trail::TrailPlanner>()
            .add_systems(
                Startup,
                (
                    npcs::setup,
                    dialogue::setup,
                    markers::setup,
                    hud::setup_tracker,
                    hud::setup_toasts,
                ),
            )
            .add_systems(
                Update,
                (
                    ingest::ingest,
                    (
                        dialogue::talk_on_open,
                        dialogue::update,
                        journal::toggle,
                        journal::update,
                    )
                        .chain(),
                    (ui_acks::refresh, ui_acks::report.run_if(ui_acks::wanted)).chain(),
                    (
                        trail::toggle,
                        trail::aim.run_if(trail::aiming),
                        trail::update.run_if(trail::active),
                    )
                        .chain(),
                    (
                        hud::update_tracker.run_if(hud::tracker_needed),
                        hud::update_toasts.run_if(hud::toasts_needed),
                    )
                        .chain(),
                    (
                        markers::rebuild,
                        markers::update_world.run_if(markers::badges_needed),
                    )
                        .chain(),
                    outbox::flush.run_if(outbox::has_work),
                )
                    .chain()
                    .after(crate::game::city::route),
            )
            .add_systems(Update, settings_ui::update);
    }
}
