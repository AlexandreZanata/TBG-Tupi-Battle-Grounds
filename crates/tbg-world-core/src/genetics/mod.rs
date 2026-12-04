//! The genetic core: individual identity data, server-seeded generation and the canonical
//! effective-stat, experience, loot and armor rules shared by every crate.

mod genes;
mod roll;
mod scale;
mod seed;

pub use genes::{BPS, CreatureGenetics, GENE_MAX, Rarity, RarityThresholds};
pub use roll::{Individual, LevelDistribution, roll_genetics, roll_individual, roll_level};
pub use scale::{
    ARMOR_CONSTANT, BaseStats, EffectiveStats, GeneRange, GeneticsProfile, Growth, GrowthCurve,
    LevelLadder, MAX_DAMAGE, MAX_DEFENSE, MAX_HP, MAX_STEP_CM, MIN_STEP_CM, PerStat, RewardScaling,
    drop_chance_percent, effective_stats, level_multiplier_bps, mitigate, scale,
};
pub use seed::{BirthSeed, Domain, GENERATION_VERSION, Stream, wildlife_key, wildlife_seed};

#[cfg(test)]
mod tests;
