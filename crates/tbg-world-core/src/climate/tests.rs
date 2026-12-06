//! Clock, climate derivation, and weather contracts for Living Skies.

use super::*;
use crate::content::Catalog;

const REAL_DAY_MS: u64 = 5_400_000;
const EPOCH_MS: i64 = 1_800_000_000_000;

#[test]
fn c004_clock_projects_downtime_directly_from_persisted_inputs() {
    let phase = 8 * 3_600_000;
    let original = ClockAnchor::new(EPOCH_MS, phase, REAL_DAY_MS).unwrap();
    let resumed = ClockAnchor::new(
        original.epoch_utc_ms(),
        original.phase_virtual_ms(),
        original.day_duration_ms(),
    )
    .unwrap();
    let now = EPOCH_MS + (REAL_DAY_MS * 16 + 675_000) as i64;
    assert_eq!(resumed.virtual_at(now), original.virtual_at(now));
    assert_eq!(
        WorldTime::at(resumed.virtual_at(now)),
        WorldTime {
            day: 16,
            ms_of_day: 39_600_000
        }
    );
}

#[test]
fn c004_speed_changes_preserve_absolute_time_across_midnight() {
    let original = ClockAnchor::new(EPOCH_MS, VIRTUAL_DAY_MS - 176, REAL_DAY_MS).unwrap();
    let cutover = EPOCH_MS + 10;
    let reanchored = original.reanchor(cutover, REAL_DAY_MS / 2).unwrap();
    assert_eq!(original.virtual_at(cutover), reanchored.virtual_at(cutover));
    assert_eq!(
        WorldTime::at(reanchored.virtual_at(cutover + 1)),
        WorldTime {
            day: 1,
            ms_of_day: 16
        }
    );
    assert_eq!(
        reanchored.virtual_at(cutover - 1),
        reanchored.phase_virtual_ms()
    );
    assert!(reanchored.reanchor(cutover - 1, REAL_DAY_MS).is_none());
    assert!(ClockAnchor::new(EPOCH_MS, 0, MIN_DAY_DURATION_MS - 1).is_none());
    assert_eq!(
        ClockAnchor::new(i64::MIN, u64::MAX - 1, MIN_DAY_DURATION_MS)
            .unwrap()
            .virtual_at(i64::MAX),
        u64::MAX
    );
}

#[test]
fn c004_climate_domains_are_stable_and_do_not_advance_simulation_rng() {
    let seed = 73;
    let domains = [
        ClimateDomain::WorldClimate,
        ClimateDomain::RegionalClimate,
        ClimateDomain::WeatherFronts,
        ClimateDomain::CelestialCycle,
        ClimateDomain::Lightning,
        ClimateDomain::AmbientLife,
    ];
    assert_eq!(
        domains.map(|domain| derive_seed(seed, domain, 4)),
        [
            0x3d3e_6dd4_ad8e_70d6,
            0x6e31_d9ea_601a_f5c9,
            0x3c2b_ef0e_1aeb_1991,
            0xf692_f300_7d1d_0c1c,
            0x01fd_8841_685b_7911,
            0x49d9_16d6_f61d_27b8,
        ]
    );
    assert_ne!(
        derive_seed(seed, ClimateDomain::RegionalClimate, 4),
        derive_seed(seed, ClimateDomain::RegionalClimate, 5)
    );
    let mut gameplay = crate::SimulationRng::new(10);
    let expected = crate::SimulationRng::new(10).next_u64();
    let catalog = Catalog::shipped().unwrap();
    let climate = catalog.climate().unwrap();
    let sample = climate
        .sample(seed, "river-basin", u64::MAX, u64::MAX)
        .unwrap();
    assert_eq!(
        sample,
        climate
            .sample(seed, "river-basin", u64::MAX, u64::MAX)
            .unwrap()
    );
    assert_eq!(gameplay.next_u64(), expected);
}

#[test]
fn c004_fronts_are_spatially_and_temporally_continuous() {
    let catalog = Catalog::shipped().unwrap();
    let climate = catalog.climate().unwrap();
    let seed = derive_seed(73, ClimateDomain::WeatherFronts, 0);
    for window in 1..20 {
        let boundary = window * climate.window_ms;
        let after = climate.front(seed, [1024, -1024], boundary);
        let before = climate.front(seed, [1024, -1024], boundary - 1);
        let neighbor = climate.front(seed, [1023, -1024], boundary);
        let seam_x = 1024 + window as i32 * climate.front_step[0];
        let seam = climate.front(seed, [seam_x, -1024], boundary);
        let seam_neighbor = climate.front(seed, [seam_x - 1, -1024], boundary);
        assert!((after - before).abs() <= 2);
        // Cubic easing peaks at slope 1.5 over a 1024-unit cell, with 2× gain.
        assert!((after - neighbor).abs() <= 3);
        assert!((seam - seam_neighbor).abs() <= 1);
    }
}

#[test]
fn c004_weather_bounds_and_regional_differences_hold_at_arbitrary_times() {
    let catalog = Catalog::shipped().unwrap();
    let climate = catalog.climate().unwrap();
    let mut observed = [false; 3];
    for sample in 0..480 {
        let elapsed = sample * 300_000;
        let virtual_ms = sample * 900_000;
        for region in catalog.ordered_regions() {
            let state = climate
                .sample(73, region.key(), elapsed, virtual_ms)
                .unwrap();
            assert!(state.valid());
            observed[0] |= state.precipitation_permille >= 700;
            observed[1] |= state.storm_permille >= 550;
            observed[2] |=
                state.precipitation_permille < 70 && state.surface_wetness_permille >= 410;
        }
    }
    assert_eq!(observed, [true; 3]);
    for time in [0, 10_000, 60_000, u64::MAX] {
        let city = climate.sample(73, "capital", time, time).unwrap();
        let basin = climate.sample(73, "river-basin", time, time).unwrap();
        assert_ne!(city, basin);
    }
    assert_eq!(climate.sample(73, "unknown-region", 0, 0), None);
}

#[test]
fn wind_interpolation_crosses_the_zero_bearing_in_the_short_direction() {
    let start = WeatherState {
        wind_direction_turns: 0_u16.wrapping_sub(1000),
        ..WeatherState::default()
    };
    let end = WeatherState {
        wind_direction_turns: 1000,
        ..WeatherState::default()
    };
    assert_eq!(start.interpolate(end, 500).wind_direction_turns, 0);
    assert_eq!(end.interpolate(start, 500).wind_direction_turns, 0);
    assert_eq!(start.interpolate(end, 0), start);
    assert_eq!(start.interpolate(end, 1000), end);
}

#[test]
fn clock_phases_and_circadian_signals_wrap_continuously() {
    let midnight = WorldTime::at(VIRTUAL_DAY_MS);
    let preceding = WorldTime::at(VIRTUAL_DAY_MS - 1);
    assert_eq!(midnight.solar_phase(), 0);
    assert_eq!(preceding.solar_phase(), u16::MAX);
    assert_eq!(midnight.circadian(), preceding.circadian());
    assert_eq!(WorldTime::at(4 * VIRTUAL_DAY_MS).lunar_phase(8), 32768);
    assert_eq!(WorldTime::at(8 * VIRTUAL_DAY_MS).lunar_phase(8), 0);
    assert_eq!(
        WorldTime::at(VIRTUAL_DAY_MS / 2)
            .circadian()
            .daylight_permille,
        1000
    );
}
