//! Integer stat scaling: gene ranges, gene- and rarity-driven level growth, the level
//! experience ladder, reward scaling and armor.

use serde::{Deserialize, Serialize};

use super::genes::{BPS, CreatureGenetics, GENE_MAX, Rarity};

/// A gene picks a point between two multipliers (basis points, 10,000 = 1×).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneRange {
    pub min_multiplier_bps: u16,
    pub max_multiplier_bps: u16,
}

impl GeneRange {
    pub const NEUTRAL: Self = Self {
        min_multiplier_bps: 10_000,
        max_multiplier_bps: 10_000,
    };

    pub fn is_valid(self, floor: u16, ceiling: u16) -> bool {
        floor <= self.min_multiplier_bps
            && self.min_multiplier_bps <= self.max_multiplier_bps
            && self.max_multiplier_bps <= ceiling
    }

    /// Gene 0 is the minimum, 100 the maximum; the midpoint rounds half up.
    pub fn multiplier_bps(self, gene: u8) -> u32 {
        let low = u32::from(self.min_multiplier_bps);
        let span = u32::from(self.max_multiplier_bps).saturating_sub(low);
        let gene = u32::from(gene.min(GENE_MAX));
        low + (span * gene + u32::from(GENE_MAX) / 2) / u32::from(GENE_MAX)
    }
}

/// How far each gene can move its base stat for one family of creatures.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneticsProfile {
    pub vitality: GeneRange,
    pub strength: GeneRange,
    pub resistance: GeneRange,
    pub agility: GeneRange,
}

/// Per-stat values in the fixed order hp, damage, defense, speed.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerStat {
    pub hp: u16,
    pub damage: u16,
    pub defense: u16,
    pub speed: u16,
}

/// Growth for every level above the reference level.
///
/// The per-level gain of a stat is `base × gene factor + rarity bonus`: the gene that
/// governs the stat (vitality → HP, strength → damage, resistance → defense, agility →
/// speed) scales the base growth inside `gene_growth`, and the individual's rarity adds a
/// flat bonus. Levels have no ceiling; the stats themselves stop at the hard limits below,
/// and speed also stops at `speed_max_multiplier_bps`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrowthCurve {
    pub base_bps_per_level: PerStat,
    pub gene_growth: GeneRange,
    /// Extra basis points per level for common, uncommon, rare, legendary and mythic.
    pub rarity_bonus_bps_per_level: [u16; 5],
    /// Levels below the reference shrink a stat no further than this.
    pub min_multiplier_bps: u32,
    /// An optional ceiling for HP, damage and defense growth (wildlife tables use one).
    #[serde(default)]
    pub max_multiplier_bps: Option<u32>,
    /// Speed never grows past this multiplier.
    pub speed_max_multiplier_bps: u32,
}

impl GrowthCurve {
    /// One stat's gain per level for these genes and this rarity.
    pub fn per_level_bps(&self, base_bps: u16, gene: u8, rarity: Rarity) -> u32 {
        let gene_bps = self.gene_growth.multiplier_bps(gene);
        let scaled = (u32::from(base_bps) * gene_bps + BPS / 2) / BPS;
        let bonus = self.rarity_bonus_bps_per_level[usize::from(rarity.ordinal())];
        scaled + u32::from(bonus)
    }
}

/// Linear growth from the reference level, clamped to `[floor, ceiling]`.
pub fn level_multiplier_bps(
    per_level_bps: u32,
    level: u16,
    reference: u16,
    floor: u32,
    ceiling: u32,
) -> u32 {
    let steps = i64::from(level) - i64::from(reference);
    let value = i64::from(BPS) + steps * i64::from(per_level_bps);
    let clamped = value.clamp(i64::from(floor), i64::from(ceiling.max(floor)));
    u32::try_from(clamped).unwrap_or(BPS)
}

/// `base × level × gene`, rounded half up and clamped to `[floor, ceiling]`.
pub fn scale(base: u32, level_bps: u32, gene_bps: u32, floor: u32, ceiling: u32) -> u32 {
    let product = u128::from(base) * u128::from(level_bps) * u128::from(gene_bps);
    let whole = u128::from(BPS) * u128::from(BPS);
    let rounded = (product + whole / 2) / whole;
    u32::try_from(rounded)
        .unwrap_or(u32::MAX)
        .clamp(floor, ceiling)
}

/// The stats one individual actually uses, before equipment and temporary effects.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct EffectiveStats {
    pub max_hp: u16,
    pub damage: u16,
    pub defense: u16,
    pub step_cm: i32,
    pub run_step_cm: i32,
}

/// The species (or Evolution form) values the individual starts from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BaseStats {
    pub max_hp: u16,
    pub damage: u16,
    pub defense: u16,
    pub step_cm: i32,
    pub run_step_cm: i32,
}

/// Hard limits that no level or gene may cross (protocol, movement and gameplay).
pub const MAX_HP: u32 = 10_000;
pub const MAX_DAMAGE: u32 = 1_000;
pub const MAX_DEFENSE: u32 = 300;
pub const MIN_STEP_CM: u32 = 2;
pub const MAX_STEP_CM: u32 = 100;

/// Everything the canonical function needs about one individual.
#[derive(Clone, Copy, Debug)]
pub struct Growth<'a> {
    pub level: u16,
    pub reference: u16,
    pub genetics: CreatureGenetics,
    pub rarity: Rarity,
    pub profile: &'a GeneticsProfile,
    pub curve: &'a GrowthCurve,
}

impl Growth<'_> {
    fn level_bps(&self, base_bps: u16, gene: u8, capped: bool) -> u32 {
        let per_level = self.curve.per_level_bps(base_bps, gene, self.rarity);
        let ceiling = match self.curve.max_multiplier_bps {
            Some(cap) if capped => cap,
            _ => u32::MAX,
        };
        level_multiplier_bps(
            per_level,
            self.level,
            self.reference,
            self.curve.min_multiplier_bps,
            ceiling,
        )
    }
}

