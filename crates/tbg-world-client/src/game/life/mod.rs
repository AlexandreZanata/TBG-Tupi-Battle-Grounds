//! ECO06 independent life, recovery, frontier justice and PvP loot on the client (ADR-0041):
//! the crest's vitals block, the death summary, notices, standing on nameplates and the
//! illegal-attack confirmation. The authority decides every value; the client only shows its
//! views and sends intents.

mod death;
mod feedback;
mod hud;
mod lane;
mod notices;
pub(in crate::game) mod standing;
pub(in crate::game) mod text;
mod warning;

pub(in crate::game) use warning::AttackGate;

use bevy::prelude::*;

use super::session_loop::publish;

pub(super) struct LifePlugin;

impl Plugin for LifePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<lane::LifeLane>()
            .init_resource::<AttackGate>()
            .init_resource::<notices::Notices>()
            .add_systems(
                Startup,
                (
                    hud::setup.after(super::hud::setup),
                    notices::setup,
                    death::setup,
                ),
            )
            .add_systems(
                Update,
                (lane::settle, feedback::update, notices::update)
                    .chain()
                    .after(publish),
            )
            .add_systems(Update, (hud::update, death::update).after(publish));
    }
}
