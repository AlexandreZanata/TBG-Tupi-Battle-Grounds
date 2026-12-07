//! ECO06 independent life, recovery, frontier justice and PvP loot on the client (ADR-0041):
//! the crest's vitals block, the recovery counter, the wanted board, the loot prompt, the
//! death summary, notices, standing on nameplates and the illegal-attack confirmation. The
//! authority decides every value; the client only shows its views and sends intents.

pub(in crate::game) mod bag;
mod death;
mod feedback;
mod hud;
pub(in crate::game) mod lane;
mod loot;
mod notices;
mod recovery;
pub(in crate::game) mod standing;
pub(in crate::game) mod text;
mod wanted;
mod warning;

pub(in crate::game) use warning::AttackGate;

use bevy::prelude::*;

use super::{city, hunter_bag, session_loop::publish};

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
                    loot::setup,
                    recovery::setup,
                    wanted::setup,
                ),
            )
            .add_systems(
                Update,
                (
                    lane::settle,
                    recovery::update,
                    wanted::update,
                    loot::update,
                    feedback::update,
                    notices::update,
                )
                    .chain()
                    .after(publish)
                    .before(hunter_bag::update)
                    .before(city::paint),
            )
            .add_systems(Update, (hud::update, death::update).after(publish));
    }
}
