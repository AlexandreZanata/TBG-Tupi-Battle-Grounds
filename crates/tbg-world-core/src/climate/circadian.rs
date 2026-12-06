//! Continuous time-of-day signals for environmental presentation and fauna.

use super::{WorldTime, smooth_weight};

const HOUR_MS: u64 = 3_600_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CircadianState {
    pub daylight_permille: u16,
    pub nocturnal_permille: u16,
    pub twilight_permille: u16,
}

impl WorldTime {
    pub fn circadian(self) -> CircadianState {
        let phase = u64::from(self.ms_of_day);
        let sunrise = smooth_weight(phase.saturating_sub(5 * HOUR_MS), 3 * HOUR_MS);
        let sunset = smooth_weight(phase.saturating_sub(17 * HOUR_MS), 3 * HOUR_MS);
        let daylight = sunrise.saturating_sub(sunset);
        CircadianState {
            daylight_permille: daylight,
            nocturnal_permille: 1000 - daylight,
            twilight_permille: 2 * daylight.min(1000 - daylight),
        }
    }

    pub(super) fn morning_mist(self) -> u16 {
        let distance = u64::from(self.ms_of_day).abs_diff(5 * HOUR_MS);
        1000 - smooth_weight(distance, 3 * HOUR_MS)
    }
}
