//! Mount, rider, weapon, evolution, creature, attack, and reward schema definitions.

use serde::Deserialize;

use super::super::limited_vec;

pub(in crate::content) const MAX_EVOLUTION_STAGES: usize = 4;
pub(in crate::content) const MAX_ARSENAL_WEAPONS: usize = 8;
pub(in crate::content) const MAX_STABLE_MOUNTS: usize = 16;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountDefinition {
    pub(in crate::content) schema_version: u16,
    pub(in crate::content) id: String,
    pub(in crate::content) step_cm: i32,
    pub(in crate::content) footprint_half_extent_cm: i32,
    pub(in crate::content) max_hp: u16,
    pub(in crate::content) attack: String,
    /// Larger forms reached through experience, in increasing order (ADR-0024).
    #[serde(
        default,
        deserialize_with = "limited_vec::<_, _, MAX_EVOLUTION_STAGES>"
    )]
    pub(in crate::content) evolution: Vec<EvolutionStage>,
    /// The character on foot, after dismounting (ADR-0027).
    pub(in crate::content) rider: RiderDefinition,
    /// The character's starter ranged weapon, usable mounted and on foot (ADR-0028).
    pub(in crate::content) weapon: WeaponDefinition,
    /// Additional unlocked ranged weapons carried in the Hunter's Bag (ADR-0030).
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_ARSENAL_WEAPONS>")]
    pub(in crate::content) arsenal: Vec<WeaponDefinition>,
    /// Additional playable mounts available at Casa da Montaria (ADR-0030).
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_STABLE_MOUNTS>")]
    pub(in crate::content) stable_mounts: Vec<StableMountDefinition>,
    /// Authored cosmetic mount families and per-individual skin definitions (ADR-0055).
    #[serde(default)]
    pub(in crate::content) customization: super::super::MountCustomizationCatalog,
    /// Running and stamina tuning (ADR-0062); a catalog without it never runs.
    #[serde(default)]
    pub(in crate::content) running: Option<crate::RunRules>,
}

/// An additional playable dinosaur mount selectable at Casa da Montaria (ADR-0030).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StableMountDefinition {
    pub(in crate::content) id: String,
    pub(in crate::content) step_cm: i32,
    pub(in crate::content) footprint_half_extent_cm: i32,
    pub(in crate::content) max_hp: u16,
    /// The species' own natural attack damage; absent keeps the shared mount strike.
    #[serde(default)]
    pub(in crate::content) natural_damage_hp: Option<u16>,
    /// The species' own base defense; absent keeps the shared mount defense.
    #[serde(default)]
    pub(in crate::content) defense: Option<u16>,
    /// Larger forms of this line reached through its own experience (ADR-0049).
    #[serde(
        default,
        deserialize_with = "limited_vec::<_, _, MAX_EVOLUTION_STAGES>"
    )]
    pub(in crate::content) evolution: Vec<EvolutionStage>,
}

impl StableMountDefinition {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn step_cm(&self) -> i32 {
        self.step_cm
    }
    pub fn footprint_half_extent_cm(&self) -> i32 {
        self.footprint_half_extent_cm
    }
    pub fn max_hp(&self) -> u16 {
        self.max_hp
    }
    pub fn natural_damage_hp(&self) -> Option<u16> {
        self.natural_damage_hp
    }
    pub fn defense(&self) -> Option<u16> {
        self.defense
    }
    pub fn evolution(&self) -> &[EvolutionStage] {
        &self.evolution
    }
}

/// Starter ranged weapon carried by the rider (ADR-0028).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponDefinition {
    pub(in crate::content) id: String,
    pub(in crate::content) range_cm: i32,
    pub(in crate::content) damage_hp: u16,
    pub(in crate::content) cooldown_ticks: u16,
    pub(in crate::content) reload_ticks: u16,
}

impl WeaponDefinition {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn range_cm(&self) -> i32 {
        self.range_cm
    }
    pub fn damage_hp(&self) -> u16 {
        self.damage_hp
    }
    pub fn cooldown_ticks(&self) -> u16 {
        self.cooldown_ticks
    }
    pub fn reload_ticks(&self) -> u16 {
        self.reload_ticks
    }
}

/// The character on foot (ADR-0027): its own public definition, movement,
/// and the timing and reach of mounting and dismounting.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiderDefinition {
    pub(in crate::content) id: String,
    pub(in crate::content) step_cm: i32,
    pub(in crate::content) footprint_half_extent_cm: i32,
    /// Center distance within which the rider may mount its parked mount.
    pub(in crate::content) mount_range_cm: i32,
    /// Allowed rearward distance per 1,000 units of lateral target displacement.
    pub(in crate::content) mounted_aim_rear_permille: Option<u16>,
    pub(in crate::content) mount_ticks: u16,
    pub(in crate::content) dismount_ticks: u16,
    /// How far to the mount's left the rider lands when dismounting.
    pub(in crate::content) dismount_offset_cm: i32,
}

impl RiderDefinition {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn step_cm(&self) -> i32 {
        self.step_cm
    }
    pub fn footprint_half_extent_cm(&self) -> i32 {
        self.footprint_half_extent_cm
    }
    pub fn mounted_aim_rear_permille(&self) -> u16 {
        self.mounted_aim_rear_permille.unwrap_or_default()
    }

