//! Semantic validation of region geometry, structures, spawn pads, water, and passages.

use std::collections::BTreeSet;

use super::super::definition::{
    AttackDefinition, CreatureDefinition, PadRole, PassageDefinition, RegionDefinition,
    RegionSource, StructureKind,
};
use super::super::geometry::Area;
use super::super::{CatalogError, CatalogErrorClass as Error, valid_key};
use super::{invalid, tuning};

/// The forest creature's movement area when it lives in this region.
pub(super) fn creature_area(
    creature: &CreatureDefinition,
    region: &RegionDefinition,
) -> Option<Area> {
    (region.key() == creature.region_key()).then_some(())?;
    let center = region.spawn_pad_position(creature.home_pad_key())?;
    let habitat = Area::swept(center, center, creature.tuning.habitat_half_extent_cm);
    Some(habitat.expanded(creature.footprint_half_extent_cm()))
}

pub(super) fn validate_water(region: &RegionDefinition) -> Result<(), CatalogError> {
    let valid = region
        .water()
        .iter()
        .all(|water| water.is_ordered() && region.bounds().wide().contains(water.wide()));
    if valid {
        Ok(())
    } else {
        Err(invalid(Error::InvalidGeometry, region.key(), "water"))
    }
}

pub(super) fn validate_region(
    region: RegionSource,
    mount_extent_cm: i32,
) -> Result<RegionDefinition, CatalogError> {
    let error = |class, field| invalid(class, &region.id, field);
    if !region.bounds.is_ordered() {
        return Err(error(Error::InvalidGeometry, "bounds"));
    }
    if region
        .obstacles
        .iter()
        .any(|bounds| !bounds.is_ordered() || !region.bounds.wide().contains(bounds.wide()))
    {
        return Err(error(Error::InvalidGeometry, "obstacles"));
    }
    super::map::validate(&region)?;
    validate_spawn_pads(&region, mount_extent_cm)?;
    validate_passages(&region, mount_extent_cm)?;
    validate_structures(&region)?;
    validate_plaza_and_plots(&region)?;
    super::arena::validate(&region, mount_extent_cm)?;
    let default_pad = region
        .spawn_pad(&region.default_spawn_pad)
        .filter(|pad| pad.role == PadRole::Arrival)
        .ok_or_else(|| error(Error::InvalidReference, "default_spawn_pad"))?;
    let default_spawn_position = default_pad.bounds.center();
    let mut arrival_positions = vec![default_spawn_position];
    for pad in &region.spawn_pads {
        if pad.role == PadRole::Arrival && pad.id != region.default_spawn_pad {
            arrival_positions.push(pad.bounds.center());
        }
    }
    let region = RegionDefinition {
        source: region,
        default_spawn_position,
        arrival_positions,
        road_seams: Vec::new(),
    };
    super::super::farmers::validate(&region)?;
    super::super::settlement::validate(&region)?;
    Ok(region)
}

fn validate_structures(region: &RegionSource) -> Result<(), CatalogError> {
    let mut keys = BTreeSet::new();
    let region_area = region.bounds.wide();
    for structure in &region.structures {
        if !valid_key(&structure.id) {
            return Err(invalid(Error::InvalidKey, &region.id, "structures.id"));
        }
        if !valid_key(&structure.asset_id) {
            return Err(invalid(
                Error::InvalidKey,
                &region.id,
                "structures.asset_id",
            ));
        }
        if !keys.insert(structure.id.as_str()) {
            return Err(invalid(
                Error::DuplicateDefinition,
                &region.id,
                "structures.id",
            ));
        }
        tuning(
            &region.id,
            "structures.yaw_deg",
            (-360..=360).contains(&structure.yaw_deg),
        )?;
        tuning(
            &region.id,
            "structures.scale_pct",
            (25..=400).contains(&structure.scale_pct),
        )?;
        let point = Area::swept(structure.position(), structure.position(), 0);
        let inside_obstacle = region
            .obstacles
            .iter()
            .any(|obstacle| obstacle.wide().contains(point));
        let outside_bounds = !region_area.contains(point);
        if !inside_obstacle && !outside_bounds {
            return Err(invalid(
                Error::InvalidGeometry,
                &region.id,
                "structures.position",
            ));
        }
        // An enclosure's fence is authoritative: its footprint is exactly one obstacle.
        let enclosed = structure.kind != StructureKind::Enclosure
            || structure
                .footprint
                .is_some_and(|footprint| region.obstacles.contains(&footprint));
        if !enclosed {
            return Err(invalid(
                Error::InvalidGeometry,
                &region.id,
                "structures.enclosure",
            ));
        }
        if let Some(footprint) = structure.footprint
            && (!footprint.is_ordered() || !region_area.contains(footprint.wide()))
        {
            return Err(invalid(
                Error::InvalidGeometry,
                &region.id,
                "structures.footprint",
            ));
        }
    }
    Ok(())
}

