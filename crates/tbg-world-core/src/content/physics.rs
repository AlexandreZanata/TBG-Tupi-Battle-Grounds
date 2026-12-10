//! Body contact volumes and physics profiles of every authoritative living being (ADR-0044).
//!
//! The catalog's `physics` definition is optional: without it, or with `mode: legacy`,
//! the region keeps the MOTION08–09 circle blocking, which is the rollback path.

use serde::Deserialize;

use super::limited_vec;
use crate::contact::{BodyShape, Capsule, MAX_CAPSULES, SolverTuning};

/// Every living key of the shipped catalog fits with room for new species (raised from 64 by
/// ADR-0071: the Creature Lab expansion alone adds thirty bodies).
pub(super) const MAX_BODIES: usize = 128;
/// No contact volume reaches farther than this from its body's centre (validated).
pub(crate) const MAX_BODY_REACH_CM: i32 = 1_000;

/// Which body blocking the region runs.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ContactMode {
    /// Mass-weighted dynamic contact between capsule volumes.
    Dynamic,
    /// MOTION08–09 circles that block without pushing.
    Legacy,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactTuning {
    pub mode: ContactMode,
    pub cell_side_cm: i32,
    pub iterations: u8,
    pub skin_cm: i32,
    pub push_boost_max_permille: u16,
    /// A parked mount keeps this share of its mobility.
    pub parked_mobility_permille: u16,
}

impl ContactTuning {
    pub fn solver(&self) -> SolverTuning {
        SolverTuning {
            cell_side_cm: self.cell_side_cm,
            iterations: self.iterations,
            skin_cm: self.skin_cm,
            push_boost_max_permille: self.push_boost_max_permille,
        }
    }
}

/// The authorized area of a service NPC that bodies may nudge but never drag away.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ServiceTether {
    pub radius_cm: i32,
    /// How fast it walks back to its schedule after a nudge.
    pub recovery_cm_per_tick: i32,
}

/// The declarative physical identity of one living definition key.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyPhysicsProfile {
    pub mass_kg: u32,
    pub mobility_permille: u16,
    pub resistance_permille: u16,
    pub friction_permille: u16,
    pub max_push_cm_per_tick: u16,
    pub body: BodyShape,
    pub tether: Option<ServiceTether>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BodyEntry {
    pub(super) key: String,
    pub(super) mass_kg: u32,
    pub(super) mobility_permille: u16,
    pub(super) resistance_permille: u16,
    pub(super) friction_permille: u16,
    pub(super) max_push_cm_per_tick: u16,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_CAPSULES>")]
    pub(super) body: Vec<Capsule>,
    #[serde(default)]
    pub(super) tether: Option<ServiceTether>,
}

impl BodyEntry {
    pub(super) fn profile(&self) -> Option<BodyPhysicsProfile> {
        Some(BodyPhysicsProfile {
            mass_kg: self.mass_kg,
            mobility_permille: self.mobility_permille,
            resistance_permille: self.resistance_permille,
            friction_permille: self.friction_permille,
            max_push_cm_per_tick: self.max_push_cm_per_tick,
            body: BodyShape::new(&self.body)?,
            tether: self.tether,
        })
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhysicsDefinition {
    pub(super) schema_version: u16,
    pub(super) id: String,
    pub(super) contact: ContactTuning,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_BODIES>")]
    pub(super) bodies: Vec<BodyEntry>,
}

impl PhysicsDefinition {
    pub fn contact(&self) -> ContactTuning {
        self.contact
    }

    /// The profile of a living definition key; validation guarantees every key has one.
    pub fn profile(&self, key: &str) -> Option<BodyPhysicsProfile> {
        self.bodies
            .iter()
            .find(|entry| entry.key == key)
            .and_then(BodyEntry::profile)
    }

    /// Every profile by key, in catalog order.
    pub fn profiles(&self) -> impl Iterator<Item = (&str, BodyPhysicsProfile)> {
        self.bodies
            .iter()
            .filter_map(|entry| Some((entry.key.as_str(), entry.profile()?)))
    }
}