    pub fn mounted_shot_in_arc(&self, pose: crate::MovePose, target: crate::Position) -> bool {
        crate::mounted_shot_in_arc(pose, target, self.mounted_aim_rear_permille())
    }

    pub fn mount_range_cm(&self) -> i32 {
        self.mount_range_cm
    }
    pub fn mount_ticks(&self) -> u16 {
        self.mount_ticks
    }
    pub fn dismount_ticks(&self) -> u16 {
        self.dismount_ticks
    }
    pub fn dismount_offset_cm(&self) -> i32 {
        self.dismount_offset_cm
    }
}

/// One Evolution form of a mount: its own public definition key and size.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvolutionStage {
    pub(in crate::content) id: String,
    pub(in crate::content) experience: u32,
    pub(in crate::content) footprint_half_extent_cm: i32,
    pub(in crate::content) max_hp: u16,
}

impl EvolutionStage {
    pub fn key(&self) -> &str {
        &self.id
    }
    /// Experience at which the form is reached.
    pub fn experience(&self) -> u32 {
        self.experience
    }
    pub fn footprint_half_extent_cm(&self) -> i32 {
        self.footprint_half_extent_cm
    }
    pub fn max_hp(&self) -> u16 {
        self.max_hp
    }
}

impl MountDefinition {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn step_cm(&self) -> i32 {
        self.step_cm
    }
    pub fn footprint_half_extent_cm(&self) -> i32 {
        self.footprint_half_extent_cm
    }
    pub fn max_hp(&self) -> u16 {
        self.max_hp
    }
    pub fn attack_key(&self) -> &str {
        &self.attack
    }
    pub fn evolution(&self) -> &[EvolutionStage] {
        &self.evolution
    }
    pub fn rider(&self) -> &RiderDefinition {
        &self.rider
    }
    /// Running and stamina tuning (ADR-0062).
    pub fn running(&self) -> Option<&crate::RunRules> {
        self.running.as_ref()
    }
    pub fn weapon(&self) -> &WeaponDefinition {
        &self.weapon
    }

    /// All ranged weapons in slot order: slot 0 is the starter weapon (`besta-tupi`),
    /// followed by the catalog's ordered `arsenal` entries.
    pub fn weapons(&self) -> Vec<&WeaponDefinition> {
        let mut all = Vec::with_capacity(1 + self.arsenal.len());
        all.push(&self.weapon);
        all.extend(self.arsenal.iter());
        all
    }

    pub fn weapon_by_id(&self, weapon_id: u8) -> Option<&WeaponDefinition> {
        let index = usize::from(weapon_id);
        if index == 0 {
            Some(&self.weapon)
        } else {
            self.arsenal.get(index - 1)
        }
    }

    pub fn stable_mounts(&self) -> &[StableMountDefinition] {
        &self.stable_mounts
    }

    pub fn stable_mount(&self, key: &str) -> Option<&StableMountDefinition> {
        self.stable_mounts.iter().find(|mount| mount.key() == key)
    }

    pub fn customization(&self) -> &super::super::MountCustomizationCatalog {
        &self.customization
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatureDefinition {
    pub(in crate::content) schema_version: u16,
    pub(in crate::content) id: String,
    pub(in crate::content) region: String,
    pub(in crate::content) home_pad: String,
    pub(in crate::content) attack: String,
    pub(in crate::content) reward: String,
    pub(in crate::content) step_cm: i32,
    pub(in crate::content) footprint_half_extent_cm: i32,
    pub(in crate::content) max_hp: u16,
    pub(in crate::content) tuning: CreatureTuning,
}

impl CreatureDefinition {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn region_key(&self) -> &str {
        &self.region
    }
    pub fn home_pad_key(&self) -> &str {
        &self.home_pad
    }
    pub fn attack_key(&self) -> &str {
        &self.attack
    }
    pub fn reward_key(&self) -> &str {
        &self.reward
    }
    pub fn step_cm(&self) -> i32 {
        self.step_cm
    }
    pub fn footprint_half_extent_cm(&self) -> i32 {
        self.footprint_half_extent_cm
    }
    pub fn max_hp(&self) -> u16 {
        self.max_hp
    }
    pub fn tuning(&self) -> CreatureTuning {
        self.tuning
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatureTuning {
    pub habitat_half_extent_cm: i32,
    pub perception_cm: i32,
    pub idle_period_ticks: u16,
    pub pursuit_period_ticks: u16,
    pub max_steering_age_ticks: u16,
    pub stall_ticks: u16,
    pub respawn_ticks: u16,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttackDefinition {
    pub(in crate::content) schema_version: u16,
    pub(in crate::content) id: String,
    pub(in crate::content) tuning: AttackTuning,
}

impl AttackDefinition {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn tuning(&self) -> AttackTuning {
        self.tuning
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttackTuning {
    pub range_cm: i32,
    pub damage_hp: u16,
    pub cooldown_ticks: u16,
    pub combat_lock_ticks: u16,
    pub character_respawn_ticks: u16,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardDefinition {
    pub(in crate::content) schema_version: u16,
    pub(in crate::content) id: String,
    pub(in crate::content) currency: String,
    pub(in crate::content) delta: i64,
}

impl RewardDefinition {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn currency_key(&self) -> &str {
        &self.currency
    }
    pub fn delta(&self) -> i64 {
        self.delta
    }
}