fn validate_plaza_and_plots(region: &RegionSource) -> Result<(), CatalogError> {
    let region_area = region.bounds.wide();
    if let Some(plaza) = region.plaza {
        tuning(
            &region.id,
            "plaza.radius_cm",
            (100..=2_000).contains(&plaza.radius_cm),
        )?;
        let center = Area::swept(plaza.center(), plaza.center(), 0);
        if !region_area.contains(center) {
            return Err(invalid(Error::InvalidGeometry, &region.id, "plaza"));
        }
    }
    if region
        .expansion_plots
        .iter()
        .any(|plot| !plot.is_ordered() || !region_area.contains(plot.wide()))
    {
        return Err(invalid(
            Error::InvalidGeometry,
            &region.id,
            "expansion_plots",
        ));
    }
    Ok(())
}

fn validate_spawn_pads(region: &RegionSource, mount_extent_cm: i32) -> Result<(), CatalogError> {
    let mut keys = BTreeSet::new();
    let mut areas: Vec<Area> = Vec::with_capacity(region.spawn_pads.len());
    for pad in &region.spawn_pads {
        if !valid_key(&pad.id) {
            return Err(invalid(Error::InvalidKey, &region.id, "spawn_pads.id"));
        }
        if !keys.insert(pad.id.as_str()) {
            return Err(invalid(
                Error::DuplicateDefinition,
                &region.id,
                "spawn_pads.id",
            ));
        }
        let area = pad.bounds.wide();
        let center = pad.bounds.center();
        let occupies_pad = pad.role != PadRole::Arrival
            || area.contains(Area::swept(center, center, mount_extent_cm));
        let valid = pad.bounds.is_ordered()
            && region.bounds.wide().contains(area)
            && region.clear_of_obstacles(area)
            && occupies_pad
            && areas.iter().all(|older| !older.intersects(area));
        if !valid {
            return Err(invalid(
                Error::InvalidGeometry,
                &region.id,
                "spawn_pads.bounds",
            ));
        }
        areas.push(area);
    }
    Ok(())
}

fn validate_passages(region: &RegionSource, mount_extent_cm: i32) -> Result<(), CatalogError> {
    let mut keys = BTreeSet::new();
    let mut triggers: Vec<Area> = Vec::with_capacity(region.passages.len());
    for passage in &region.passages {
        if !valid_key(&passage.id) {
            return Err(invalid(Error::InvalidKey, &region.id, "passages.id"));
        }
        if !keys.insert(passage.id.as_str()) {
            return Err(invalid(
                Error::DuplicateDefinition,
                &region.id,
                "passages.id",
            ));
        }
        let trigger = passage.trigger.wide();
        let swept = trigger.expanded(mount_extent_cm);
        let valid = passage.trigger.is_ordered()
            && region.bounds.wide().contains(swept)
            && region.clear_of_obstacles(swept)
            && region
                .spawn_pads
                .iter()
                .all(|pad| !pad.bounds.wide().intersects(trigger))
            && triggers.iter().all(|older| !older.intersects(trigger));
        if !valid {
            return Err(invalid(
                Error::InvalidGeometry,
                &region.id,
                "passages.trigger",
            ));
        }
        triggers.push(trigger);
    }
    Ok(())
}

fn arrival_destination(
    source: &RegionDefinition,
    passage: &PassageDefinition,
    regions: &[RegionDefinition],
) -> bool {
    regions
        .iter()
        .find(|region| region.key() == passage.destination_region())
        .filter(|region| region.key() != source.key())
        .and_then(|region| region.source.spawn_pad(passage.destination_pad()))
        .is_some_and(|pad| pad.role == PadRole::Arrival)
}

pub(super) fn validate_passage_destinations(
    source: &RegionDefinition,
    regions: &[RegionDefinition],
) -> Result<(), CatalogError> {
    // Two regions require an outgoing passage to the other at both ends.
    if source.passages().is_empty() {
        return Err(invalid(Error::InvalidTopology, source.key(), "passages"));
    }
    if source
        .passages()
        .iter()
        .any(|passage| !arrival_destination(source, passage, regions))
    {
        return Err(invalid(
            Error::InvalidReference,
            source.key(),
            "passages.destination",
        ));
    }
    Ok(())
}

pub(super) fn validate_creature_habitat(
    creature: &CreatureDefinition,
    attack: &AttackDefinition,
    regions: &[RegionDefinition],
) -> Result<(), CatalogError> {
    let homes = regions
        .iter()
        .flat_map(|region| &region.source.spawn_pads)
        .filter(|pad| pad.role == PadRole::CreatureHome);
    if homes.count() != 1 {
        return Err(invalid(Error::InvalidTopology, creature.key(), "home_pad"));
    }
    let region = regions
        .iter()
        .find(|region| region.key() == creature.region_key())
        .ok_or_else(|| invalid(Error::InvalidReference, creature.key(), "region"))?;
    let home = region
        .source
        .spawn_pad(creature.home_pad_key())
        .filter(|pad| pad.role == PadRole::CreatureHome)
        .ok_or_else(|| invalid(Error::InvalidReference, creature.key(), "home_pad"))?;
    let center = home.bounds.center();
    let footprint = Area::swept(center, center, creature.footprint_half_extent_cm());
    let habitat = Area::swept(center, center, creature.tuning.habitat_half_extent_cm);
    let movement_area = habitat.expanded(creature.footprint_half_extent_cm());
    let threat_area = habitat.expanded(attack.tuning.range_cm);
    let valid = home.bounds.wide().contains(footprint)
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
        return Err(invalid(Error::InvalidGeometry, creature.key(), "habitat"));
    }
    Ok(())
}
