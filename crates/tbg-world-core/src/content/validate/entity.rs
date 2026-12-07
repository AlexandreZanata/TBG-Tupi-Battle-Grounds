//! Semantic validation of mount, evolution, rider, weapon, creature, attack, and reward rules.

use std::collections::BTreeSet;

use super::super::definition::{
    AttackDefinition, CreatureDefinition, EvolutionStage, MountDefinition, RewardDefinition,
};
use super::super::{CatalogError, CatalogErrorClass as Error, valid_key};
use super::{invalid, tuning};

/// ADR-0024: each form is reached later and is at least as large as the one before.
pub(super) fn validate_evolution(mount: &MountDefinition) -> Result<(), CatalogError> {
    validate_stages(
        mount.key(),
        mount.step_cm,
        mount.footprint_half_extent_cm,
        &mount.evolution,
    )
}

/// The forms of one line (the starter or a stable species, ADR-0049) in increasing order.
fn validate_stages(
    line: &str,
    step_cm: i32,
    base_extent_cm: i32,
    stages: &[EvolutionStage],
) -> Result<(), CatalogError> {
    let (mut experience, mut extent) = (0, base_extent_cm);
    for stage in stages {
        let key = stage.key();
        if !valid_key(key) {
            return Err(invalid(Error::InvalidKey, line, "evolution.id"));
        }
        validate_movement(key, step_cm, stage.footprint_half_extent_cm, stage.max_hp)?;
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
pub(super) fn validate_rider(mount: &MountDefinition) -> Result<(), CatalogError> {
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
    tuning(
        key,
        "rider.mounted_aim_rear_permille",
        rider
            .mounted_aim_rear_permille
            .is_some_and(|value| value <= 1_000),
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
    )?;
    // ADR-0062: running tuning is optional, and bounded when present.
    tuning(
        mount.key(),
        "running",
        mount.running.as_ref().is_none_or(crate::RunRules::is_valid),
    )
}

/// ADR-0028 / ADR-0030: starter weapon and Hunter's Bag arsenal each have
/// bounded range, damage, cooldown and reload strictly shorter than cooldown.
pub(super) fn validate_weapons(mount: &MountDefinition) -> Result<(), CatalogError> {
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
pub(super) fn validate_stable_mounts(mount: &MountDefinition) -> Result<(), CatalogError> {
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
        tuning(
            key,
            "stable_mounts.natural_damage_hp",
            stable
                .natural_damage_hp
                .is_none_or(|damage| (1..=10_000).contains(&damage)),
        )?;
        tuning(
            key,
            "stable_mounts.defense",
            stable.defense.is_none_or(|defense| defense <= 1_000),
        )?;
        validate_stages(
            key,
            stable.step_cm,
            stable.footprint_half_extent_cm,
            &stable.evolution,
        )?;
    }
    Ok(())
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

pub(super) fn validate_mount(
    mount: &MountDefinition,
    attack: &AttackDefinition,
) -> Result<(), CatalogError> {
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

pub(super) fn validate_attack(attack: &AttackDefinition) -> Result<(), CatalogError> {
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

pub(super) fn validate_reward(reward: &RewardDefinition) -> Result<(), CatalogError> {
    tuning(
        reward.key(),
        "currency",
        reward.currency_key() == "reward_token",
    )?;
    tuning(reward.key(), "delta", reward.delta() > 0)
}

pub(super) fn validate_creature_tuning(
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
