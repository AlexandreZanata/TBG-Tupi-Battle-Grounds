//! Turning a birth seed into a level and four genes, each from its own stream.

use serde::{Deserialize, Serialize};

use super::genes::{CreatureGenetics, GENE_MAX};
use super::seed::{BirthSeed, Domain, GENERATION_VERSION, Stream};

/// What a level is drawn from: every level equally likely, or explicit weights.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LevelDistribution {
    Uniform {
        minimum: u16,
        maximum: u16,
    },
    /// `(level, weight)` pairs; heavier levels are proportionally more likely.
    Weighted {
        levels: Vec<(u16, u16)>,
    },
}

impl LevelDistribution {
    pub fn bounds(&self) -> Option<(u16, u16)> {
        match self {
            Self::Uniform { minimum, maximum } => Some((*minimum, *maximum)),
            Self::Weighted { levels } => {
                let low = levels.iter().map(|(level, _)| *level).min()?;
                let high = levels.iter().map(|(level, _)| *level).max()?;
                Some((low, high))
            }
        }
    }

    pub fn is_valid(&self) -> bool {
        match self {
            Self::Uniform { minimum, maximum } => 1 <= *minimum && minimum <= maximum,
            Self::Weighted { levels } => {
                !levels.is_empty()
                    && levels.len() <= 32
                    && levels
                        .iter()
                        .all(|(level, weight)| *level >= 1 && *weight > 0)
                    && levels.windows(2).all(|pair| pair[0].0 < pair[1].0)
            }
        }
    }
}

/// The generated, immutable part of one individual. The values are stored, not re-derived,
/// so a later algorithm or catalog change never rewrites an existing animal.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Individual {
    pub version: u16,
    pub level: u16,
    pub genetics: CreatureGenetics,
}

pub fn roll_level(seed: &BirthSeed, distribution: &LevelDistribution) -> u16 {
    let mut stream = Stream::new(seed, Domain::Level);
    match distribution {
        LevelDistribution::Uniform { minimum, maximum } => {
            let draw = stream.uniform(u32::from(*minimum), u32::from(*maximum));
            u16::try_from(draw).unwrap_or(*minimum)
        }
        LevelDistribution::Weighted { levels } => {
            let total: u32 = levels.iter().map(|(_, weight)| u32::from(*weight)).sum();
            let mut ticket = stream.uniform(1, total.max(1));
            for (level, weight) in levels {
                if ticket <= u32::from(*weight) {
                    return *level;
                }
                ticket -= u32::from(*weight);
            }
            levels.first().map_or(1, |(level, _)| *level)
        }
    }
}

/// Four independent uniform genes in `0..=100`; no single rarity roll decides them.
pub fn roll_genetics(seed: &BirthSeed) -> CreatureGenetics {
    let mut stream = Stream::new(seed, Domain::Genetics);
    let mut gene = || u8::try_from(stream.uniform(0, u32::from(GENE_MAX))).unwrap_or(0);
    CreatureGenetics {
        vitality: gene(),
        strength: gene(),
        resistance: gene(),
        agility: gene(),
    }
}

pub fn roll_individual(seed: &BirthSeed, distribution: &LevelDistribution) -> Individual {
    Individual {
        version: GENERATION_VERSION,
        level: roll_level(seed, distribution),
        genetics: roll_genetics(seed),
    }
}
