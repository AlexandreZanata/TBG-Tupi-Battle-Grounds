//! Semantic validation of gameplay bounds, references, and portal geometry.

mod entity;
mod map;
mod region;

use std::collections::BTreeSet;

use super::definition::{
    AttackDefinition, CreatureDefinition, MountDefinition, RegionDefinition, RegionSource,
    RewardDefinition,
};
use super::validate_fauna::validate_fauna;
use super::{CatalogError, CatalogErrorClass as Error};

use entity::{
    validate_attack, validate_creature_tuning, validate_evolution, validate_mount, validate_reward,
    validate_rider, validate_stable_mounts, validate_weapons,
};
use region::{
    creature_area, validate_creature_habitat, validate_passage_destinations, validate_region,
    validate_water,
};

pub(super) fn validate_definitions(
    regions: Vec<RegionSource>,
    mount: &MountDefinition,
    creature: &CreatureDefinition,
    attack: &AttackDefinition,
    reward: &RewardDefinition,
) -> Result<Vec<RegionDefinition>, CatalogError> {
    validate_mount(mount, attack)?;
    validate_attack(attack)?;
    validate_reward(reward)?;
    validate_creature_tuning(creature, attack, reward)?;
    validate_evolution(mount)?;
    validate_rider(mount)?;
    validate_weapons(mount)?;
    validate_stable_mounts(mount)?;
    // Pads and passages must admit the largest Evolution form or stable mount.
    let largest_extent = mount
        .evolution
        .iter()
        .map(|stage| stage.footprint_half_extent_cm)
        .chain(
            mount
                .stable_mounts
                .iter()
                .map(|stable| stable.footprint_half_extent_cm),
        )
        .fold(mount.footprint_half_extent_cm, i32::max);

    let regions: Vec<_> = regions
        .into_iter()
        .map(|region| validate_region(region, largest_extent))
        .collect::<Result<_, _>>()?;
    for region in &regions {
        validate_passage_destinations(region, &regions)?;
    }
    validate_creature_habitat(creature, attack, &regions)?;
    let mut keys = BTreeSet::from([creature.key(), mount.key()]);
    for stage in &mount.evolution {
        if !keys.insert(stage.key()) {
            return Err(invalid(
                Error::DuplicateDefinition,
                stage.key(),
                "evolution.id",
            ));
        }
    }
    for stable in &mount.stable_mounts {
        if !keys.insert(stable.key()) {
            return Err(invalid(
                Error::DuplicateDefinition,
                stable.key(),
                "stable_mounts.id",
            ));
        }
    }
    for region in &regions {
        let occupied: Vec<_> = creature_area(creature, region).into_iter().collect();
        for key in validate_fauna(region, attack.tuning.range_cm, &occupied)? {
            if !keys.insert(key) {
                return Err(invalid(Error::DuplicateDefinition, key, "species.id"));
            }
        }
        validate_water(region)?;
    }
    Ok(regions)
}

pub(super) fn invalid(class: Error, key: &str, field: &'static str) -> CatalogError {
    CatalogError::for_definition(class, field, key)
}

pub(super) fn tuning(key: &str, field: &'static str, valid: bool) -> Result<(), CatalogError> {
    if valid {
        Ok(())
    } else {
        Err(invalid(Error::InvalidTuning, key, field))
    }
}
