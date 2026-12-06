//! Monotonic rendering estimate of the last authoritative virtual time.

use std::time::Duration;

use tbg_world_core::climate::VIRTUAL_DAY_MS;

const MIN_CORRECTION_MS: f64 = 5_000.0;

#[derive(Clone, Copy)]
pub(super) struct ClimateClock {
    received: Duration,
    server_ms: u64,
    rate: f64,
    correction_ms: f64,
    correction_period_ms: f64,
}

impl ClimateClock {
    pub(super) fn observe(
        previous: Option<Self>,
        server_ms: u64,
        day_duration_ms: u32,
        received: Duration,
    ) -> Self {
        let rate = VIRTUAL_DAY_MS as f64 / f64::from(day_duration_ms);
        let correction_ms = previous.map_or(0.0, |clock| {
            (i128::from(clock.sample(received)) - i128::from(server_ms)) as f64
        });
        // Smoothstep's peak slope is 1.5, so a period of 15 times the clock
        // error in real milliseconds keeps the correction rate within 10%.
        let correction_period_ms = (15.0 * correction_ms.abs() / rate).max(MIN_CORRECTION_MS);
        Self {
            received,
            server_ms,
            rate,
            correction_ms,
            correction_period_ms,
        }
    }

    pub(super) fn sample(self, now: Duration) -> u64 {
        let elapsed_ms = now.saturating_sub(self.received).as_secs_f64() * 1_000.0;
        let t = (elapsed_ms / self.correction_period_ms).min(1.0);
        let remaining = 1.0 - t * t * (3.0 - 2.0 * t);
        let delta_ms = (elapsed_ms * self.rate + self.correction_ms * remaining).round();
        let sample_ms = i128::from(self.server_ms).saturating_add(delta_ms as i128);
        sample_ms.clamp(0, i128::from(u64::MAX)) as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY_MS: u32 = 5_400_000;

    #[test]
    fn midnight_and_clock_correction_do_not_jump() {
        let t0 = Duration::ZERO;
        let t1 = Duration::from_secs(1);
        let clock = ClimateClock::observe(None, 86_384_000, DAY_MS, t0);
        assert_eq!(clock.sample(t1), 86_400_000);
        let corrected = ClimateClock::observe(Some(clock), 86_403_200, DAY_MS, t1);
        assert_eq!(corrected.sample(t1), clock.sample(t1));
        assert_eq!(corrected.sample(Duration::from_secs(6)), 86_483_200);
    }

    #[test]
    fn speed_change_keeps_the_current_hour_and_changes_the_rate() {
        let t1 = Duration::from_secs(1);
        let clock = ClimateClock::observe(None, 10_000, DAY_MS, Duration::ZERO);
        let slower = ClimateClock::observe(Some(clock), 26_000, DAY_MS * 2, t1);
        assert_eq!(slower.sample(t1), 26_000);
        assert_eq!(slower.sample(Duration::from_secs(2)), 34_000);
    }
}
