//! ECO06 independent life, recovery, frontier justice and PvP loot on the client (ADR-0041):
//! the standing each explorer's row carries and the illegal-attack confirmation. The authority
//! decides every value; the client only shows its views and sends intents.

pub(in crate::game) mod standing;
mod warning;

pub(in crate::game) use warning::AttackGate;

use bevy::prelude::*;

pub(super) struct LifePlugin;

impl Plugin for LifePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AttackGate>();
    }
}