/// The canonical effective-stat function shared by wildlife, mounts, server and client:
/// `base × gene multiplier × level multiplier`, each stat clamped to its hard limit.
pub fn effective_stats(base: BaseStats, growth: &Growth<'_>) -> EffectiveStats {
    let genes = growth.genetics;
    let curve = growth.curve;
    let profile = growth.profile;
    let narrow = |value: u32| u16::try_from(value).unwrap_or(u16::MAX);
    let speed_level = growth
        .level_bps(curve.base_bps_per_level.speed, genes.agility, false)
        .min(curve.speed_max_multiplier_bps.max(BPS));
    let agility = profile.agility.multiplier_bps(genes.agility);
    let step = |base_step: i32| {
        let base = u32::try_from(base_step.max(0)).unwrap_or(0);
        i32::try_from(scale(base, speed_level, agility, MIN_STEP_CM, MAX_STEP_CM))
            .unwrap_or(base_step)
    };
    let walk = step(base.step_cm);
    EffectiveStats {
        max_hp: narrow(scale(
            u32::from(base.max_hp),
            growth.level_bps(curve.base_bps_per_level.hp, genes.vitality, true),
            profile.vitality.multiplier_bps(genes.vitality),
            1,
            MAX_HP,
        )),
        damage: narrow(scale(
            u32::from(base.damage),
            growth.level_bps(curve.base_bps_per_level.damage, genes.strength, true),
            profile.strength.multiplier_bps(genes.strength),
            u32::from(base.damage > 0),
            MAX_DAMAGE,
        )),
        defense: narrow(scale(
            u32::from(base.defense),
            growth.level_bps(curve.base_bps_per_level.defense, genes.resistance, true),
            profile.resistance.multiplier_bps(genes.resistance),
            0,
            MAX_DEFENSE,
        )),
        step_cm: walk,
        run_step_cm: step(base.run_step_cm).max(walk),
    }
}

/// The experience ladder of an owned dinosaur: every level costs more than the last and
/// there is no final level. `to_next(L) = base × (1 + growth × (L − 1))`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelLadder {
    pub base_experience: u32,
    pub growth_bps_per_level: u32,
}

impl LevelLadder {
    pub fn is_valid(self) -> bool {
        self.base_experience > 0 && self.growth_bps_per_level > 0
    }

    /// Experience needed to go from `level` to `level + 1`.
    pub fn to_next(self, level: u16) -> u64 {
        let steps = u64::from(level.max(1) - 1);
        let factor = u64::from(BPS) + u64::from(self.growth_bps_per_level) * steps;
        (u64::from(self.base_experience) * factor).div_ceil(u64::from(BPS))
    }

    /// The level reached with `experience` (level 1 at zero) and the experience already
    /// earned toward the next one. Experience is a u32, so the walk is bounded.
    pub fn level_for(self, experience: u32) -> (u16, u64) {
        let mut level: u16 = 1;
        let mut left = u64::from(experience);
        while level < u16::MAX {
            let cost = self.to_next(level);
            if left < cost {
                break;
            }
            left -= cost;
            level += 1;
        }
        (level, left)
    }
}

/// Experience and loot follow the level, never the genes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardScaling {
    pub experience_bps_per_level: u16,
    pub experience_max_multiplier_bps: u32,
    pub drop_chance_bps_per_level: u16,
    pub drop_chance_max_multiplier_bps: u32,
    /// The final drop chance never exceeds this percentage.
    pub drop_chance_ceiling_percent: u8,
}

impl RewardScaling {
    pub fn experience(&self, base: u32, level: u16, reference: u16) -> u32 {
        let bps = level_multiplier_bps(
            u32::from(self.experience_bps_per_level),
            level,
            reference,
            BPS / 2,
            self.experience_max_multiplier_bps,
        );
        scale(base, bps, BPS, u32::from(base > 0), MAX_HP)
    }

    pub fn drop_multiplier_bps(&self, level: u16, reference: u16) -> u16 {
        let bps = level_multiplier_bps(
            u32::from(self.drop_chance_bps_per_level),
            level,
            reference,
            BPS / 2,
            self.drop_chance_max_multiplier_bps,
        );
        u16::try_from(bps).unwrap_or(u16::MAX)
    }
}

/// The final chance of any drop: the species chance times the level multiplier, capped.
/// A species with no chance never gains one from its level.
pub fn drop_chance_percent(base_percent: u32, multiplier_bps: u16, ceiling_percent: u8) -> u32 {
    if base_percent == 0 {
        return 0;
    }
    let scaled =
        (u64::from(base_percent) * u64::from(multiplier_bps) + u64::from(BPS) / 2) / u64::from(BPS);
    let cap = u64::from(ceiling_percent)
        .max(u64::from(base_percent))
        .min(100);
    u32::try_from(scaled.min(cap)).unwrap_or(0)
}

/// Armor removes a diminishing share of a hit: `damage × K / (K + defense)`, at least 1 HP.
/// With `MAX_DEFENSE` = 300 and K = 100 the best armor still lets a quarter through.
pub const ARMOR_CONSTANT: u32 = 100;

pub fn mitigate(damage: u16, defense: u16) -> u16 {
    if damage == 0 {
        return 0;
    }
    let defense = u32::from(defense).min(MAX_DEFENSE);
    let kept = (u32::from(damage) * ARMOR_CONSTANT + (ARMOR_CONSTANT + defense) / 2)
        / (ARMOR_CONSTANT + defense);
    u16::try_from(kept.max(1)).unwrap_or(damage)
}
