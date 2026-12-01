//! Semantic validation of gameplay bounds, references, and portal geometry.

use std::collections::BTreeSet;

use super::definition::{
    AttackDefinition, CreatureDefinition, MountDefinition, PadRole, PassageDefinition,
    RegionDefinition, RegionSource, RewardDefinition,
};
use super::geometry::Area;
use super::validate_fauna::validate_fauna;
use super::{CatalogError, CatalogErrorClass as Error, valid_key};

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
        let occupied: Vec<Area> = creature_area(creature, region).into_iter().collect();
        for key in validate_fauna(region, attack.tuning.range_cm, &occupied)? {
            if !keys.insert(key) {
                return Err(invalid(Error::DuplicateDefinition, key, "species.id"));
            }
        }
        validate_water(region)?;
    }
    Ok(regions)
}

/// ADR-0024: each form is reached later and is at least as large as the one before.
fn validate_evolution(mount: &MountDefinition) -> Result<(), CatalogError> {
    let (mut experience, mut extent) = (0, mount.footprint_half_extent_cm);
    for stage in &mount.evolution {
        let key = stage.key();
        if !valid_key(key) {
            return Err(invalid(Error::InvalidKey, mount.key(), "evolution.id"));
        }
        validate_movement(
            key,
            mount.step_cm,
            stage.footprint_half_extent_cm,
            stage.max_hp,
        )?;
        tuning(
            key,
            "evolution.experience",
            stage.experience > experience && stage.experience <= 1_000_000,
        )?;
        tuning(
            key,
            "evolution.footprint_half_extent_cm",
            stage.footprint_half_extent_cm >= extent,
        )?;
        experience = stage.experience;
        extent = stage.footprint_half_extent_cm;
    }
    Ok(())
}

/// ADR-0027: the rider is a distinct public definition that lands clear of
/// the largest form and mounts within a sensible reach.
fn validate_rider(mount: &MountDefinition) -> Result<(), CatalogError> {
    let rider = mount.rider();
    let key = rider.key();
    let taken = key == mount.key() || mount.evolution.iter().any(|stage| stage.key() == key);
    if !valid_key(key) || taken {
        return Err(invalid(Error::InvalidKey, mount.key(), "rider.id"));
    }
    validate_movement(
        key,
        rider.step_cm,
        rider.footprint_half_extent_cm,
        mount.max_hp,
    )?;
    let largest = mount
        .evolution
        .iter()
        .map(|stage| stage.footprint_half_extent_cm)
        .fold(mount.footprint_half_extent_cm, i32::max);
    tuning(
        key,
        "rider.dismount_offset_cm",
        (largest + rider.footprint_half_extent_cm..=500).contains(&rider.dismount_offset_cm),
    )?;
    tuning(
        key,
        "rider.mount_range_cm",
        (rider.dismount_offset_cm..=1_000).contains(&rider.mount_range_cm),
    )?;
    tuning(
        key,
        "rider.mount_ticks",
        (1..=200).contains(&rider.mount_ticks),
    )?;
    tuning(
        key,
        "rider.dismount_ticks",
        (1..=200).contains(&rider.dismount_ticks),
    )
}

/// ADR-0028 / ADR-0030: starter weapon and Hunter's Bag arsenal each have
/// bounded range, damage, cooldown and reload strictly shorter than cooldown.
fn validate_weapons(mount: &MountDefinition) -> Result<(), CatalogError> {
    let mut seen = BTreeSet::new();
    for weapon in mount.weapons() {
        let key = weapon.key();
        if !valid_key(key) {
            return Err(invalid(Error::InvalidKey, mount.key(), "weapon.id"));
        }
        if !seen.insert(key) {
            return Err(invalid(Error::DuplicateDefinition, key, "arsenal.id"));
        }
        tuning(
            key,
            "weapon.range_cm",
            (200..=3_000).contains(&weapon.range_cm),
        )?;
        tuning(
            key,
            "weapon.damage_hp",
            (1..=10_000).contains(&weapon.damage_hp),
        )?;
        tuning(
            key,
            "weapon.cooldown_ticks",
            (2..=1_200).contains(&weapon.cooldown_ticks),
        )?;
        tuning(
            key,
            "weapon.reload_ticks",
            weapon.reload_ticks >= 1 && weapon.reload_ticks < weapon.cooldown_ticks,
        )?;
    }
    Ok(())
}

/// ADR-0030: stable mounts selectable at Casa da Montaria have valid movement and HP bounds.
fn validate_stable_mounts(mount: &MountDefinition) -> Result<(), CatalogError> {
    for stable in &mount.stable_mounts {
        let key = stable.key();
        if !valid_key(key) {
            return Err(invalid(Error::InvalidKey, mount.key(), "stable_mounts.id"));
        }
        validate_movement(
            key,
            stable.step_cm,
            stable.footprint_half_extent_cm,
            stable.max_hp,
        )?;
    }
    Ok(())
}

