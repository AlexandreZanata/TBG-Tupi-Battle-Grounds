//! Assembly and ownership routing for the content-driven multi-region Origins world.

mod arena;
mod checkpoint;
mod lifecycle;
#[cfg(test)]
mod mount_experience_tests;
#[cfg(test)]
mod respawn_home_tests;
mod simulation;

pub use arena::ArenaRequest;

use std::collections::{BTreeMap, BTreeSet};

use crate::content::{Catalog, CatalogDigest};
use crate::region::{Form, RiderRules, StableMountRule, WeaponRules};
use crate::{
    EntityHandle, MoveProfile, Position, RegionId, RegionRunId, RegionState, SessionGeneration,
    SimulationRng, WorldId,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorldError {
    InvalidActivation,
    InvalidContent,
    InvalidPosition,
    UnknownRegion,
    WrongRegion,
    DuplicateCharacter,
    CharacterCapacity,
    EntityCapacity,
    InvalidReservation,
    InvalidPassage,
    TransferPending,
    CreatureOccupied,
    NotCharacter,
    NotCreature,
    StaleEntity,
    StaleLease,
    StaleSequence,
    StaleRevision,
    CounterExhausted,
    CommandCapacity,
    UnexpectedTick,
    ViewCapacity,
    /// A mount or dismount request the rules refuse (ADR-0027).
    InvalidRide,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RegionActivation<'a> {
    pub region: RegionId,
    pub catalog_key: &'a str,
    pub run: RegionRunId,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PassageDestination {
    pub region: RegionId,
    pub position: Position,
}

pub(super) struct Profile {
    pub(super) catalog_key: String,
    pub(super) movement: MoveProfile,
    pub(super) max_hp: u16,
}

impl Profile {
    fn new(key: &str, step: i32, footprint: i32, max_hp: u16) -> Result<Self, WorldError> {
        Ok(Self {
            catalog_key: key.to_owned(),
            movement: MoveProfile::new(step, footprint).ok_or(WorldError::InvalidContent)?,
            max_hp,
        })
    }
}

pub struct WorldState {
    pub(super) id: WorldId,
    catalog_digest: CatalogDigest,
    catalog_revision: u32,
    pub(super) regions: BTreeMap<RegionId, RegionState>,
    pub(super) mount: Profile,
    pub(super) creature: Profile,
    pub(super) creature_region: RegionId,
    pub(super) creature_home: Position,
    pub(super) next_session: Option<SessionGeneration>,
}

impl WorldState {
    /// Activates the baseline two-region preview world.
    pub fn new(
        id: WorldId,
        catalog: &Catalog,
        activations: [RegionActivation<'_>; 2],
        seed: u64,
    ) -> Result<Self, WorldError> {
        Self::with_regions(id, catalog, &activations, seed)
    }

    /// Activates every region declared in the catalog (content-driven maps, `>= 2` regions).
    pub fn with_regions(
        id: WorldId,
        catalog: &Catalog,
        activations: &[RegionActivation<'_>],
        seed: u64,
    ) -> Result<Self, WorldError> {
        if activations.len() < 2 || catalog.regions().len() != activations.len() {
            return Err(WorldError::InvalidActivation);
        }
        let mut seen_ids = BTreeSet::new();
        let mut seen_keys = BTreeSet::new();
        let mut seen_runs = BTreeSet::new();
        for activation in activations {
            if catalog.region_id(activation.catalog_key) != Some(activation.region)
                || !seen_ids.insert(activation.region)
                || !seen_keys.insert(activation.catalog_key)
                || !seen_runs.insert(activation.run)
            {
                return Err(WorldError::InvalidActivation);
            }
        }

        let mut regions = BTreeMap::new();
        let mut creature_region = None;
        let creature = catalog.creature();
        for &activation in activations {
            let definition = catalog
                .region(activation.catalog_key)
                .ok_or(WorldError::InvalidActivation)?;
            let mut region_seed = SimulationRng::new(seed ^ activation.region.get());
            let region = RegionState::new(
                id,
                activation.region,
                activation.run,
                definition.clone(),
                region_seed.next_u64(),
                catalog.attack().tuning(),
            );
            if definition.key() == creature.region_key() {
                creature_region = Some(activation.region);
            }
            regions.insert(activation.region, region);
        }
        let creature_region = creature_region.ok_or(WorldError::InvalidContent)?;
        let creature_home = regions
            .get(&creature_region)
            .and_then(|region| {
                region
                    .definition()
                    .spawn_pad_position(creature.home_pad_key())
            })
            .ok_or(WorldError::InvalidContent)?;
        let mount = catalog.mount();
        let mut world = Self {
            id,
            catalog_digest: catalog.digest(),
            catalog_revision: catalog.revision(),
            regions,
            mount: Profile::new(
                mount.key(),
                mount.step_cm(),
                mount.footprint_half_extent_cm(),
                mount.max_hp(),
            )?,
            creature: Profile::new(
                creature.key(),
                creature.step_cm(),
                creature.footprint_half_extent_cm(),
                creature.max_hp(),
            )?,
            creature_region,
            creature_home,
            next_session: Some(SessionGeneration::FIRST),
        };
        world
            .regions
            .get_mut(&creature_region)
            .ok_or(WorldError::InvalidContent)?
            .configure_encounter(creature_home, creature.tuning());
        world.spawn_creature()?;
        let forms = forms(catalog)?;
        let rider = rider_rules(catalog)?;
        let weapons = weapon_rules(catalog);
        let stable_mounts = stable_mount_rules(catalog)?;
        let red_zones_enabled = catalog
            .lawless()
            .map_or(true, |cfg| cfg.flags.red_zones_enabled);
        for region in world.regions.values_mut() {
            region.configure_lawless(red_zones_enabled);
            region.configure_farmers()?;
            region.configure_forms(forms.clone());
            region.configure_rider(rider.clone());
            region.configure_weapons(weapons.clone());
            region.configure_stable_mounts(stable_mounts.clone());
            region.configure_mount_rules(crate::region::MountGrowth::from_catalog(catalog));
            region.configure_running(catalog.mount().running().copied());
            if let Some(physics) = catalog.physics() {
                region.configure_contact(physics, catalog.mount().rider().key());
            }
            let territories = region.definition().territories().to_vec();
            for territory in &territories {
                region.configure_territory(territory, catalog.genetics())?;
            }
        }
        Ok(world)
    }

    pub const fn catalog_digest(&self) -> CatalogDigest {
        self.catalog_digest
    }

    pub const fn catalog_revision(&self) -> u32 {
        self.catalog_revision
    }

    pub fn region(&self, region: RegionId) -> Option<&RegionState> {
        self.regions.get(&region)
    }

    /// Test-only: reach into one region's authority.
    #[cfg(test)]
    pub(crate) fn region_mut_for_test(&mut self, region: RegionId) -> &mut RegionState {
        self.regions.get_mut(&region).unwrap()
    }

    pub fn regions(&self) -> impl Iterator<Item = &RegionState> {
        self.regions.values()
    }

    pub(super) fn owning_region(
        &mut self,
        handle: EntityHandle,
    ) -> Result<&mut RegionState, WorldError> {
        if handle.world != self.id {
            return Err(WorldError::WrongRegion);
        }
        self.regions
            .get_mut(&handle.region)
            .ok_or(WorldError::UnknownRegion)
    }
}

/// Starter ranged weapon + Hunter's Bag arsenal rules (ADR-0028, ADR-0030).
fn weapon_rules(catalog: &Catalog) -> Vec<WeaponRules> {
    catalog
        .mount()
        .weapons()
        .into_iter()
        .map(|weapon| WeaponRules {
            range_cm: weapon.range_cm(),
            damage_hp: weapon.damage_hp(),
            cooldown_ticks: weapon.cooldown_ticks(),
            reload_ticks: weapon.reload_ticks(),
        })
        .collect()
}

/// Unlocked dinosaur mounts selectable at Casa da Montaria (ADR-0030).
fn stable_mount_rules(catalog: &Catalog) -> Result<Vec<StableMountRule>, WorldError> {
    catalog
        .mount()
        .stable_mounts()
        .iter()
        .map(|entry| {
            let stages = entry.evolution().iter().map(|stage| {
                (
                    stage.key(),
                    stage.experience(),
                    stage.footprint_half_extent_cm(),
                    stage.max_hp(),
                )
            });
            let line = std::iter::once((
                entry.key(),
                0,
                entry.footprint_half_extent_cm(),
                entry.max_hp(),
            ))
            .chain(stages);
            Ok(StableMountRule {
                key: entry.key().to_owned(),
                forms: line
                    .map(|(key, experience, extent, max_hp)| {
                        Ok(Form {
                            key: key.to_owned(),
                            experience,
                            profile: MoveProfile::new(entry.step_cm(), extent)
                                .ok_or(WorldError::InvalidContent)?,
                            max_hp,
                        })
                    })
                    .collect::<Result<_, WorldError>>()?,
            })
        })
        .collect()
}

/// The rider on foot (ADR-0027).
fn rider_rules(catalog: &Catalog) -> Result<RiderRules, WorldError> {
    let rider = catalog.mount().rider();
    Ok(RiderRules {
        key: rider.key().to_owned(),
        profile: MoveProfile::new(rider.step_cm(), rider.footprint_half_extent_cm())
            .ok_or(WorldError::InvalidContent)?,
        range_cm: rider.mount_range_cm(),
        mount_ticks: rider.mount_ticks(),
        dismount_ticks: rider.dismount_ticks(),
        offset_cm: rider.dismount_offset_cm(),
        mounted_aim_rear_permille: rider.mounted_aim_rear_permille(),
    })
}

/// The base mount followed by its Evolution forms (ADR-0024).
fn forms(catalog: &Catalog) -> Result<Vec<Form>, WorldError> {
    let mount = catalog.mount();
    let base = Form {
        key: mount.key().to_owned(),
        experience: 0,
        profile: MoveProfile::new(mount.step_cm(), mount.footprint_half_extent_cm())
            .ok_or(WorldError::InvalidContent)?,
        max_hp: mount.max_hp(),
    };
    let mut forms = vec![base];
    for stage in mount.evolution() {
        forms.push(Form {
            key: stage.key().to_owned(),
            experience: stage.experience(),
            profile: MoveProfile::new(mount.step_cm(), stage.footprint_half_extent_cm())
                .ok_or(WorldError::InvalidContent)?,
            max_hp: stage.max_hp(),
        });
    }
    Ok(forms)
}
