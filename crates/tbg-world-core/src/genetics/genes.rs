//! The four immutable genes of one creature, their quality and the rarity it implies.

use serde::{Deserialize, Serialize};

/// The highest value a single gene can hold.
pub const GENE_MAX: u8 = 100;

/// Basis points in one whole (100%).
pub const BPS: u32 = 10_000;

/// Genes are fixed at birth and never change, through evolution, coats or ownership.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatureGenetics {
    pub vitality: u8,
    pub strength: u8,
    pub resistance: u8,
    pub agility: u8,
}

impl CreatureGenetics {
    /// Every gene must lie in `0..=GENE_MAX`.
    pub fn new(vitality: u8, strength: u8, resistance: u8, agility: u8) -> Option<Self> {
        let genes = Self {
            vitality,
            strength,
            resistance,
            agility,
        };
        genes.is_valid().then_some(genes)
    }

    pub fn is_valid(self) -> bool {
        [self.vitality, self.strength, self.resistance, self.agility]
            .iter()
            .all(|gene| *gene <= GENE_MAX)
    }

    /// The mean gene in basis points of `GENE_MAX` (0..=10,000). Level, experience and
    /// equipment never enter it, so it is a permanent property of the individual.
    pub fn quality_bps(self) -> u16 {
        let sum = u32::from(self.vitality)
            + u32::from(self.strength)
            + u32::from(self.resistance)
            + u32::from(self.agility);
        // sum / 4 genes / 100 per gene * 10,000 bps = sum * 25, exact for integer genes.
        u16::try_from(sum * 25).unwrap_or(u16::MAX)
    }
}

/// A label derived from genetic quality; it never adds stats by itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Legendary,
    Mythic,
}

impl Rarity {
    pub const ALL: [Rarity; 5] = [
        Rarity::Common,
        Rarity::Uncommon,
        Rarity::Rare,
        Rarity::Legendary,
        Rarity::Mythic,
    ];

    pub fn ordinal(self) -> u8 {
        self as u8
    }

    pub fn from_ordinal(value: u8) -> Option<Self> {
        Self::ALL.get(usize::from(value)).copied()
    }

    pub fn key(self) -> &'static str {
        match self {
            Rarity::Common => "common",
            Rarity::Uncommon => "uncommon",
            Rarity::Rare => "rare",
            Rarity::Legendary => "legendary",
            Rarity::Mythic => "mythic",
        }
    }
}

/// Lower quality bounds (inclusive, basis points) of each rarity above `Common`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RarityThresholds {
    pub uncommon_bps: u16,
    pub rare_bps: u16,
    pub legendary_bps: u16,
    pub mythic_bps: u16,
}

impl RarityThresholds {
    pub fn is_valid(self) -> bool {
        0 < self.uncommon_bps
            && self.uncommon_bps < self.rare_bps
            && self.rare_bps < self.legendary_bps
            && self.legendary_bps < self.mythic_bps
            && u32::from(self.mythic_bps) <= BPS
    }

    pub fn classify(self, quality_bps: u16) -> Rarity {
        match quality_bps {
            q if q >= self.mythic_bps => Rarity::Mythic,
            q if q >= self.legendary_bps => Rarity::Legendary,
            q if q >= self.rare_bps => Rarity::Rare,
            q if q >= self.uncommon_bps => Rarity::Uncommon,
            _ => Rarity::Common,
        }
    }
}
