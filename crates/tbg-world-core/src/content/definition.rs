//! Versioned gameplay definitions and validated region geometry access.

use serde::Deserialize;

use super::geometry::{Area, Bounds};
use super::limited_vec;
use crate::Position;

pub(super) const MAX_OBSTACLES: usize = 64;
pub(super) const MAX_SPAWN_PADS: usize = 16;
pub(super) const MAX_PASSAGES: usize = 8;
pub(super) const MAX_HERDS: usize = 4;
pub(super) const MAX_EVOLUTION_STAGES: usize = 4;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RegionSource {
    pub(super) schema_version: u16,
    pub(super) id: String,
    pub(super) bounds: Bounds,
    pub(super) default_spawn_pad: String,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OBSTACLES>")]
    pub(super) obstacles: Vec<Bounds>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_SPAWN_PADS>")]
    pub(super) spawn_pads: Vec<SpawnPad>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_PASSAGES>")]
    pub(super) passages: Vec<PassageDefinition>,
    /// Farm creatures that live in the region (ADR-0024).
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_HERDS>")]
    pub(super) herds: Vec<HerdDefinition>,
}

/// Region geometry whose references and required spawns passed catalog validation.
#[derive(Clone, Debug)]
pub struct RegionDefinition {
    pub(super) source: RegionSource,
    pub(super) default_spawn_position: Position,
}

impl RegionDefinition {
    pub fn key(&self) -> &str {
        &self.source.id
    }

    pub fn bounds(&self) -> Bounds {
        self.source.bounds
    }

    pub fn obstacles(&self) -> &[Bounds] {
        &self.source.obstacles
    }

    pub fn passages(&self) -> &[PassageDefinition] {
        &self.source.passages
    }

    pub fn herds(&self) -> &[HerdDefinition] {
        &self.source.herds
    }

    pub fn default_spawn_position(&self) -> Position {
        self.default_spawn_position
    }

    pub fn spawn_pad_position(&self, key: &str) -> Option<Position> {
        self.source.spawn_pad(key).map(|pad| pad.bounds.center())
    }

    /// Check the fully occupied square, including contact at closed obstacle edges.
    pub fn is_walkable(&self, position: Position, half_extent_cm: i32) -> bool {
        self.sweep_axis(position, position, half_extent_cm)
    }

    /// C012-I01: a closed obstacle blocks even a tangent strike.
    pub fn clear_attack_line(&self, from: Position, to: Position) -> bool {
        self.obstacles()
            .iter()
            .all(|obstacle| !obstacle.intersects_segment(from, to))
    }

    /// Validate a whole single-axis component from the current center.
    pub fn sweep_axis(&self, from: Position, to: Position, half_extent_cm: i32) -> bool {
        if half_extent_cm < 0 || (from.x_cm != to.x_cm && from.z_cm != to.z_cm) {
            return false;
        }
        let swept = Area::swept(from, to, half_extent_cm);
        self.source.bounds.wide().contains(swept) && self.source.clear_of_obstacles(swept)
    }
}

impl RegionSource {
    pub(super) fn spawn_pad(&self, key: &str) -> Option<&SpawnPad> {
        self.spawn_pads.iter().find(|pad| pad.id == key)
    }

    pub(super) fn clear_of_obstacles(&self, area: Area) -> bool {
        !self
            .obstacles
            .iter()
            .any(|obstacle| obstacle.wide().intersects(area))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SpawnPad {
    pub(super) id: String,
    pub(super) role: PadRole,
    pub(super) bounds: Bounds,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum PadRole {
    Arrival,
    CreatureHome,
    HerdHome,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassageDefinition {
    pub(super) id: String,
    pub(super) trigger: Bounds,
    pub(super) destination_region: String,
    pub(super) destination_pad: String,
}

impl PassageDefinition {
    pub fn key(&self) -> &str {
        &self.id
    }

    pub fn trigger(&self) -> Bounds {
        self.trigger
    }

    pub fn destination_region(&self) -> &str {
        &self.destination_region
    }

    pub fn destination_pad(&self) -> &str {
        &self.destination_pad
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MountDefinition {
    pub(super) schema_version: u16,
    pub(super) id: String,
    pub(super) step_cm: i32,
    pub(super) footprint_half_extent_cm: i32,
    pub(super) max_hp: u16,
    pub(super) attack: String,
    /// Larger forms reached through experience, in increasing order (ADR-0024).
    #[serde(
        default,
        deserialize_with = "limited_vec::<_, _, MAX_EVOLUTION_STAGES>"
    )]
    pub(super) evolution: Vec<EvolutionStage>,
}

/// One Evolution form of a mount: its own public definition key and size.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvolutionStage {
    pub(super) id: String,
    pub(super) experience: u32,
    pub(super) footprint_half_extent_cm: i32,
    pub(super) max_hp: u16,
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

/// A group of farm creatures sharing one home and behavior (ADR-0024).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HerdDefinition {
    pub(super) id: String,
    pub(super) home_pad: String,
    pub(super) count: u8,
    pub(super) step_cm: i32,
    pub(super) run_step_cm: i32,
    pub(super) footprint_half_extent_cm: i32,
    pub(super) max_hp: u16,
    pub(super) experience: u32,
    pub(super) tuning: HerdTuning,
}

impl HerdDefinition {
    /// The species key: a public creature definition.
    pub fn key(&self) -> &str {
        &self.id
    }

    pub fn home_pad_key(&self) -> &str {
        &self.home_pad
    }

    pub fn count(&self) -> u8 {
        self.count
    }

    pub fn step_cm(&self) -> i32 {
        self.step_cm
    }

    pub fn run_step_cm(&self) -> i32 {
        self.run_step_cm
    }

    pub fn footprint_half_extent_cm(&self) -> i32 {
        self.footprint_half_extent_cm
    }

    pub fn max_hp(&self) -> u16 {
        self.max_hp
    }

    /// Experience granted to the character that defeats one member.
    pub fn experience(&self) -> u32 {
        self.experience
    }

    pub fn tuning(&self) -> HerdTuning {
        self.tuning
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HerdTuning {
    /// Members never leave this square around home.
    pub habitat_half_extent_cm: i32,
    /// Grazing spots are picked within this distance of home.
    pub spread_cm: i32,
    /// Members this close to a struck member flee with it.
    pub alarm_cm: i32,
    pub graze_ticks: u16,
    pub wander_ticks: u16,
    pub flee_ticks: u16,
    pub bite_damage_hp: u16,
    pub bite_cooldown_ticks: u16,
    /// A defeated member stays visible this long before it is removed.
    pub corpse_ticks: u16,
    pub respawn_ticks: u16,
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
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatureDefinition {
    pub(super) schema_version: u16,
    pub(super) id: String,
    pub(super) region: String,
    pub(super) home_pad: String,
    pub(super) attack: String,
    pub(super) reward: String,
    pub(super) step_cm: i32,
    pub(super) footprint_half_extent_cm: i32,
    pub(super) max_hp: u16,
    pub(super) tuning: CreatureTuning,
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
    pub(super) schema_version: u16,
    pub(super) id: String,
    pub(super) tuning: AttackTuning,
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
    pub(super) schema_version: u16,
    pub(super) id: String,
    pub(super) currency: String,
    pub(super) delta: i64,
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
