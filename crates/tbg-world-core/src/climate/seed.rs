//! Stable SplitMix64 climate substreams isolated from gameplay randomness.

use crate::SimulationRng;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClimateDomain {
    WorldClimate,
    RegionalClimate,
    WeatherFronts,
    CelestialCycle,
    Lightning,
    AmbientLife,
}

/// Algorithm v1 uses explicit eight-byte tags and SplitMix64, with no process salt.
pub fn derive_seed(seed: u64, domain: ClimateDomain, scope: u64) -> u64 {
    let tag = match domain {
        ClimateDomain::WorldClimate => *b"world-v1",
        ClimateDomain::RegionalClimate => *b"regio-v1",
        ClimateDomain::WeatherFronts => *b"front-v1",
        ClimateDomain::CelestialCycle => *b"celes-v1",
        ClimateDomain::Lightning => *b"light-v1",
        ClimateDomain::AmbientLife => *b"ambie-v1",
    };
    mix(mix(seed ^ u64::from_le_bytes(tag)) ^ scope)
}

pub(super) fn mix(value: u64) -> u64 {
    SimulationRng::new(value).next_u64()
}
