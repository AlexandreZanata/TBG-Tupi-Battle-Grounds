//! Assembly and ownership routing for the two-region Origins world.

use std::collections::BTreeMap;

use crate::content::{Catalog, CatalogDigest};
use crate::region::{Form, LoadoutCommand, RideCommand, RiderRules, StableMountRule, WeaponRules};
use crate::{
    AttackCandidate, AttackKind, CharacterId, CharacterReservation, CharacterRevision, ClientSeq,
    CombatAction, ControlLease, DefeatEvent, Direction, EncounterEvent, EntityHandle, IngressOrder,
    MoveProfile, PassageEntry, Position, RegionId, RegionRunId, RegionState, SessionGeneration,
    SimulationRng, StepResult, Tick, WorldId,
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

/// The preview regions have the same durable identifiers on server and client.
pub const fn preview_region_key(region: RegionId) -> Option<&'static str> {
    match region.get() {
        1 => Some("capital"),
        2 => Some("outer-forest"),
        _ => None,
    }
}

struct Profile {
    catalog_key: String,
    movement: MoveProfile,
    max_hp: u16,
}

pub struct WorldState {
    id: WorldId,
    catalog_digest: CatalogDigest,
    catalog_revision: u32,
    regions: BTreeMap<RegionId, RegionState>,
    mount: Profile,
    creature: Profile,
    creature_region: RegionId,
    creature_home: Position,
    next_session: Option<SessionGeneration>,
}

