//! Owner-tunable genetics (ADR-0035): profiles, growth curves, rarity, reward scaling, the
//! wildlife level ranges per species and territory, the dinosaur level ladder and the
//! onboarding starters.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::genetics::{
    GeneticsProfile, GrowthCurve, LevelDistribution, LevelLadder, RarityThresholds, RewardScaling,
};

use super::limited_vec;

pub(super) const MAX_PROFILES: usize = 8;
/// Raised from 48 by ADR-0071: the Creature Lab expansion alone adds thirty wild species.
pub(super) const MAX_WILDLIFE: usize = 96;
pub(super) const MAX_STARTERS: usize = 8;

/// How the wild individuals of one species are born.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WildlifeGeneration {
    /// The level at which the species' authored stats apply.
    pub(super) reference_level: u16,
    pub(super) levels: LevelDistribution,
    /// The species' natural armor at the reference level, before genes.
    #[serde(default)]
    pub(super) defense: u16,
    #[serde(default = "standard")]
    pub(super) profile: String,
    #[serde(default = "standard")]
    pub(super) curve: String,
}

fn standard() -> String {
    "wildlife_standard".to_owned()
}

impl WildlifeGeneration {
    pub fn reference_level(&self) -> u16 {
        self.reference_level
    }
    pub fn levels(&self) -> &LevelDistribution {
        &self.levels
    }
    pub fn defense(&self) -> u16 {
        self.defense
    }
    pub fn profile(&self) -> &str {
        &self.profile
    }
    pub fn curve(&self) -> &str {
        &self.curve
    }
}

/// The genetics, growth and level ladder of every owned dinosaur.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountGenetics {
    pub(super) profile: String,
    pub(super) curve: String,
    pub(super) ladder: LevelLadder,
    /// Natural armor of owned mounts at level 1, before genes.
    #[serde(default)]
    pub(super) defense: u16,
}

impl MountGenetics {
    pub fn ladder(&self) -> LevelLadder {
        self.ladder
    }
    pub fn defense(&self) -> u16 {
        self.defense
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneticsDefinition {
    pub(crate) schema_version: u16,
    pub(crate) id: String,
    pub(super) generation_version: u16,
    pub(super) rarity: RarityThresholds,
    pub(super) profiles: BTreeMap<String, GeneticsProfile>,
    pub(super) curves: BTreeMap<String, GrowthCurve>,
    pub(super) rewards: RewardScaling,
    pub(super) mounts: MountGenetics,
    pub(super) wildlife: BTreeMap<String, WildlifeGeneration>,
    /// Territory id → species id → a level range that replaces the species' own.
    #[serde(default)]
    pub(super) territories: BTreeMap<String, BTreeMap<String, LevelDistribution>>,
}

impl GeneticsDefinition {
    pub fn generation_version(&self) -> u16 {
        self.generation_version
    }
    pub fn rarity(&self) -> RarityThresholds {
        self.rarity
    }
    pub fn profile(&self, key: &str) -> Option<&GeneticsProfile> {
        self.profiles.get(key)
    }
    pub fn curve(&self, key: &str) -> Option<&GrowthCurve> {
        self.curves.get(key)
    }
    pub fn rewards(&self) -> &RewardScaling {
        &self.rewards
    }
    pub fn mounts(&self) -> &MountGenetics {
        &self.mounts
    }
    pub fn mount_profile(&self) -> Option<&GeneticsProfile> {
        self.profiles.get(&self.mounts.profile)
    }
    pub fn mount_curve(&self) -> Option<&GrowthCurve> {
        self.curves.get(&self.mounts.curve)
    }
    pub fn wildlife(&self, species: &str) -> Option<&WildlifeGeneration> {
        self.wildlife.get(species)
    }
    /// The territory's level range for a species, or the species' own.
    pub fn levels(&self, territory: &str, species: &str) -> Option<&LevelDistribution> {
        self.territories
            .get(territory)
            .and_then(|species_levels| species_levels.get(species))
            .or_else(|| self.wildlife.get(species).map(WildlifeGeneration::levels))
    }
}

/// One starting dinosaur offered at character creation.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StarterMount {
    pub(super) mount: String,
    pub(super) enabled: bool,
    /// The backend saddle installed on this species at birth (ADR-0049).
    #[serde(default)]
    pub(super) saddle: Option<String>,
}

impl StarterMount {
    pub fn mount(&self) -> &str {
        &self.mount
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn saddle(&self) -> Option<&str> {
        self.saddle.as_deref()
    }
}

/// One starting weapon offered at character creation.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StarterWeapon {
    pub(super) weapon: String,
    pub(super) enabled: bool,
}

impl StarterWeapon {
    pub fn weapon(&self) -> &str {
        &self.weapon
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
}

/// Items every new explorer receives once (a saddle, a bag).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StarterItem {
    pub(super) item: String,
    pub(super) quantity: u16,
}

impl StarterItem {
    pub fn item(&self) -> &str {
        &self.item
    }
    pub fn quantity(&self) -> u16 {
        self.quantity
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnboardingDefinition {
    pub(crate) schema_version: u16,
    pub(crate) id: String,
    /// Stored with every completed onboarding as its receipt version.
    pub(super) version: u16,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_STARTERS>")]
    pub(super) starter_mounts: Vec<StarterMount>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_STARTERS>")]
    pub(super) starter_weapons: Vec<StarterWeapon>,
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_STARTERS>")]
    pub(super) starter_items: Vec<StarterItem>,
}

impl OnboardingDefinition {
    pub fn version(&self) -> u16 {
        self.version
    }
    pub fn starter_mounts(&self) -> impl Iterator<Item = &StarterMount> {
        self.starter_mounts.iter().filter(|starter| starter.enabled)
    }
    pub fn starter_weapons(&self) -> impl Iterator<Item = &StarterWeapon> {
        self.starter_weapons
            .iter()
            .filter(|starter| starter.enabled)
    }
    pub fn starter_items(&self) -> &[StarterItem] {
        &self.starter_items
    }
}
