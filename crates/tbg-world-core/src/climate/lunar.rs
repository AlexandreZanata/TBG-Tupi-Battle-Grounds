//! Quantized lunar phases on the persistent world clock and authored light tuning.

use serde::Deserialize;

use crate::WorldId;

use super::{ClimateDomain, VIRTUAL_DAY_MS, WorldTime, derive_seed};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LunarTuning {
    pub orbit_inclination_millidegrees: i16,
    pub max_illuminance_lux: u16,
    pub shadow_min_illuminance_lux: u16,
}

impl Default for LunarTuning {
    fn default() -> Self {
        Self {
            orbit_inclination_millidegrees: 5_000,
            max_illuminance_lux: 780,
            shadow_min_illuminance_lux: 140,
        }
    }
}

impl LunarTuning {
    pub(super) fn valid(self) -> bool {
        (-30_000..=30_000).contains(&self.orbit_inclination_millidegrees)
            && (1..=3_000).contains(&self.max_illuminance_lux)
            && (1..=self.max_illuminance_lux).contains(&self.shadow_min_illuminance_lux)
    }
}

/// The eight reference points used by calendar displays. Lighting uses the full phase.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LunarPhase {
    New,
    WaxingCrescent,
    FirstQuarter,
    WaxingGibbous,
    Full,
    WaningGibbous,
    LastQuarter,
    WaningCrescent,
}

impl LunarPhase {
    pub fn from_turns(turns: u16) -> Self {
        const REFERENCES: [LunarPhase; 8] = [
            LunarPhase::New,
            LunarPhase::WaxingCrescent,
            LunarPhase::FirstQuarter,
            LunarPhase::WaxingGibbous,
            LunarPhase::Full,
            LunarPhase::WaningGibbous,
            LunarPhase::LastQuarter,
            LunarPhase::WaningCrescent,
        ];
        let octant = usize::from(turns.wrapping_add(4_096) / 8_192);
        REFERENCES[octant]
    }
}

impl WorldTime {
    /// Fixed-point full turns with the unshifted calendar starting at new moon.
    pub fn lunar_phase(self, cycle_days: u8) -> u16 {
        self.lunar_phase_with_offset(cycle_days, 0)
    }

    /// Apply the public world offset to the absolute calendar in constant time.
    pub fn lunar_phase_with_offset(self, cycle_days: u8, offset_turns: u16) -> u16 {
        let days = u64::from(cycle_days.max(1));
        let elapsed = (self.day % days) * VIRTUAL_DAY_MS + u64::from(self.ms_of_day);
        let turns = (elapsed * 65_536 / (days * VIRTUAL_DAY_MS)) as u16;
        turns.wrapping_add(offset_turns)
    }
}

/// The published calendar origin is a projection of the durable private celestial stream.
/// Keep the v1 projection stable across climate configuration changes and server restarts.
pub fn lunar_phase_offset_turns(seed: u64, world: WorldId) -> u16 {
    (derive_seed(seed, ClimateDomain::CelestialCycle, world.get()) >> 48) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c029_lunar_orbit_uses_one_periodic_absolute_calendar() {
        use LunarPhase::*;
        let offset = 14_307;
        let period = 8 * VIRTUAL_DAY_MS;
        let phase = |at: u64| WorldTime::at(at).lunar_phase_with_offset(8, offset);

        assert_eq!(phase(0), offset);
        assert_eq!(phase(period), offset);
        assert_eq!(phase(9 * VIRTUAL_DAY_MS), phase(VIRTUAL_DAY_MS));
        assert_eq!(phase(4 * VIRTUAL_DAY_MS), offset.wrapping_add(32_768));
        assert_eq!(
            phase(5 * VIRTUAL_DAY_MS).wrapping_sub(phase(5 * VIRTUAL_DAY_MS - 1)),
            1
        );
        assert_eq!(phase(period / 2).wrapping_sub(phase(period / 2 - 1)), 1);
        for (day, reference) in [
            New,
            WaxingCrescent,
            FirstQuarter,
            WaxingGibbous,
            Full,
            WaningGibbous,
            LastQuarter,
            WaningCrescent,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                LunarPhase::from_turns(WorldTime::at(day as u64 * VIRTUAL_DAY_MS).lunar_phase(8)),
                reference
            );
        }
        assert_eq!(LunarPhase::from_turns(u16::MAX), New);
    }

    #[test]
    fn c029_lunar_offset_is_stable_and_world_scoped() {
        let first = WorldId::new(1).unwrap();
        let second = WorldId::new(2).unwrap();
        assert_eq!(lunar_phase_offset_turns(0xdeca_fbad, first), 0x147a);
        assert_ne!(
            lunar_phase_offset_turns(0xdeca_fbad, second),
            lunar_phase_offset_turns(0xdeca_fbad, first)
        );
        assert_ne!(
            lunar_phase_offset_turns(0xdeca_fbae, first),
            lunar_phase_offset_turns(0xdeca_fbad, first)
        );
    }
}
