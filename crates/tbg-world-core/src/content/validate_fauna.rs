//! Semantic validation of farm species and territories (ADR-0024, ADR-0025).

use std::collections::BTreeSet;

use super::definition::{PadRole, RegionDefinition};
use super::fauna::{SpeciesDefinition, Temperament, TerritoryDefinition};
use super::geometry::Area;
use super::{CatalogError, CatalogErrorClass as Error, valid_key};

fn invalid(class: Error, key: &str, field: &'static str) -> CatalogError {
    CatalogError::for_definition(class, field, key)
}

fn tuning(key: &str, field: &'static str, valid: bool) -> Result<(), CatalogError> {
    if valid {
        Ok(())
    } else {
        Err(invalid(Error::InvalidTuning, key, field))
    }
}

/// Validate every species and territory of a region; returns the public keys.
/// `occupied` holds areas no territory may overlap (the forest creature's habitat).
pub(super) fn validate_fauna<'a>(
    region: &'a RegionDefinition,
    strike_range_cm: i32,
    occupied: &[Area],
) -> Result<Vec<&'a str>, CatalogError> {
    let mut keys = Vec::new();
    for species in region.species() {
        validate_species(species, false)?;
        keys.push(species.key());
        if let Some(elite) = species.elite() {
            validate_species(elite, true)?;
            tuning(
                elite.key(),
                "elite.footprint_half_extent_cm",
                elite.footprint_half_extent_cm >= species.footprint_half_extent_cm,
            )?;
            keys.push(elite.key());
        }
        for companion in species.companions() {
            if companion == species.key() || region.species().iter().all(|s| s.key() != companion) {
                return Err(invalid(
                    Error::InvalidReference,
                    species.key(),
                    "companions",
                ));
            }
        }
    }
    let mut habitats: Vec<(Area, &str)> = occupied.iter().map(|area| (*area, "")).collect();
    for territory in region.territories() {
        let area = validate_territory(region, territory, strike_range_cm)?;
        if habitats.iter().any(|(other, _)| other.intersects(area)) {
            return Err(invalid(Error::InvalidGeometry, territory.key(), "habitat"));
        }
        habitats.push((area, territory.key()));
    }
    Ok(keys)
}

fn validate_species(species: &SpeciesDefinition, elite: bool) -> Result<(), CatalogError> {
    let key = species.key();
    if !valid_key(key) {
        return Err(invalid(Error::InvalidKey, key, "species.id"));
    }
    tuning(key, "step_cm", (2..=100).contains(&species.step_cm))?;
    tuning(
        key,
        "run_step_cm",
        (species.step_cm..=100).contains(&species.run_step_cm),
    )?;
    tuning(
        key,
        "footprint_half_extent_cm",
        (1..=200).contains(&species.footprint_half_extent_cm),
    )?;
    tuning(
        key,
        "body_half_width_cm",
        (1..=300).contains(&species.body_half_width_cm),
    )?;
    tuning(
        key,
        "body_half_length_cm",
        (species.body_half_width_cm..=super::MAX_TORSO_HALF_LENGTH_CM)
            .contains(&species.body_half_length_cm),
    )?;
    tuning(key, "max_hp", (1..=10_000).contains(&species.max_hp))?;
    tuning(
        key,
        "experience",
        (1..=10_000).contains(&species.experience),
    )?;
    let params = species.tuning;
    for (field, value) in [
        ("tuning.graze_ticks", params.graze_ticks),
        ("tuning.wander_ticks", params.wander_ticks),
        ("tuning.corpse_ticks", params.corpse_ticks),
    ] {
        tuning(key, field, (1..=1_200).contains(&value))?;
    }
    tuning(key, "tuning.flee_ticks", params.flee_ticks <= 1_200)?;
    tuning(key, "tuning.pursue_ticks", params.pursue_ticks <= 1_200)?;
    tuning(
        key,
        "tuning.alarm_cm",
        (0..=5_000).contains(&params.alarm_cm),
    )?;
    tuning(
        key,
        "tuning.aggro_cm",
        (0..=5_000).contains(&params.aggro_cm),
    )?;
    tuning(
        key,
        "tuning.leash_margin_cm",
        (0..=3_000).contains(&params.leash_margin_cm),
    )?;
    tuning(
        key,
        "tuning.flee_distance_cm",
        (50..=3_000).contains(&params.flee_distance_cm),
    )?;
    tuning(
        key,
        "tuning.threat_memory_ticks",
        (1..=1_200).contains(&params.threat_memory_ticks),
    )?;
    tuning(
        key,
        "tuning.home_recovery_ticks",
        (1..=1_200).contains(&params.home_recovery_ticks),
    )?;
    validate_temperament(species)?;
    if let Some(attack) = species.attack {
        if let Some(contact) = attack.contact {
            let ticks = [contact.primary_ticks, contact.sweep_ticks];
            let radii = [contact.primary_radius_cm, contact.sweep_radius_cm];
            tuning(
                key,
                "attack.contact",
                ticks.iter().all(|t| (1..attack.cooldown_ticks).contains(t))
                    && radii.iter().all(|r| (100..=1_000).contains(r)),
            )?;
        }
        tuning(key, "attack.range_cm", (1..=500).contains(&attack.range_cm))?;
        tuning(
            key,
            "attack.damage_hp",
            (1..=1_000).contains(&attack.damage_hp),
        )?;
        tuning(
            key,
            "attack.cooldown_ticks",
            (1..=1_200).contains(&attack.cooldown_ticks),
        )?;
    }
    if let Some(charge) = species.charge {
        tuning(
            key,
            "charge.windup_ticks",
            (1..=200).contains(&charge.windup_ticks),
        )?;
        tuning(
            key,
            "charge.charge_ticks",
            (1..=200).contains(&charge.charge_ticks),
        )?;
        tuning(key, "charge.step_cm", (2..=100).contains(&charge.step_cm))?;
        tuning(
            key,
            "charge.damage_hp",
            (1..=1_000).contains(&charge.damage_hp),
        )?;
        tuning(
            key,
            "charge.cooldown_ticks",
            charge.cooldown_ticks >= charge.windup_ticks.saturating_add(charge.charge_ticks),
        )?;
        tuning(
            key,
            "charge.min_cm",
            charge.min_cm > 0 && charge.min_cm < charge.max_cm && charge.max_cm <= 5_000,
        )?;
    }
    if elite {
        tuning(
            key,
            "elite",
            species.elite.is_none() && species.companions.is_empty(),
        )?;
    } else if species.elite.is_some() {
        tuning(
            key,
            "elite_every_spawns",
            (1..=100).contains(&species.elite_every_spawns),
        )?;
    }
    Ok(())
}

