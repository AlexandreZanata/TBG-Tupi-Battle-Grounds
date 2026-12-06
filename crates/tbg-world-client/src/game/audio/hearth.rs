//! Position one quiet periodic crackle at the nearest visible, lit city hearth.

use bevy::prelude::*;

use crate::game::{ClientStatus, GameFrame, lighting::Emitter as LightEmitter};

use super::emit::Emitter;

const CUTOFF_M: f32 = 12.0;
const RECHECK_S: f32 = 0.5;
/// With mixer pitch variation, the longest 3.6 s take still ends before the next cue.
const INTERVAL_S: f32 = 3.85;
const VARIATION_S: f32 = 1.3;

#[derive(Default)]
pub(super) struct HearthCrackle {
    next_at: f32,
}

impl HearthCrackle {
    pub(super) fn update(
        &mut self,
        frame: &GameFrame,
        hearths: &Query<&LightEmitter>,
        emitter: &mut Emitter<'_, '_>,
        now: f32,
    ) {
        if now < self.next_at || frame.status != ClientStatus::Active {
            return;
        }
        self.next_at = now + RECHECK_S;
        let Some(listener) = emitter.listener else {
            return;
        };
        let nearest = hearths
            .iter()
            .filter_map(|hearth| hearth.hearth_sound(frame))
            .filter_map(|(position, strength)| {
                let at = position.xz();
                let distance = at.distance_squared(listener.at);
                (distance < CUTOFF_M * CUTOFF_M && strength > 0.08)
                    .then_some((distance, at, strength))
            })
            .min_by(|(a, _, _), (b, _, _)| a.total_cmp(b));
        if let Some((_, at, strength)) = nearest
            && emitter.entity("city-hearth", &["crackle"], "", at, 0.65 * strength)
        {
            self.next_at = now + INTERVAL_S + emitter.variation.unit() * VARIATION_S;
        }
    }
}
