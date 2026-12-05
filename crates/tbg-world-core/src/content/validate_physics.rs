//! Validation of body contact profiles: coverage, bounds and size order (ADR-0044).

use std::collections::BTreeSet;

use super::definition::{CreatureDefinition, MountDefinition, RegionDefinition};
use super::physics::{BodyEntry, ContactTuning, MAX_BODY_REACH_CM, PhysicsDefinition};
use super::{CatalogError, CatalogErrorClass as Error, FARMER_IDS};

const MAX_MASS_KG: u32 = 100_000;
const MAX_RESISTANCE_PERMILLE: u16 = 950;
const MAX_PUSH_CM_PER_TICK: u16 = 40;
const RADIUS_CM: std::ops::RangeInclusive<i32> = 5..=250;
const MAX_AXIS_CM: i32 = 900;

/// Every living definition key of the catalog: the profiles must cover exactly these.
fn living_keys<'a>(
    mount: &'a MountDefinition,
    creature: &'a CreatureDefinition,
    regions: &'a [RegionDefinition],
) -> BTreeSet<&'a str> {
    let mut keys = BTreeSet::from([mount.key(), mount.rider().key(), creature.key()]);
    keys.extend(mount.evolution().iter().map(|stage| stage.key()));
    for stable in mount.stable_mounts() {
        keys.insert(stable.key());
        keys.extend(stable.evolution().iter().map(|stage| stage.key()));
    }
    for region in regions {
        for species in region.species() {
            keys.insert(species.key());
            keys.extend(species.elite().map(|elite| elite.key()));
        }
        if !region.farmers().is_empty() {
            keys.extend(FARMER_IDS);
        }
    }
    keys
}

pub(super) fn validate_physics(
    physics: &PhysicsDefinition,
    mount: &MountDefinition,
    creature: &CreatureDefinition,
    regions: &[RegionDefinition],
) -> Result<(), CatalogError> {
    validate_tuning(&physics.contact)?;
    let living = living_keys(mount, creature, regions);
    let mut seen = BTreeSet::new();
    for entry in &physics.bodies {
        if !seen.insert(entry.key.as_str()) {
            return Err(fail(Error::DuplicateDefinition, "bodies.key", &entry.key));
        }
        if !living.contains(entry.key.as_str()) {
            return Err(fail(Error::InvalidReference, "bodies.key", &entry.key));
        }
        validate_entry(entry, FARMER_IDS.contains(&entry.key.as_str()))?;
    }
    if let Some(missing) = living.iter().find(|key| !seen.contains(*key)) {
        return Err(fail(Error::InvalidReference, "bodies", missing));
    }
    validate_size_order(physics, mount, regions)
}

fn validate_tuning(tuning: &ContactTuning) -> Result<(), CatalogError> {
    let checks = [
        (
            "contact.cell_side_cm",
            (200..=400).contains(&tuning.cell_side_cm),
        ),
        ("contact.iterations", (2..=4).contains(&tuning.iterations)),
        ("contact.skin_cm", (0..=8).contains(&tuning.skin_cm)),
        (
            "contact.push_boost_max_permille",
            (1_000..=4_000).contains(&tuning.push_boost_max_permille),
        ),
        (
            "contact.parked_mobility_permille",
            tuning.parked_mobility_permille <= 1_000,
        ),
    ];
    match checks.into_iter().find(|(_, valid)| !valid) {
        Some((field, _)) => Err(CatalogError::new(Error::InvalidTuning, field)),
        None => Ok(()),
    }
}

fn validate_entry(entry: &BodyEntry, service: bool) -> Result<(), CatalogError> {
    let bounded = (1..=MAX_MASS_KG).contains(&entry.mass_kg)
        && entry.mobility_permille <= 1_000
        && entry.resistance_permille <= MAX_RESISTANCE_PERMILLE
        && entry.friction_permille <= 1_000
        && entry.max_push_cm_per_tick <= MAX_PUSH_CM_PER_TICK;
    if !bounded {
        return Err(fail(Error::InvalidTuning, "bodies.physics", &entry.key));
    }
    let shaped = !entry.body.is_empty()
        && entry.body.iter().all(|capsule| {
            RADIUS_CM.contains(&capsule.radius_cm)
                && capsule.from_cm <= capsule.to_cm
                && capsule.from_cm >= -MAX_AXIS_CM
                && capsule.to_cm <= MAX_AXIS_CM
        })
        && entry
            .profile()
            .is_some_and(|profile| profile.body.reach_cm() <= MAX_BODY_REACH_CM);
    if !shaped {
        return Err(fail(Error::InvalidGeometry, "bodies.body", &entry.key));
    }
    // Only service NPCs have an authorized area, and every one of them has it.
    let tether_ok = match entry.tether {
        Some(tether) => {
            service
                && (0..=200).contains(&tether.radius_cm)
                && (1..=20).contains(&tether.recovery_cm_per_tick)
        }
        None => !service,
    };
    if !tether_ok {
        return Err(fail(Error::InvalidTuning, "bodies.tether", &entry.key));
    }
    Ok(())
}

/// Mass follows size: each Evolution form of every line and each elite is at least as heavy
/// as before.
fn validate_size_order(
    physics: &PhysicsDefinition,
    mount: &MountDefinition,
    regions: &[RegionDefinition],
) -> Result<(), CatalogError> {
    let mass = |key: &str| physics.profile(key).map_or(0, |profile| profile.mass_kg);
    let lines = std::iter::once((mount.key(), mount.evolution())).chain(
        mount
            .stable_mounts()
            .iter()
            .map(|stable| (stable.key(), stable.evolution())),
    );
    for (base, stages) in lines {
        let mut previous = mass(base);
        for stage in stages {
            let current = mass(stage.key());
            if current < previous {
                return Err(fail(Error::InvalidTuning, "bodies.mass_kg", stage.key()));
            }
            previous = current;
        }
    }
    for species in regions.iter().flat_map(|region| region.species()) {
        if let Some(elite) = species.elite()
            && mass(elite.key()) < mass(species.key())
        {
            return Err(fail(Error::InvalidTuning, "bodies.mass_kg", elite.key()));
        }
    }
    Ok(())
}

fn fail(class: Error, field: &'static str, key: &str) -> CatalogError {
    CatalogError::for_definition(class, field, key)
}