/// Passive species flee; the others strike back, and only territorial ones charge.
fn validate_temperament(species: &SpeciesDefinition) -> Result<(), CatalogError> {
    let key = species.key();
    let params = species.tuning;
    match species.temperament {
        Temperament::Passive => tuning(
            key,
            "temperament",
            species.attack.is_none() && species.charge.is_none() && params.flee_ticks > 0,
        ),
        Temperament::Defensive => tuning(
            key,
            "temperament",
            species.attack.is_some() && species.charge.is_none() && params.pursue_ticks > 0,
        ),
        Temperament::Territorial => tuning(
            key,
            "temperament",
            species.attack.is_some() && params.pursue_ticks > 0 && params.aggro_cm > 0,
        ),
    }
}

fn validate_territory(
    region: &RegionDefinition,
    territory: &TerritoryDefinition,
    strike_range_cm: i32,
) -> Result<Area, CatalogError> {
    let key = territory.key();
    if !valid_key(key) {
        return Err(invalid(Error::InvalidKey, region.key(), "territories.id"));
    }
    let habitat_cm = territory.habitat_half_extent_cm;
    tuning(
        key,
        "habitat_half_extent_cm",
        (100..=5_000).contains(&habitat_cm),
    )?;
    tuning(
        key,
        "spread_cm",
        (1..=habitat_cm).contains(&territory.spread_cm),
    )?;
    tuning(
        key,
        "spawn_interval_ticks",
        (1..=1_200).contains(&territory.spawn_interval_ticks),
    )?;
    let residents = territory.residents();
    tuning(key, "residents", !residents.is_empty())?;
    tuning(
        key,
        "exclusive",
        !territory.exclusive || residents.len() == 1,
    )?;
    let total: u32 = residents
        .iter()
        .map(|resident| u32::from(resident.count))
        .sum();
    tuning(key, "residents.count", total <= 16)?;
    let mut seen = BTreeSet::new();
    let mut extent = 0;
    let mut reach = strike_range_cm;
    for resident in residents {
        let species = region
            .species()
            .iter()
            .find(|species| species.key() == resident.species)
            .ok_or_else(|| invalid(Error::InvalidReference, key, "residents.species"))?;
        if !seen.insert(resident.species.as_str()) {
            return Err(invalid(
                Error::DuplicateDefinition,
                key,
                "residents.species",
            ));
        }
        tuning(key, "residents.count", (1..=12).contains(&resident.count))?;
        tuning(
            key,
            "residents.respawn_ticks",
            (1..=12_000).contains(&resident.respawn_ticks),
        )?;
        for form in std::iter::once(species).chain(species.elite()) {
            extent = extent.max(form.footprint_half_extent_cm);
            reach = reach.max(form.attack.map_or(0, |attack| attack.range_cm));
            if let Some(contact) = form.attack.and_then(|a| a.contact) {
                reach = reach
                    .max(contact.primary_radius_cm)
                    .max(contact.sweep_radius_cm);
                extent = extent.max(form.body_half_length_cm);
            }
            reach = reach.max(form.charge.map_or(0, |charge| charge.max_cm));
        }
    }
    // ADR-0025: every pair of residents must name each other as companions.
    for a in residents {
        for b in residents.iter().filter(|b| b.species != a.species) {
            let friendly = region
                .species()
                .iter()
                .find(|species| species.key() == a.species)
                .is_some_and(|species| species.companions().iter().any(|c| *c == b.species));
            if !friendly {
                return Err(invalid(
                    Error::InvalidReference,
                    key,
                    "residents.companions",
                ));
            }
        }
    }
    let home = region
        .source
        .spawn_pad(&territory.home_pad)
        .filter(|pad| pad.role == PadRole::HerdHome)
        .ok_or_else(|| invalid(Error::InvalidReference, key, "home_pad"))?;
    let center = home.bounds.center();
    let habitat = Area::swept(center, center, habitat_cm);
    let movement_area = habitat.expanded(extent);
    let threat_area = habitat.expanded(reach);
    let valid = home.bounds.wide().contains(Area::swept(center, center, 1))
        && region.bounds().wide().contains(movement_area)
        && region.source.clear_of_obstacles(movement_area)
        && region
            .source
            .spawn_pads
            .iter()
            .filter(|pad| pad.role == PadRole::Arrival)
            .all(|pad| !pad.bounds.wide().intersects(threat_area))
        && region
            .passages()
            .iter()
            .all(|passage| !passage.trigger().wide().intersects(threat_area));
    if !valid {
        return Err(invalid(Error::InvalidGeometry, key, "habitat"));
    }
    Ok(movement_area)
}
