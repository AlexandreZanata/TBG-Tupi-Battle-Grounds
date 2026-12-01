//! Versioned gameplay definitions and validated region geometry access.

use serde::Deserialize;

use super::fauna::{MAX_SPECIES, MAX_TERRITORIES, SpeciesDefinition, TerritoryDefinition};
use super::geometry::{Area, Bounds};
use super::limited_vec;
use crate::{CharacterId, Position};

pub(super) const MAX_OBSTACLES: usize = 64;
pub(super) const MAX_SPAWN_PADS: usize = 16;
pub(super) const MAX_PASSAGES: usize = 8;
pub(super) const MAX_WATER: usize = 16;
pub(super) const MAX_STRUCTURES: usize = 64;
pub(super) const MAX_EXPANSION_PLOTS: usize = 8;
pub(super) const MAX_EVOLUTION_STAGES: usize = 4;
pub(super) const MAX_ARSENAL_WEAPONS: usize = 8;
pub(super) const MAX_STABLE_MOUNTS: usize = 16;

fn default_scale_pct() -> u16 {
    100
}

/// Declarative settlement structure role (ADR-0029): lets regions place
/// buildings, fences, gateways and props through content JSON alone.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StructureKind {
    Building,
    Fence,
    Gate,
    Prop,
}

/// One declarative static structure anchored to an authoritative obstacle or
/// outer backdrop (ADR-0029). Coordinates stay integer centimeters/degrees so
/// `tbg-world-core` remains strictly float-free.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructureDefinition {
    pub(super) id: String,
    pub(super) asset_id: String,
    pub(super) kind: StructureKind,
    pub(super) x_cm: i32,
    pub(super) z_cm: i32,
    #[serde(default)]
    pub(super) yaw_deg: i16,
    #[serde(default = "default_scale_pct")]
    pub(super) scale_pct: u16,
    #[serde(default)]
    pub(super) footprint: Option<Bounds>,
}

impl StructureDefinition {
    pub fn key(&self) -> &str {
        &self.id
    }

    pub fn asset_id(&self) -> &str {
        &self.asset_id
    }

    pub fn kind(&self) -> StructureKind {
        self.kind
    }

    pub fn position(&self) -> Position {
        Position::new(self.x_cm, self.z_cm)
    }

    pub fn yaw_deg(&self) -> i16 {
        self.yaw_deg
    }

    pub fn scale_pct(&self) -> u16 {
        self.scale_pct
    }

    pub fn footprint(&self) -> Option<Bounds> {
        self.footprint
    }
}

/// Central settlement plaza surface definition (ADR-0029).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlazaDefinition {
    pub(super) x_cm: i32,
    pub(super) z_cm: i32,
    pub(super) radius_cm: i32,
}

impl PlazaDefinition {
    pub fn center(&self) -> Position {
        Position::new(self.x_cm, self.z_cm)
    }

    pub fn radius_cm(&self) -> i32 {
        self.radius_cm
    }
}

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
    /// Impassable water; like obstacles, but it does not block a strike line.
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_WATER>")]
    pub(super) water: Vec<Bounds>,
    /// Farm species living in the region (ADR-0024, ADR-0025).
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_SPECIES>")]
    pub(super) species: Vec<SpeciesDefinition>,
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_TERRITORIES>")]
    pub(super) territories: Vec<TerritoryDefinition>,
    /// Optional central plaza for settlement regions (ADR-0029).
    #[serde(default)]
    pub(super) plaza: Option<PlazaDefinition>,
    /// Optional Mount Stable (`Casa da Montaria`) interaction yard (ADR-0030).
    #[serde(default)]
    pub(super) stable: Option<Bounds>,
    /// Optional declarative settlement structures (ADR-0029).
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_STRUCTURES>")]
    pub(super) structures: Vec<StructureDefinition>,
    /// Optional open plots reserved for future buildings (ADR-0029).
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_EXPANSION_PLOTS>")]
    pub(super) expansion_plots: Vec<Bounds>,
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

    pub fn water(&self) -> &[Bounds] {
        &self.source.water
    }

    pub fn species(&self) -> &[SpeciesDefinition] {
        &self.source.species
    }

    pub fn territories(&self) -> &[TerritoryDefinition] {
        &self.source.territories
    }

    pub fn plaza(&self) -> Option<PlazaDefinition> {
        self.source.plaza
    }

    pub fn stable(&self) -> Option<Bounds> {
        self.source.stable
    }

    pub fn structures(&self) -> &[StructureDefinition] {
        &self.source.structures
    }

    pub fn expansion_plots(&self) -> &[Bounds] {
        &self.source.expansion_plots
    }

    /// Every validated arrival pad center in deterministic order, beginning
    /// with `default_spawn_position` so single-player tests stay stable while
    /// newly created characters distribute across safe plaza points (ADR-0029).
    pub fn arrival_positions(&self) -> Vec<Position> {
        let mut points = vec![self.default_spawn_position];
        for pad in &self.source.spawn_pads {
            if pad.role == PadRole::Arrival && pad.id != self.source.default_spawn_pad {
                points.push(pad.bounds.center());
            }
        }
        points
    }

    /// Deterministic server-validated safe arrival point for a new character.
    pub fn spawn_position_for(&self, character: CharacterId) -> Position {
        let points = self.arrival_positions();
        let index = usize::try_from(character.get().saturating_sub(1)).unwrap_or(0) % points.len();
        points[index]
    }

    /// A regular or elite species by its public key.
    pub fn species_named(&self, key: &str) -> Option<&SpeciesDefinition> {
        self.source.species.iter().find_map(|species| {
            if species.key() == key {
                Some(species)
            } else {
                species.elite().filter(|elite| elite.key() == key)
            }
        })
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
            .chain(&self.water)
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
    /// The character on foot, after dismounting (ADR-0027).
    pub(super) rider: RiderDefinition,
    /// The character's starter ranged weapon, usable mounted and on foot (ADR-0028).
    pub(super) weapon: WeaponDefinition,
    /// Additional unlocked ranged weapons carried in the Hunter's Bag (ADR-0030).
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_ARSENAL_WEAPONS>")]
    pub(super) arsenal: Vec<WeaponDefinition>,
    /// Additional playable mounts available at Casa da Montaria (ADR-0030).
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_STABLE_MOUNTS>")]
    pub(super) stable_mounts: Vec<StableMountDefinition>,
}

/// An additional playable dinosaur mount selectable at Casa da Montaria (ADR-0030).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StableMountDefinition {
    pub(super) id: String,
    pub(super) step_cm: i32,
    pub(super) footprint_half_extent_cm: i32,
    pub(super) max_hp: u16,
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
}

/// Starter ranged weapon carried by the rider (ADR-0028).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponDefinition {
    pub(super) id: String,
    pub(super) range_cm: i32,
    pub(super) damage_hp: u16,
    pub(super) cooldown_ticks: u16,
    pub(super) reload_ticks: u16,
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
    pub(super) id: String,
    pub(super) step_cm: i32,
    pub(super) footprint_half_extent_cm: i32,
    /// Center distance within which the rider may mount its parked mount.
    pub(super) mount_range_cm: i32,
    pub(super) mount_ticks: u16,
    pub(super) dismount_ticks: u16,
    /// How far to the mount's left the rider lands when dismounting.
    pub(super) dismount_offset_cm: i32,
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

    pub fn weapon(&self) -> &WeaponDefinition {
        &self.weapon
    }

    /// All ranged weapons in slot order: slot 0 is the starter weapon (`besta-tupi`),
    /// followed by `arsenal` entries (`bacamarte-silex`, `carabina-explorador`).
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
