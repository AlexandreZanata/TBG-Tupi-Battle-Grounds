//! Occasional unprompted vocals from nearby wildlife, matched to what the animal is doing.

use tbg_world_core::content::DefinitionKind;
use tbg_world_protocol::EntityLife;

use super::{
    emit::Emitter,
    entity_events::{EntityMemory, position},
};
use crate::game::{GameCatalog, GameFrame};

const CALL_MAX_M: f32 = 24.0;
const CALL_GAIN: f32 = 0.55;
const CALL_MIN_S: f32 = 10.0;
const CALL_SPAN_S: f32 = 12.0;
/// The graze clip takes over after this long at rest (locomotion gait blend).
const GRAZING_AFTER_S: f32 = 2.0;
/// What a settled animal may voice. A missing sound falls back to its call.
const RESTING_VOCALS: [&str; 4] = ["call", "idle", "graze", "breath"];

pub(super) struct Wildlife {
    next_at: f32,
}

impl Default for Wildlife {
    fn default() -> Self {
        Self { next_at: 11.0 }
    }
}

/// When the cadence comes due, let one live creature near the listener be heard, and name it
/// so its body can voice the call too.
pub(super) fn voice(
    frame: &GameFrame,
    catalog: &GameCatalog,
    memory: &EntityMemory,
    wildlife: &mut Wildlife,
    emitter: &mut Emitter<'_, '_>,
    now: f32,
) -> Option<(u64, u64)> {
    let listener = emitter.listener?;
    if now < wildlife.next_at {
        return None;
    }
    let nearby: Vec<_> = frame
        .entities
        .iter()
        .filter(|entity| !entity.local && entity.life == EntityLife::Live)
        .filter(|entity| position(entity).distance(listener.at) <= CALL_MAX_M)
        .filter_map(|entity| {
            let definition = catalog.0.definition_id(entity.content_ref)?;
            (definition.kind == DefinitionKind::Creature).then_some((entity, definition.key))
        })
        .collect();
    if nearby.is_empty() {
        return None;
    }
    let pick = |unit: f32, count: usize| ((unit * count as f32) as usize).min(count - 1);
    let (entity, species) = nearby[pick(emitter.variation.unit(), nearby.len())];
    let settled = memory
        .resting_for((entity.id, entity.generation), now)
        .is_some_and(|rest| rest >= GRAZING_AFTER_S);
    let vocal = if settled {
        RESTING_VOCALS[pick(emitter.variation.unit(), RESTING_VOCALS.len())]
    } else {
        "call"
    };
    emitter.entity(species, &[vocal, "call"], "", position(entity), CALL_GAIN);
    wildlife.next_at = now + CALL_MIN_S + emitter.variation.unit() * CALL_SPAN_S;
    Some((entity.id, entity.generation))
}
