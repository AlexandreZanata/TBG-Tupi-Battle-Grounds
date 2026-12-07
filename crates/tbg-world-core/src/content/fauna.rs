//! Farm fauna definitions (ADR-0024, ADR-0025): species with a temperament,
//! an optional elite (mini-boss) variant and the species they can share a
//! territory with; territories that place residents around a home pad.

use serde::Deserialize;

use super::limited_vec;

pub(super) const MAX_SPECIES: usize = 8;
/// Revision 16 (ADR-0042) gives each frontier region room for its wildlife habitats.
pub(super) const MAX_TERRITORIES: usize = 8;
pub(super) const MAX_RESIDENTS: usize = 4;
pub(super) const MAX_COMPANIONS: usize = 4;

/// How a species answers players.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Temperament {
    /// Flees from strikes with its group.
    Passive,
    /// Chases and strikes back at whoever struck it or its group.
    Defensive,
    /// Also attacks characters that come close, and may charge.
    Territorial,
}

const fn escape_distance() -> i32 {
    600
}
const fn threat_memory() -> u16 {
    50
}
const fn home_recovery() -> u16 {
    40
}

/// Which nearby residents may respond to one direct hit. Alarms never propagate.
#[derive(Clone, Copy, Debug, Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
pub struct HerdResponse {
    pub flee_together: bool,
    pub alert_together: bool,
    pub defend_kin: bool,
    pub assist_companions: bool,
}

/// A planted colossal attack has one contact on the authored clip timeline.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrimaryContact {
    Stomp,
    Bite,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColossalContact {
    pub primary: PrimaryContact,
    pub primary_ticks: u16,
    pub primary_radius_cm: i32,
    pub sweep_ticks: u16,
    pub sweep_radius_cm: i32,
}

pub(crate) const MAX_TORSO_HALF_LENGTH_CM: i32 = 500;

/// A close strike: `range_cm` is measured between body edges.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaunaAttack {
    #[serde(default)]
    pub contact: Option<ColossalContact>,
    pub range_cm: i32,
    pub damage_hp: u16,
    pub cooldown_ticks: u16,
}

/// A telegraphed charge: a stationary windup facing one of the eight
/// headings, then a straight run that hits every character it touches once.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaunaCharge {
    pub windup_ticks: u16,
    pub charge_ticks: u16,
    pub step_cm: i32,
    pub damage_hp: u16,
    pub cooldown_ticks: u16,
    pub min_cm: i32,
    pub max_cm: i32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaunaTuning {
    /// Extra chase distance beyond the normal roaming habitat, in centimetres.
    #[serde(default)]
    pub leash_margin_cm: i32,
    /// Distance of each persistent escape waypoint.
    #[serde(default = "escape_distance")]
    pub flee_distance_cm: i32,
    /// Abandon an inaccessible target after this many ticks without progress.
    #[serde(default = "threat_memory")]
    pub threat_memory_ticks: u16,
    /// Quiet interval at home before acquisition opens again and health is restored.
    #[serde(default = "home_recovery")]
    pub home_recovery_ticks: u16,
    #[serde(default)]
    pub herd: HerdResponse,
    pub graze_ticks: u16,
    pub wander_ticks: u16,
    pub flee_ticks: u16,
    /// Group members this close to a struck member react with it.
    pub alarm_cm: i32,
    /// How long a defensive or territorial member keeps chasing.
    pub pursue_ticks: u16,
    /// Territorial members engage characters this close; 0 otherwise.
    pub aggro_cm: i32,
    /// A defeated member stays visible this long before it is removed.
    pub corpse_ticks: u16,
}

/// Outlaw NPC organization membership (`ADR-0066`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BanditOrg {
    AshClaw,
    IronFang,
    FrostCrown,
}