impl WorldState {
    pub fn new(
        id: WorldId,
        catalog: &Catalog,
        activations: [RegionActivation<'_>; 2],
        seed: u64,
    ) -> Result<Self, WorldError> {
        let [first, second] = activations;
        if catalog.regions().len() != activations.len()
            || first.region == second.region
            || first.catalog_key == second.catalog_key
            || first.run == second.run
        {
            return Err(WorldError::InvalidActivation);
        }

        let mut regions = BTreeMap::new();
        let mut creature_region = None;
        let creature = catalog.creature();
        for activation in activations {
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
        for region in world.regions.values_mut() {
            region.configure_forms(forms.clone());
            region.configure_rider(rider.clone());
            region.configure_weapons(weapons.clone());
            region.configure_stable_mounts(stable_mounts.clone());
            let territories = region.definition().territories().to_vec();
            for territory in &territories {
                region.configure_territory(territory)?;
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

    pub fn regions(&self) -> impl Iterator<Item = &RegionState> {
        self.regions.values()
    }

    /// Charge a destination against both occupancy limits before publishing it.
    pub fn reserve_character(
        &mut self,
        region: RegionId,
        character: CharacterId,
    ) -> Result<CharacterReservation, WorldError> {
        self.regions
            .get_mut(&region)
            .ok_or(WorldError::UnknownRegion)?
            .reserve_character(character)
    }

    pub fn release_character_reservation(
        &mut self,
        reservation: CharacterReservation,
    ) -> Result<(), WorldError> {
        self.regions
            .get_mut(&reservation.region)
            .ok_or(WorldError::UnknownRegion)?
            .release_reservation(reservation)
    }

    /// Recheck a previous completed movement step before assigning destination authority.
    pub fn passage_destination(
        &self,
        entry: PassageEntry,
    ) -> Result<PassageDestination, WorldError> {
        let handle = entry.lease.entity();
        if handle.world != self.id {
            return Err(WorldError::WrongRegion);
        }
        let passage = self
            .region(handle.region)
            .ok_or(WorldError::UnknownRegion)?
            .passage_for(entry)?;
        let destination = self
            .regions()
            .find(|region| region.definition().key() == passage.destination_region())
            .ok_or(WorldError::InvalidPassage)?;
        let position = destination
            .definition()
            .spawn_pad_position(passage.destination_pad())
            .filter(|position| {
                destination
                    .definition()
                    .is_walkable(*position, self.mount.movement.half_extent_cm())
            })
            .ok_or(WorldError::InvalidPosition)?;
        Ok(PassageDestination {
            region: destination.id(),
            position,
        })
    }

    pub fn fence_passage(&mut self, entry: PassageEntry) -> Result<(), WorldError> {
        self.owning_region(entry.lease.entity())?
            .fence_passage(entry)
    }

    pub fn resume_passage(&mut self, source: EntityHandle) -> Result<(), WorldError> {
        self.owning_region(source)?.resume_passage(source)
    }

    /// Call after the matching PostgreSQL transfer commits. The destination
    /// reservation is returned when the authoritative view cannot be materialized.
    pub fn move_reserved_character(
        &mut self,
        source: EntityHandle,
        reservation: CharacterReservation,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<(EntityHandle, Option<ControlLease>), (WorldError, CharacterReservation)> {
        if source.world != self.id || source.region == reservation.region {
            return Err((WorldError::WrongRegion, reservation));
        }
        // Hold both region owners exclusively for one synchronous mutation.
        let Some(mut destination) = self.regions.remove(&reservation.region) else {
            return Err((WorldError::UnknownRegion, reservation));
        };
        let result = self
            .regions
            .get_mut(&source.region)
            .ok_or(WorldError::UnknownRegion)
            .and_then(|owner| {
                owner.transfer_to(&mut destination, source, &reservation, revision, position)
            });
        self.regions.insert(destination.id(), destination);
        result.map_err(|error| (error, reservation))
    }

    /// Consume the reservation and publish the character on the same mutation stream.
    pub fn spawn_reserved_character(
        &mut self,
        reservation: CharacterReservation,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<EntityHandle, WorldError> {
        self.spawn_reserved_experienced(reservation, revision, position, 0)
    }

    /// As `spawn_reserved_character`, with stored experience (ADR-0024).
    pub fn spawn_reserved_experienced(
        &mut self,
        reservation: CharacterReservation,
        revision: CharacterRevision,
        position: Position,
        experience: u32,
    ) -> Result<EntityHandle, WorldError> {
        let region = reservation.region;
        let character = reservation.character;
        self.release_character_reservation(reservation)?;
        self.spawn_experienced_character(region, character, revision, position, experience)
    }

    pub fn set_effective_threats(
        &mut self,
        recipient: EntityHandle,
        threats: &[EntityHandle],
    ) -> Result<(), WorldError> {
        self.owning_region(recipient)?
            .set_effective_threats(recipient, threats)
    }

    pub fn spawn_character(
        &mut self,
        region: RegionId,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<EntityHandle, WorldError> {
        self.spawn_experienced_character(region, character, revision, position, 0)
    }

    /// Spawn with stored experience; the matching Evolution form applies at once.
    pub fn spawn_experienced_character(
        &mut self,
        region: RegionId,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
        experience: u32,
    ) -> Result<EntityHandle, WorldError> {
        if self
            .regions
            .values()
            .any(|other| other.character_handle(character).is_some())
        {
            return Err(WorldError::DuplicateCharacter);
        }
        let owner = self
            .regions
            .get_mut(&region)
            .ok_or(WorldError::UnknownRegion)?;
        owner.spawn_character(
            character,
            revision,
            position,
            &self.mount.catalog_key,
            self.mount.movement,
            self.mount.max_hp,
            experience,
        )
    }

    pub fn spawn_creature(&mut self) -> Result<EntityHandle, WorldError> {
        let owner = self
            .regions
            .get_mut(&self.creature_region)
            .ok_or(WorldError::UnknownRegion)?;
        owner.spawn_creature(
            self.creature_home,
            &self.creature.catalog_key,
            self.creature.movement,
            self.creature.max_hp,
        )
    }

    pub fn despawn(&mut self, handle: EntityHandle) -> Result<(), WorldError> {
        self.owning_region(handle)?.despawn(handle)
    }

    /// Call only after the runtime validates the new connection's durable identity.
    pub fn attach_control(&mut self, handle: EntityHandle) -> Result<ControlLease, WorldError> {
        let generation = self.next_session.ok_or(WorldError::CounterExhausted)?;
        let lease = self.owning_region(handle)?.attach(handle, generation)?;
        self.next_session = generation.checked_next();
        Ok(lease)
    }

    /// A stale close fails without detaching the current controller.
    pub fn detach_control(&mut self, lease: ControlLease) -> Result<(), WorldError> {
        self.owning_region(lease.entity())?.detach(lease)
    }

    pub fn enqueue_movement(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        direction: Direction,
    ) -> Result<IngressOrder, WorldError> {
        self.owning_region(lease.entity())?
            .enqueue_movement(lease, client_seq, direction)
    }

    /// ADR-0027: queue a mount or dismount request in movement order.
    pub fn enqueue_ride(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        command: RideCommand,
    ) -> Result<IngressOrder, WorldError> {
        self.owning_region(lease.entity())?
            .enqueue_ride(lease, client_seq, command)
    }

    /// ADR-0030: queue a Hunter's Bag weapon switch or Casa da Montaria mount swap.
    pub fn enqueue_loadout(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        command: LoadoutCommand,
    ) -> Result<IngressOrder, WorldError> {
        self.owning_region(lease.entity())?
            .enqueue_loadout(lease, client_seq, command)
    }

    /// C015-I03. Record a confirmed location revision after the storage worker commits it.
    pub fn confirm_checkpoint(
        &mut self,
        handle: EntityHandle,
        character: CharacterId,
        expected: CharacterRevision,
        committed: CharacterRevision,
    ) -> Result<(), WorldError> {
        self.owning_region(handle)?
            .confirm_checkpoint(handle, character, expected, committed)
    }

    /// Replace a detached lifetime using an authoritative, reconciled location.
    pub fn rehydrate_character(
        &mut self,
        handle: EntityHandle,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<EntityHandle, WorldError> {
        self.owning_region(handle)?
            .rehydrate_character(handle, character, revision, position)
    }

    pub fn step(&mut self, region: RegionId, tick: Tick) -> Result<StepResult, WorldError> {
        self.step_with_attacks(region, tick, &[], &mut |_| false)
    }

    pub fn step_with_attacks(
        &mut self,
        region: RegionId,
        tick: Tick,
        attacks: &[AttackCandidate],
        reserve: &mut dyn FnMut(DefeatEvent) -> bool,
    ) -> Result<StepResult, WorldError> {
        let actions: Vec<CombatAction> = attacks
            .iter()
            .copied()
            .map(|candidate| CombatAction {
                candidate,
                kind: AttackKind::Melee,
            })
            .collect();
        self.step_with_combat(region, tick, &actions, reserve)
    }

    /// Resolve ordered melee strikes and ranged weapon shots on one region tick (ADR-0028).
    pub fn step_with_combat(
        &mut self,
        region: RegionId,
        tick: Tick,
        actions: &[CombatAction],
        reserve: &mut dyn FnMut(DefeatEvent) -> bool,
    ) -> Result<StepResult, WorldError> {
        let mut result = self
            .regions
            .get_mut(&region)
            .ok_or(WorldError::UnknownRegion)?
            .step(tick, actions, reserve)?;
        if region == self.creature_region
            && let Some(due) = self
                .region(region)
                .and_then(RegionState::creature_respawn_due)
            && let Err(error) = self.spawn_creature()
        {
            let (event, pending) = self.creature_spawn_failure(region, error);
            result.encounter_event = Some(event);
            if pending {
                result.oldest_spawn_due_ticks = tick.get().saturating_sub(due.get());
            }
        }
        Ok(result)
    }

    fn creature_spawn_failure(
        &mut self,
        region: RegionId,
        error: WorldError,
    ) -> (EncounterEvent, bool) {
        let event = match error {
            WorldError::EntityCapacity => return (EncounterEvent::SpawnCapacity, true),
            WorldError::CreatureOccupied => return (EncounterEvent::SpawnOccupied, true),
            WorldError::InvalidPosition => EncounterEvent::SpawnInvalidHome,
            WorldError::CounterExhausted => EncounterEvent::SpawnCounterExhausted,
            _ => EncounterEvent::SpawnInvariant,
        };
        if let Some(owner) = self.regions.get_mut(&region) {
            owner.disable_creature_respawn();
        }
        (event, false)
    }

    pub fn expire_detached_combat(&mut self, handle: EntityHandle) -> Result<(), WorldError> {
        self.owning_region(handle)?.expire_detached_combat(handle)
    }

    pub fn respawn_character(
        &mut self,
        handle: EntityHandle,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<(EntityHandle, Option<ControlLease>), WorldError> {
        self.owning_region(handle)?
            .respawn_character(handle, character, revision, position)
    }

    fn owning_region(&mut self, handle: EntityHandle) -> Result<&mut RegionState, WorldError> {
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
            Ok(StableMountRule {
                key: entry.key().to_owned(),
                profile: MoveProfile::new(entry.step_cm(), entry.footprint_half_extent_cm())
                    .ok_or(WorldError::InvalidContent)?,
                max_hp: entry.max_hp(),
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

impl Profile {
    fn new(key: &str, step: i32, footprint: i32, max_hp: u16) -> Result<Self, WorldError> {
        Ok(Self {
            catalog_key: key.to_owned(),
            movement: MoveProfile::new(step, footprint).ok_or(WorldError::InvalidContent)?,
            max_hp,
        })
    }
}
