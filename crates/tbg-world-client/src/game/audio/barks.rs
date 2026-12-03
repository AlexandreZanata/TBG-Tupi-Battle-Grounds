//! Localized character barks: cooldowns, round-robin lines, greeting and idle cadence.

use std::collections::HashMap;

use super::emit::Emitter;

const IDLE_BARK_MIN_S: f32 = 35.0;
const IDLE_BARK_SPAN_S: f32 = 30.0;
/// No two lines of any kind closer than this, except the greeting.
const ANY_BARK_GAP_S: f32 = 4.5;

pub(super) struct Barks {
    pub profile: &'static str,
    pub last_locale_seq: u32,
    next_idle_at: f32,
    last_at: HashMap<&'static str, f32>,
    last_any_at: f32,
    cursors: HashMap<&'static str, usize>,
}

impl Default for Barks {
    fn default() -> Self {
        Self {
            profile: "explorer_default",
            last_locale_seq: 0,
            next_idle_at: 42.0,
            last_at: HashMap::new(),
            last_any_at: -30.0,
            cursors: HashMap::new(),
        }
    }
}

impl Barks {
    fn ready(&self, event: &'static str, now: f32) -> bool {
        let min_gap = match event {
            "combat" => 14.0,
            "victory" | "hurt" => 10.0,
            "mount" | "dismount" => 8.0,
            "idle" => 24.0,
            "region_enter" => 20.0,
            "danger" => 30.0,
            "low_health" => 40.0,
            "loot_pickup" => 45.0,
            _ => 0.0,
        };
        // A greeting and the character's own defeat are never held back by an earlier line.
        if !matches!(event, "greeting" | "death") && now - self.last_any_at < ANY_BARK_GAP_S {
            return false;
        }
        self.last_at
            .get(event)
            .is_none_or(|&prev| now - prev >= min_gap)
    }

    /// Speak the next line of `event` if its cooldown allows. Returns whether a line played.
    pub(super) fn say(
        &mut self,
        event: &'static str,
        locale: &str,
        now: f32,
        emitter: &mut Emitter<'_, '_>,
    ) -> bool {
        if !self.ready(event, now) {
            return false;
        }
        let lines = emitter.voice_lines(self.profile, locale, event);
        if lines.is_empty() {
            return false;
        }
        let cursor = self.cursors.entry(event).or_insert(0);
        let (id, path) = &lines[*cursor % lines.len()];
        *cursor = cursor.wrapping_add(1);
        emitter.say(id, path);
        self.last_at.insert(event, now);
        self.last_any_at = now;
        true
    }

    /// An occasional remark while connected, retried soon when another line was in the way.
    pub(super) fn idle(&mut self, locale: &str, now: f32, emitter: &mut Emitter<'_, '_>) {
        if now < self.next_idle_at {
            return;
        }
        self.next_idle_at = if self.say("idle", locale, now, emitter) {
            now + IDLE_BARK_MIN_S + emitter.variation.unit() * IDLE_BARK_SPAN_S
        } else {
            now + 6.0
        };
    }
}