/// Metadata identifying a mounted aggressive bandit NPC species (`ADR-0066`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BanditProfile {
    pub org: BanditOrg,
    pub weapon_id: u8,
    #[serde(default)]
    pub armored: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeciesDefinition {
    pub(super) id: String,
    pub(super) temperament: Temperament,
    pub(super) step_cm: i32,
    pub(super) run_step_cm: i32,
    pub(super) footprint_half_extent_cm: i32,
    /// The body for animal separation: half its length along its facing
    /// and half its width across it (ADR-0025).
    pub(super) body_half_length_cm: i32,
    pub(super) body_half_width_cm: i32,
    pub(super) max_hp: u16,
    pub(super) experience: u32,
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_COMPANIONS>")]
    pub(super) companions: Vec<String>,
    #[serde(default)]
    pub(super) attack: Option<FaunaAttack>,
    #[serde(default)]
    pub(super) charge: Option<FaunaCharge>,
    pub(super) tuning: FaunaTuning,
    /// Optional mounted outlaw NPC metadata (`ADR-0066`).
    #[serde(default)]
    pub(super) bandit: Option<BanditProfile>,
    /// The mini-boss form; it replaces a regular spawn now and then.
    #[serde(default)]
    pub(super) elite: Option<Box<SpeciesDefinition>>,
    /// Every this many regular spawns, the next spawn is the elite.
    #[serde(default)]
    pub(super) elite_every_spawns: u16,
}

impl SpeciesDefinition {
    /// The public creature definition key.
    pub fn key(&self) -> &str {
        &self.id
    }

    pub fn bandit(&self) -> Option<BanditProfile> {
        self.bandit
    }

    pub fn temperament(&self) -> Temperament {
        self.temperament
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

    /// The aimed torso point and radius used by server and client for a colossal target.
    pub fn trunk_contact(
        &self,
        pose: crate::MovePose,
        at: crate::Position,
    ) -> Option<(crate::Position, i32)> {
        self.attack?.contact?;
        Some(crate::movement::nearest_spine(
            pose.position,
            pose.facing,
            i64::from(self.body_half_length_cm),
            i64::from(self.body_half_width_cm),
            at,
        ))
    }

    pub fn body_half_length_cm(&self) -> i32 {
        self.body_half_length_cm
    }

    pub fn body_half_width_cm(&self) -> i32 {
        self.body_half_width_cm
    }

    pub fn max_hp(&self) -> u16 {
        self.max_hp
    }

    /// Experience granted to the character that defeats one member.
    pub fn experience(&self) -> u32 {
        self.experience
    }

    pub fn companions(&self) -> &[String] {
        &self.companions
    }

    pub fn attack(&self) -> Option<FaunaAttack> {
        self.attack
    }

    pub fn charge(&self) -> Option<FaunaCharge> {
        self.charge
    }

    pub fn tuning(&self) -> FaunaTuning {
        self.tuning
    }

    pub fn elite(&self) -> Option<&SpeciesDefinition> {
        self.elite.as_deref()
    }

    pub fn elite_every_spawns(&self) -> u16 {
        self.elite_every_spawns
    }
}

/// Residents of one species in a territory.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resident {
    pub(super) species: String,
    pub(super) count: u8,
    pub(super) respawn_ticks: u16,
}

impl Resident {
    pub fn species_key(&self) -> &str {
        &self.species
    }

    pub fn count(&self) -> u8 {
        self.count
    }

    pub fn respawn_ticks(&self) -> u16 {
        self.respawn_ticks
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerritoryDefinition {
    pub(super) id: String,
    pub(super) home_pad: String,
    pub(super) habitat_half_extent_cm: i32,
    pub(super) spread_cm: i32,
    /// At most one respawn per this many ticks in the whole territory.
    pub(super) spawn_interval_ticks: u16,
    /// Exactly one species may live here.
    #[serde(default)]
    pub(super) exclusive: bool,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_RESIDENTS>")]
    pub(super) residents: Vec<Resident>,
}

impl TerritoryDefinition {
    pub fn key(&self) -> &str {
        &self.id
    }

    pub fn home_pad_key(&self) -> &str {
        &self.home_pad
    }

    pub fn habitat_half_extent_cm(&self) -> i32 {
        self.habitat_half_extent_cm
    }

    pub fn spread_cm(&self) -> i32 {
        self.spread_cm
    }

    pub fn spawn_interval_ticks(&self) -> u16 {
        self.spawn_interval_ticks
    }

    pub fn exclusive(&self) -> bool {
        self.exclusive
    }

    pub fn residents(&self) -> &[Resident] {
        &self.residents
    }
}
