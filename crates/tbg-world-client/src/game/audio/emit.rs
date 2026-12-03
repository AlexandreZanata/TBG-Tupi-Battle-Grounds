//! Resolve an event to one manifest variant, shape it for the listener and hand it to the backend.

use bevy::math::Vec2;

use super::{
    decode::AudioBank,
    profile::{self, Heard, SfxShape},
    sink::PlaySink,
    variation::Variation,
};

/// Quieter than this is not worth a voice.
const MIN_AUDIBLE: f32 = 0.004;
/// Footsteps published before schema 2 were mixed for this playback level.
const LEGACY_STEP_GAIN: f32 = 0.54;

/// Where the local actor stands and which way the camera's right side points on the ground.
#[derive(Clone, Copy, Debug)]
pub(super) struct Listener {
    pub at: Vec2,
    pub right: Vec2,
}

pub(super) struct Emitter<'a, 'b> {
    pub bank: &'a mut AudioBank,
    pub sink: &'a mut PlaySink<'b>,
    pub variation: &'a mut Variation,
    /// `None` until the local actor is in view. Positioned sounds wait for it.
    pub listener: Option<Listener>,
}

impl Emitter<'_, '_> {
    /// Play the first of `events` this entity or its species family has a sound for.
    /// Returns whether a variant existed and was audible at `at` (world meters).
    pub(super) fn entity(
        &mut self,
        key: &str,
        events: &[&str],
        surface: &str,
        at: Vec2,
        scale: f32,
    ) -> bool {
        for event in events {
            let variants = self.bank.sfx_variants(key, event, surface);
            if !variants.is_empty() {
                return self.play(&variants, (key, event, surface), Some(at), scale);
            }
        }
        false
    }

    /// Play a weapon event, falling back to the shared handling set for everything but shots.
    pub(super) fn weapon(&mut self, key: &str, event: &str, at: Vec2, scale: f32) -> bool {
        let variants = self.bank.weapon_variants(key, event);
        !variants.is_empty() && self.play(&variants, (key, event, ""), Some(at), scale)
    }

    /// Play an unpositioned interface cue.
    pub(super) fn interface(&mut self, event: &str) -> bool {
        let variants = self.bank.sfx_variants("ui", event, "");
        !variants.is_empty() && self.play(&variants, ("ui", event, ""), None, 1.0)
    }

    /// Decode or fetch every variant of a weapon event ahead of its first use.
    pub(super) fn warm_weapon(&mut self, key: &str, event: &str) {
        for index in self.bank.weapon_variants(key, event) {
            let Some((id, path)) = self
                .bank
                .entry(index)
                .map(|e| (e.id.clone(), e.path.clone()))
            else {
                continue;
            };
            self.sink.warm(self.bank, &id, &path);
        }
    }

    /// The id and path of each line a character has for an event in one locale.
    pub(super) fn voice_lines(
        &self,
        character: &str,
        locale: &str,
        event: &str,
    ) -> Vec<(String, String)> {
        self.bank
            .voices_for(character, locale, event)
            .into_iter()
            .map(|entry| (entry.id.clone(), entry.path.clone()))
            .collect()
    }

    pub(super) fn say(&mut self, id: &str, path: &str) {
        self.sink.play_voice(self.bank, id, path);
    }

    fn play(
        &mut self,
        variants: &[usize],
        group: (&str, &str, &str),
        at: Option<Vec2>,
        scale: f32,
    ) -> bool {
        let choice = variants[self.variation.pick(group, variants.len())];
        let Some(entry) = self.bank.entry(choice) else {
            return false;
        };
        let rule = profile::propagation(entry, group.0);
        let heard = match (rule.max_distance_m > 0.0, at, self.listener) {
            (false, ..) => Heard {
                gain: 1.0,
                pan: 0.0,
                cutoff_hz: f32::MAX,
            },
            (true, Some(at), Some(listener)) => {
                profile::hear(at - listener.at, listener.right, rule.max_distance_m)
            }
            _ => return false,
        };
        let legacy = entry.class.is_empty() && matches!(entry.event.as_str(), "step" | "run_step");
        let authored = if entry.gain.is_finite() {
            entry.gain.clamp(0.0, 2.0)
        } else {
            1.0
        };
        let level = heard.gain * authored * scale * if legacy { LEGACY_STEP_GAIN } else { 1.0 };
        if level.is_nan() || level <= MIN_AUDIBLE {
            return false;
        }
        let (jitter, rate) = profile::vary(rule, self.variation.unit(), self.variation.unit());
        let shape = SfxShape {
            gain: level * jitter,
            pan: heard.pan,
            priority: rule.priority,
            rate,
            cutoff_hz: heard.cutoff_hz,
        };
        let (id, path) = (entry.id.clone(), entry.path.clone());
        self.sink.play_sfx(self.bank, &id, &path, shape);
        true
    }
}
