//! Semantic validation of gameplay bounds, references, and portal geometry.

mod arena;
mod entity;
mod map;
mod region;

use std::collections::BTreeSet;

use super::definition::{
    AttackDefinition, CreatureDefinition, MountDefinition, RegionDefinition, RegionSource,
    RewardDefinition, bind_explorer_roads,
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
    mount.customization().validate(mount)?;
    // Pads and passages must admit the largest Evolution form or stable mount.
    let largest_extent = mount
        .evolution
        .iter()
        .map(|stage| stage.footprint_half_extent_cm)
        .chain(mount.stable_mounts.iter().flat_map(|stable| {
            std::iter::once(stable.footprint_half_extent_cm).chain(
                stable
                    .evolution
                    .iter()
                    .map(|stage| stage.footprint_half_extent_cm),
            )
        }))
        .fold(mount.footprint_half_extent_cm, i32::max);

    let mut regions: Vec<_> = regions
        .into_iter()
        .map(|region| validate_region(region, largest_extent))
        .collect::<Result<_, _>>()?;
    // Preserve the two historical identities. Authored slots stay stable as new keys are added.
    let slot = |r: &RegionDefinition| match r.key() {
        "capital" => Some(1),
        "outer-forest" => Some(2),
        _ => r.source.online_id,
    };
    regions.sort_by_key(|r| slot(r).unwrap_or(u64::MAX));
    for (index, region) in regions.iter().enumerate() {
        let expected = index as u64 + 1;
        if slot(region).is_some_and(|id| id != expected)
            || region.source.online_id.is_some_and(|id| id != expected)
        {
            return Err(invalid(Error::InvalidTopology, region.key(), "online_id"));
        }
        validate_passage_destinations(region, &regions)?;
    }
    bind_explorer_roads(
        &mut regions,
        largest_extent,
        mount.footprint_half_extent_cm(),
    );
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
        let line = std::iter::once(stable.key()).chain(stable.evolution.iter().map(|s| s.key()));
        for key in line {
            if !keys.insert(key) {
                return Err(invalid(Error::DuplicateDefinition, key, "stable_mounts.id"));
            }
        }
    }
    for region in &regions {
        let occupied: Vec<_> = creature_area(creature, region).into_iter().collect();
        let mut region_species = BTreeSet::new();
        for key in validate_fauna(region, attack.tuning.range_cm, &occupied)? {
            // A species key must be unique within its region and cannot shadow a mount/rider/starter key.
            // Sharing an authored species across regions (with per-territory level scaling) is allowed (ADR-0065).
            if keys.contains(key) || !region_species.insert(key) {
                return Err(invalid(Error::DuplicateDefinition, key, "species.id"));
            }
        }
        validate_water(region)?;
        let supported = |family: super::ExhibitFamily| {
            family.matches_mount_key(mount.key())
                || mount
                    .stable_mounts
                    .iter()
                    .any(|stable| family.matches_mount_key(stable.key()))
        };
        super::validate_ranch::validate(region, &supported)?;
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