/// The forest creature's movement area when it lives in this region.
fn creature_area(creature: &CreatureDefinition, region: &RegionDefinition) -> Option<Area> {
    (region.key() == creature.region_key()).then_some(())?;
    let center = region.spawn_pad_position(creature.home_pad_key())?;
    let habitat = Area::swept(center, center, creature.tuning.habitat_half_extent_cm);
    Some(habitat.expanded(creature.footprint_half_extent_cm()))
}

fn validate_water(region: &RegionDefinition) -> Result<(), CatalogError> {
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

fn validate_movement(
    key: &str,
    step_cm: i32,
    extent_cm: i32,
    max_hp: u16,
) -> Result<(), CatalogError> {
    tuning(key, "step_cm", (2..=100).contains(&step_cm))?;
    tuning(
        key,
        "footprint_half_extent_cm",
        (1..=200).contains(&extent_cm),
    )?;
    tuning(key, "max_hp", (1..=10_000).contains(&max_hp))
}

fn validate_mount(mount: &MountDefinition, attack: &AttackDefinition) -> Result<(), CatalogError> {
    validate_movement(
        mount.key(),
        mount.step_cm,
        mount.footprint_half_extent_cm,
        mount.max_hp,
    )?;
    if mount.attack_key() != attack.key() {
        return Err(invalid(Error::InvalidReference, mount.key(), "attack"));
    }
    Ok(())
}

fn validate_attack(attack: &AttackDefinition) -> Result<(), CatalogError> {
    let key = attack.key();
    let params = attack.tuning;
    tuning(key, "range_cm", (1..=1_000).contains(&params.range_cm))?;
    tuning(key, "damage_hp", (1..=10_000).contains(&params.damage_hp))?;
    tuning(
        key,
        "cooldown_ticks",
        (1..=1_200).contains(&params.cooldown_ticks),
    )?;
    tuning(
        key,
        "combat_lock_ticks",
        (params.cooldown_ticks..=12_000).contains(&params.combat_lock_ticks),
    )?;
    tuning(
        key,
        "character_respawn_ticks",
        (1..=12_000).contains(&params.character_respawn_ticks),
    )
}

fn validate_reward(reward: &RewardDefinition) -> Result<(), CatalogError> {
    tuning(
        reward.key(),
        "currency",
        reward.currency_key() == "reward_token",
    )?;
    tuning(reward.key(), "delta", reward.delta() > 0)
}

fn validate_creature_tuning(
    creature: &CreatureDefinition,
    attack: &AttackDefinition,
    reward: &RewardDefinition,
) -> Result<(), CatalogError> {
    let key = creature.key();
    if creature.attack_key() != attack.key() {
        return Err(invalid(Error::InvalidReference, key, "attack"));
    }
    if creature.reward_key() != reward.key() {
        return Err(invalid(Error::InvalidReference, key, "reward"));
    }

    validate_movement(
        key,
        creature.step_cm,
        creature.footprint_half_extent_cm,
        creature.max_hp,
    )?;
    let params = creature.tuning;
    tuning(
        key,
        "tuning.habitat_half_extent_cm",
        params.habitat_half_extent_cm > 0,
    )?;
    tuning(
        key,
        "tuning.perception_cm",
        (1..=params.habitat_half_extent_cm).contains(&params.perception_cm),
    )?;
    tuning(
        key,
        "tuning.idle_period_ticks",
        (1..=60).contains(&params.idle_period_ticks),
    )?;
    tuning(
        key,
        "tuning.pursuit_period_ticks",
        (1..=60).contains(&params.pursuit_period_ticks),
    )?;
    tuning(
        key,
        "tuning.max_steering_age_ticks",
        params.max_steering_age_ticks >= params.pursuit_period_ticks,
    )?;
    tuning(
        key,
        "tuning.stall_ticks",
        (1..=12_000).contains(&params.stall_ticks),
    )?;
    tuning(
        key,
        "tuning.respawn_ticks",
        (1..=12_000).contains(&params.respawn_ticks),
    )
}

fn validate_region(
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
    validate_spawn_pads(&region, mount_extent_cm)?;
    validate_passages(&region, mount_extent_cm)?;
    validate_structures(&region)?;
    validate_plaza_and_plots(&region)?;
    let default_pad = region
        .spawn_pad(&region.default_spawn_pad)
        .filter(|pad| pad.role == PadRole::Arrival)
        .ok_or_else(|| error(Error::InvalidReference, "default_spawn_pad"))?;
    let default_spawn_position = default_pad.bounds.center();
    Ok(RegionDefinition {
        source: region,
        default_spawn_position,
    })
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

fn validate_passage_destinations(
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

fn validate_creature_habitat(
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
