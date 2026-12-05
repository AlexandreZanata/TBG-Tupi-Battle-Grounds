//! Range and reference checks for the genetics and onboarding catalogs (ADR-0035).

use std::collections::BTreeSet;

use super::definition::{MountDefinition, RegionDefinition};
use super::genetics::{GeneticsDefinition, MAX_PROFILES, MAX_WILDLIFE, OnboardingDefinition};
use super::{CatalogError, CatalogErrorClass as Error};
use crate::genetics::{BPS, GENERATION_VERSION, GrowthCurve};

/// No gene may scale a base stat below half or above double.
const GENE_FLOOR_BPS: u16 = 5_000;
const GENE_CEILING_BPS: u16 = 20_000;
/// A wild level range stays readable on the target frame.
const MAX_WILD_LEVEL: u16 = 999;

fn invalid(field: &'static str, key: &str) -> CatalogError {
    CatalogError::for_definition(Error::InvalidTuning, field, key)
}

fn validate_curve(key: &str, curve: &GrowthCurve) -> Result<(), CatalogError> {
    let per = curve.base_bps_per_level;
    let sane = [per.hp, per.damage, per.defense, per.speed]
        .iter()
        .all(|bps| u32::from(*bps) <= BPS)
        && curve.gene_growth.is_valid(0, GENE_CEILING_BPS)
        && curve
            .rarity_bonus_bps_per_level
            .windows(2)
            .all(|pair| pair[0] <= pair[1])
        && curve
            .rarity_bonus_bps_per_level
            .iter()
            .all(|bps| u32::from(*bps) <= BPS)
        && (BPS / 10..=BPS).contains(&curve.min_multiplier_bps)
        && curve.max_multiplier_bps.is_none_or(|cap| cap >= BPS)
        && (BPS..=2 * BPS).contains(&curve.speed_max_multiplier_bps);
    if sane {
        Ok(())
    } else {
        Err(invalid("curves", key))
    }
}

fn validate_tables(genetics: &GeneticsDefinition) -> Result<(), CatalogError> {
    let key = &genetics.id;
    if genetics.generation_version != GENERATION_VERSION {
        return Err(invalid("generation_version", key));
    }
    if !genetics.rarity.is_valid() {
        return Err(invalid("rarity", key));
    }
    if genetics.profiles.is_empty()
        || genetics.profiles.len() > MAX_PROFILES
        || genetics.curves.is_empty()
        || genetics.curves.len() > MAX_PROFILES
    {
        return Err(invalid("profiles", key));
    }
    for (name, profile) in &genetics.profiles {
        let ranges = [
            profile.vitality,
            profile.strength,
            profile.resistance,
            profile.agility,
        ];
        if !ranges
            .iter()
            .all(|range| range.is_valid(GENE_FLOOR_BPS, GENE_CEILING_BPS))
        {
            return Err(invalid("profiles", name));
        }
        // Speed varies conservatively: agility moves a step by at most ±10%.
        if !profile.agility.is_valid(9_000, 11_000) {
            return Err(invalid("profiles.agility", name));
        }
    }
    for (name, curve) in &genetics.curves {
        validate_curve(name, curve)?;
    }
    let rewards = genetics.rewards;
    if rewards.experience_max_multiplier_bps < BPS
        || rewards.drop_chance_max_multiplier_bps < BPS
        || rewards.drop_chance_ceiling_percent > 100
    {
        return Err(invalid("rewards", key));
    }
    let mounts = &genetics.mounts;
    if genetics.mount_profile().is_none()
        || genetics.mount_curve().is_none()
        || !mounts.ladder.is_valid()
        || u32::from(mounts.defense) > crate::genetics::MAX_DEFENSE
    {
        return Err(invalid("mounts", key));
    }
    Ok(())
}

/// Every wild species and Alpha has a level range inside the cap, and every override names a
/// real territory resident.
fn validate_wildlife(
    genetics: &GeneticsDefinition,
    regions: &[RegionDefinition],
) -> Result<(), CatalogError> {
    let species: BTreeSet<&str> = regions
        .iter()
        .flat_map(|region| region.species())
        .flat_map(|species| std::iter::once(species).chain(species.elite()))
        .map(|form| form.key())
        .collect();
    if genetics.wildlife.len() > MAX_WILDLIFE
        || genetics
            .wildlife
            .keys()
            .any(|key| !species.contains(key.as_str()))
    {
        return Err(invalid("wildlife", &genetics.id));
    }
    for key in &species {
        let Some(generation) = genetics.wildlife.get(*key) else {
            return Err(CatalogError::for_definition(
                Error::InvalidReference,
                "wildlife",
                key,
            ));
        };
        let bounded = generation.levels.is_valid()
            && generation
                .levels
                .bounds()
                .is_some_and(|(_, high)| high <= MAX_WILD_LEVEL)
            && (1..=MAX_WILD_LEVEL).contains(&generation.reference_level)
            && u32::from(generation.defense) <= crate::genetics::MAX_DEFENSE
            && genetics.profiles.contains_key(&generation.profile)
            && genetics.curves.contains_key(&generation.curve);
        if !bounded {
            return Err(invalid("wildlife", key));
        }
    }
    for (territory, overrides) in &genetics.territories {
        let residents: Option<BTreeSet<&str>> = regions
            .iter()
            .flat_map(|region| region.territories())
            .find(|candidate| candidate.key() == territory)
            .map(|found| found.residents().iter().map(|r| r.species_key()).collect());
        let Some(residents) = residents else {
            return Err(CatalogError::for_definition(
                Error::InvalidReference,
                "territories",
                territory,
            ));
        };
        for (species_key, levels) in overrides {
            let fits = levels.is_valid()
                && levels
                    .bounds()
                    .is_some_and(|(_, high)| high <= MAX_WILD_LEVEL);
            if !residents.contains(species_key.as_str()) || !fits {
                return Err(invalid("territories", territory));
            }
        }
    }
    Ok(())
}

fn validate_onboarding(
    onboarding: &OnboardingDefinition,
    mount: &MountDefinition,
) -> Result<(), CatalogError> {
    let key = &onboarding.id;
    let mounts: BTreeSet<&str> = std::iter::once(mount.key())
        .chain(mount.stable_mounts().iter().map(|stable| stable.key()))
        .collect();
    let weapons: BTreeSet<&str> = mount.weapons().iter().map(|weapon| weapon.key()).collect();
    let starters_ok = onboarding.starter_mounts().count() >= 1
        && onboarding
            .starter_mounts
            .iter()
            .all(|s| mounts.contains(s.mount()) && s.saddle().is_none_or(valid_item_id))
        && onboarding.starter_weapons().count() >= 1
        && onboarding
            .starter_weapons
            .iter()
            .all(|s| weapons.contains(s.weapon()))
        && onboarding
            .starter_items
            .iter()
            .all(|item| (1..=99).contains(&item.quantity) && valid_item_id(&item.item));
    if onboarding.version == 0 || !starters_ok {
        return Err(invalid("starters", key));
    }
    Ok(())
}

/// Backend item ids are lowercase snake case.
fn valid_item_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

pub(super) fn validate_genetics(
    genetics: &GeneticsDefinition,
    onboarding: &OnboardingDefinition,
    mount: &MountDefinition,
    regions: &[RegionDefinition],
) -> Result<(), CatalogError> {
    validate_tables(genetics)?;
    validate_wildlife(genetics, regions)?;
    validate_onboarding(onboarding, mount)
}
