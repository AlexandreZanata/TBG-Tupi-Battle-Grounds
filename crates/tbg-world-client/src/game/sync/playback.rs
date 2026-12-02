//! A continuous delayed playback clock for authoritative remote snapshot histories.

use std::time::Duration;

use super::types::{INTERPOLATION_DELAY, VIEW_STALE};

#[derive(Clone, Copy)]
pub(super) struct PlaybackClock {
    pub latest_ms: u128,
    pub received: Duration,
    playback_at_receipt: f64,
    rate: f64,
}

impl PlaybackClock {
    pub fn observe(previous: Option<Self>, latest_ms: u128, received: Duration) -> Self {
        let target = latest_ms as f64 - INTERPOLATION_DELAY.as_secs_f64() * 1000.0;
        // Correct the clock's rate at arrival, never its already-presented position.
        // A clumped packet resumes from the held endpoint instead of skipping a step.
        let playback_at_receipt = previous.map_or(target, |clock| {
            let held = clock.playback_ms(received);
            if latest_ms.saturating_sub(clock.latest_ms) > VIEW_STALE.as_millis() {
                // A fresh view after a suspended tab starts a new trajectory.
                (latest_ms as f64).max(held)
            } else {
                held
            }
        });
        let rate = (1.0 + (target - playback_at_receipt) / 500.0).clamp(0.85, 1.15);
        Self {
            latest_ms,
            received,
            playback_at_receipt,
            rate,
        }
    }

    fn cursor(self, now: Duration) -> f64 {
        self.playback_at_receipt
            + now.saturating_sub(self.received).as_secs_f64() * 1000.0 * self.rate
    }

    pub fn playback_ms(self, now: Duration) -> f64 {
        self.cursor(now).min(self.latest_ms as f64)
    }

    pub fn velocity_scale(self) -> f32 {
        self.rate as f32
    }

    pub fn estimated_server_ms(self, now: Duration) -> f64 {
        self.latest_ms as f64 + now.saturating_sub(self.received).as_secs_f64() * 1000.0
    }

    pub fn starved(self, now: Duration) -> bool {
        self.cursor(now) > self.latest_ms as f64
    }
}
