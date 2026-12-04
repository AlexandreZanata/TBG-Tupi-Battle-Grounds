//! Constant-time projection from a durable UTC anchor to virtual world time.

pub const VIRTUAL_DAY_MS: u64 = 86_400_000;
pub const MIN_DAY_DURATION_MS: u64 = 60_000;
pub const MAX_DAY_DURATION_MS: u64 = 604_800_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClockAnchor {
    epoch_utc_ms: i64,
    phase_virtual_ms: u64,
    day_duration_ms: u64,
}

impl ClockAnchor {
    pub fn new(epoch_utc_ms: i64, phase_virtual_ms: u64, day_duration_ms: u64) -> Option<Self> {
        (MIN_DAY_DURATION_MS..=MAX_DAY_DURATION_MS)
            .contains(&day_duration_ms)
            .then_some(Self {
                epoch_utc_ms,
                phase_virtual_ms,
                day_duration_ms,
            })
    }

    pub fn epoch_utc_ms(self) -> i64 {
        self.epoch_utc_ms
    }

    pub fn phase_virtual_ms(self) -> u64 {
        self.phase_virtual_ms
    }

    pub fn day_duration_ms(self) -> u64 {
        self.day_duration_ms
    }

    /// A UTC rollback before the stored anchor preserves the anchored phase.
    pub fn virtual_at(self, utc_ms: i64) -> u64 {
        let elapsed = u128::from(utc_ms.max(self.epoch_utc_ms).abs_diff(self.epoch_utc_ms));
        let advance = elapsed * u128::from(VIRTUAL_DAY_MS) / u128::from(self.day_duration_ms);
        self.phase_virtual_ms
            .saturating_add(u64::try_from(advance).unwrap_or(u64::MAX))
    }

    /// Change clock speed without altering the absolute time or day at the cutover.
    pub fn reanchor(self, utc_ms: i64, new_day_duration_ms: u64) -> Option<Self> {
        if utc_ms < self.epoch_utc_ms {
            return None;
        }
        Self::new(utc_ms, self.virtual_at(utc_ms), new_day_duration_ms)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorldTime {
    pub day: u64,
    pub ms_of_day: u32,
}

impl WorldTime {
    pub fn at(virtual_ms: u64) -> Self {
        Self {
            day: virtual_ms / VIRTUAL_DAY_MS,
            ms_of_day: (virtual_ms % VIRTUAL_DAY_MS) as u32,
        }
    }

    /// Fixed-point full turns. Solar noon is 32,768 and midnight is zero.
    pub fn solar_phase(self) -> u16 {
        (u64::from(self.ms_of_day) * 65_536 / VIRTUAL_DAY_MS) as u16
    }

    /// Phase zero is a new moon. Half a cycle is a full moon.
    pub fn lunar_phase(self, cycle_days: u8) -> u16 {
        let days = u64::from(cycle_days.max(1));
        let elapsed = (self.day % days) * VIRTUAL_DAY_MS + u64::from(self.ms_of_day);
        (elapsed * 65_536 / (days * VIRTUAL_DAY_MS)) as u16
    }
}
