//! The single mutation stream for a fixed-step region and its committed AOI.

mod combat;
mod encounter;
mod fauna;
mod loadout;
mod progression;
mod riding;

pub(crate) use combat::WeaponRules;
pub use encounter::EncounterEvent;
pub use loadout::LoadoutCommand;
pub(crate) use loadout::StableMountRule;
pub(crate) use progression::Form;
pub use riding::RideCommand;
pub(crate) use riding::RiderRules;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::collision::{BodyCollider, CollisionCategory, sweep_and_slide};
use crate::combat::Vitals;
use crate::content::{AttackTuning, CreatureTuning, PassageDefinition, RegionDefinition};
use crate::entity::{Character, Entity, EntityKind, Riding};
use crate::spatial::{ENTER_RADIUS_CM, EXIT_RADIUS_CM, SpatialIndex, in_radius};
use crate::{
    AttackResult, CharacterId, CharacterRevision, ClientSeq, CombatAction, ControlLease,
    CreatureLifetime, DefeatEvent, Direction, EntityGeneration, EntityHandle, EntityId, EntityView,
    Facing, IngressOrder, MovePose, MoveProfile, Position, RegionId, RegionRunId,
    SessionGeneration, SimulationRng, SpawnOrdinal, Tick, WorldError, WorldId,
};

pub const MAX_CHARACTERS_PER_REGION: usize = 64;
pub const MAX_ENTITIES_PER_REGION: usize = 128;
const MAX_PENDING_PER_LEASE: usize = 8;
const MAX_PENDING_PER_REGION: usize = MAX_CHARACTERS_PER_REGION * MAX_PENDING_PER_LEASE;
const MAX_APPLIED_PER_LEASE: usize = 2;

/// A destination slot held by one world and one run of its region.
#[must_use = "release the slot or consume it by spawning the reserved character"]
#[derive(Debug, Eq, PartialEq)]
pub struct CharacterReservation {
    world: WorldId,
    pub(crate) region: RegionId,
    run: RegionRunId,
    pub(crate) character: CharacterId,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MovementResult {
    pub lease: ControlLease,
    pub client_seq: ClientSeq,
    pub ingress: IngressOrder,
    pub resolution: Result<(), WorldError>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct StepResult {
    pub tick: Tick,
    pub movement_results: Vec<MovementResult>,
    pub passage_entries: Vec<PassageEntry>,
    pub attack_results: Vec<AttackResult>,
    pub defeats: Vec<DefeatEvent>,
    pub encounter_event: Option<EncounterEvent>,
    pub oldest_spawn_due_ticks: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PassageEntry {
    pub lease: ControlLease,
    passage: usize,
}

#[derive(Clone)]
struct PendingMove {
    lease: ControlLease,
    client_seq: ClientSeq,
    ingress: IngressOrder,
    direction: Direction,
    /// A mount or dismount request rides the same ordered queue (ADR-0027).
    ride: Option<RideCommand>,
    /// A weapon or stable-mount loadout switch rides the same ordered queue (ADR-0030).
    loadout: Option<LoadoutCommand>,
}

pub struct RegionState {
    world: WorldId,
    id: RegionId,
    run: RegionRunId,
    definition: RegionDefinition,
    tick: Tick,
    rng: SimulationRng,
    next_entity: Option<EntityId>,
    next_ingress: Option<IngressOrder>,
    next_spawn: Option<SpawnOrdinal>,
    entities: BTreeMap<EntityId, Entity>,
    reusable_generations: BTreeMap<EntityId, EntityGeneration>,
    spatial: SpatialIndex,
    characters: BTreeMap<CharacterId, EntityHandle>,
    reservations: BTreeSet<CharacterId>,
    threats: BTreeMap<EntityHandle, Vec<EntityHandle>>,
    pending: VecDeque<PendingMove>,
    attack: AttackTuning,
    encounter: Option<encounter::Encounter>,
    territories: Vec<fauna::Territory>,
    forms: Vec<Form>,
    rider: Option<RiderRules>,
    weapons: Vec<WeaponRules>,
    stable_mounts: Vec<StableMountRule>,
}

impl RegionState {
    pub(crate) fn new(
        world: WorldId,
        id: RegionId,
        run: RegionRunId,
        definition: RegionDefinition,
        seed: u64,
        attack: AttackTuning,
    ) -> Self {
        Self {
            world,
            id,
            run,
            definition,
            tick: Tick::ZERO,
            rng: SimulationRng::new(seed),
            next_entity: Some(EntityId::FIRST),
            next_ingress: Some(IngressOrder::FIRST),
            next_spawn: Some(SpawnOrdinal::FIRST),
            entities: BTreeMap::new(),
            reusable_generations: BTreeMap::new(),
            spatial: SpatialIndex::default(),
            characters: BTreeMap::new(),
            reservations: BTreeSet::new(),
            threats: BTreeMap::new(),
            pending: VecDeque::new(),
            attack,
            encounter: None,
            territories: Vec::new(),
            forms: Vec::new(),
            rider: None,
            weapons: Vec::new(),
            stable_mounts: Vec::new(),
        }
    }

    pub(crate) fn configure_encounter(&mut self, home: Position, tuning: CreatureTuning) {
        self.encounter = Some(encounter::Encounter::new(home, tuning, self.tick));
    }

    pub const fn id(&self) -> RegionId {
        self.id
    }

    pub const fn tick(&self) -> Tick {
        self.tick
    }

    pub const fn rng_state(&self) -> u64 {
        self.rng.state()
    }

    pub fn definition(&self) -> &RegionDefinition {
        &self.definition
    }

    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    pub fn reserved_character_count(&self) -> usize {
        self.reservations.len()
    }

    pub(crate) fn reserve_character(
        &mut self,
        character: CharacterId,
    ) -> Result<CharacterReservation, WorldError> {
        if self.characters.contains_key(&character) || self.reservations.contains(&character) {
            return Err(WorldError::DuplicateCharacter);
        }
        self.check_character_capacity()?;
        self.check_entity_capacity()?;
        self.reservations.insert(character);
        Ok(CharacterReservation {
            world: self.world,
            region: self.id,
            run: self.run,
            character,
        })
    }

    pub(crate) fn release_reservation(
        &mut self,
        reservation: CharacterReservation,
    ) -> Result<(), WorldError> {
        self.check_reservation(&reservation)?;
        self.reservations.remove(&reservation.character);
        Ok(())
    }

    fn check_reservation(&self, reservation: &CharacterReservation) -> Result<(), WorldError> {
        if reservation.world == self.world
            && reservation.region == self.id
            && reservation.run == self.run
            && self.reservations.contains(&reservation.character)
        {
            Ok(())
        } else {
            Err(WorldError::InvalidReservation)
        }
    }

    fn check_character_capacity(&self) -> Result<(), WorldError> {
        if self.characters.len() + self.reservations.len() >= MAX_CHARACTERS_PER_REGION {
            return Err(WorldError::CharacterCapacity);
        }
        Ok(())
    }

    fn check_entity_capacity(&self) -> Result<(), WorldError> {
        if self.entities.len() + self.reservations.len() >= MAX_ENTITIES_PER_REGION {
            return Err(WorldError::EntityCapacity);
        }
        Ok(())
    }

    pub fn creature_handle(&self) -> Option<EntityHandle> {
        self.entities.values().find_map(|entity| {
            matches!(entity.kind, EntityKind::Creature(_)).then_some(entity.handle)
        })
    }

    pub fn occupants(&self, cell: crate::Cell) -> impl Iterator<Item = EntityHandle> + '_ {
        self.spatial.occupants(cell)
    }

    pub fn character_handle(&self, character: CharacterId) -> Option<EntityHandle> {
        self.characters.get(&character).copied()
    }

    pub fn character_revision(&self, actor: EntityHandle) -> Result<CharacterRevision, WorldError> {
        Ok(self.entity(actor)?.character()?.revision)
    }

    pub fn creature_lifetime(&self, actor: EntityHandle) -> Result<CreatureLifetime, WorldError> {
        match self.entity(actor)?.kind {
            EntityKind::Creature(lifetime) => Ok(lifetime),
            _ => Err(WorldError::NotCreature),
        }
    }

    pub fn entity_view(&self, handle: EntityHandle) -> Result<EntityView<'_>, WorldError> {
        Ok(self.entity(handle)?.view(self.tick))
    }

    /// Effective action relationships supplied by the authoritative rules.
    pub fn effective_threats(&self, recipient: EntityHandle) -> &[EntityHandle] {
        self.threats.get(&recipient).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn set_effective_threats(
        &mut self,
        recipient: EntityHandle,
        threats: &[EntityHandle],
    ) -> Result<(), WorldError> {
        self.entity(recipient)?.character()?;
        if threats.len() > MAX_ENTITIES_PER_REGION {
            return Err(WorldError::ViewCapacity);
        }
        let unique = threats.iter().copied().collect::<BTreeSet<_>>();
        for &threat in &unique {
            self.entity(threat)?;
        }
        if unique.is_empty() {
            self.threats.remove(&recipient);
        } else {
            self.threats.insert(recipient, unique.into_iter().collect());
        }
        Ok(())
    }

    /// Produces the complete membership of one committed view.
    /// The caller supplies previous membership for this epoch and trusted mandatory relevance.
    pub fn project_view(
        &self,
        recipient: EntityHandle,
        previous: &[EntityHandle],
        required: &[EntityHandle],
    ) -> Result<Vec<EntityView<'_>>, WorldError> {
        if previous.len() > MAX_ENTITIES_PER_REGION || required.len() > MAX_ENTITIES_PER_REGION {
            return Err(WorldError::ViewCapacity);
        }
        let entity = self.entity(recipient)?;
        entity.character()?;
        let center = entity.pose.position;
        let retained: BTreeSet<_> = previous.iter().copied().collect();
        let mut visible = BTreeSet::from([recipient]);
        for handle in self.spatial.candidates(center) {
            let radius = if retained.contains(&handle) {
                EXIT_RADIUS_CM
            } else {
                ENTER_RADIUS_CM
            };
            if in_radius(center, self.entity(handle)?.pose.position, radius) {
                visible.insert(handle);
            }
        }
        visible.extend(required.iter().copied());
        if let Some(threat) = self.creature_threat(recipient) {
            visible.insert(threat);
        }
        if visible.len() > MAX_ENTITIES_PER_REGION {
            return Err(WorldError::ViewCapacity);
        }
        visible
            .into_iter()
            .map(|handle| self.entity_view(handle))
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn_character(
        &mut self,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
        content_key: &str,
        profile: MoveProfile,
        max_hp: u16,
        experience: u32,
    ) -> Result<EntityHandle, WorldError> {
        if self.characters.contains_key(&character) || self.reservations.contains(&character) {
            return Err(WorldError::DuplicateCharacter);
        }
        self.check_character_capacity()?;
        let mut actor = Character::new(character, revision);
        actor.experience = experience;
        let handle = self.spawn(
            EntityKind::Character(actor),
            position,
            content_key,
            profile,
            max_hp,
        )?;
        self.characters.insert(character, handle);
        self.evolve_characters();
        Ok(handle)
    }

    pub(crate) fn spawn_creature(
        &mut self,
        position: Position,
        content_key: &str,
        profile: MoveProfile,
        max_hp: u16,
    ) -> Result<EntityHandle, WorldError> {
        if self.creature_handle().is_some() {
            return Err(WorldError::CreatureOccupied);
        }
        let ordinal = self.next_spawn.ok_or(WorldError::CounterExhausted)?;
        i64::try_from(ordinal.get()).map_err(|_| WorldError::CounterExhausted)?;
        let lifetime = CreatureLifetime {
            region_run: self.run,
            ordinal,
        };
        let handle = self.spawn(
            EntityKind::Creature(lifetime),
            position,
            content_key,
            profile,
            max_hp,
        )?;
        self.next_spawn = ordinal.checked_next();
        if let Some(encounter) = self.encounter.as_mut() {
            encounter.spawned(handle, self.tick);
        }
        Ok(handle)
    }

    fn spawn(
        &mut self,
        kind: EntityKind,
        position: Position,
        content_key: &str,
        profile: MoveProfile,
        max_hp: u16,
    ) -> Result<EntityHandle, WorldError> {
        self.check_entity_capacity()?;
        if !self
            .definition
            .is_walkable(position, profile.half_extent_cm())
        {
            return Err(WorldError::InvalidPosition);
        }
        let handle = self.allocate_handle()?;
        self.spatial.insert(handle, position);
        self.entities.insert(
            handle.id,
            Entity {
                handle,
                kind,
                pose: MovePose {
                    position,
                    facing: Facing::North,
                },
                content_key: content_key.to_owned(),
                profile,
                vitals: Vitals::new(max_hp),
                action: crate::EntityAction::None,
                action_until: Tick::ZERO,
                reload_until: Tick::ZERO,
                action_seq: 0,
            },
        );
        Ok(handle)
    }

    fn allocate_handle(&mut self) -> Result<EntityHandle, WorldError> {
        let (id, generation) = if let Some(reusable) = self.reusable_generations.pop_first() {
            reusable
        } else {
            let id = self.next_entity.ok_or(WorldError::CounterExhausted)?;
            self.next_entity = id.checked_next();
            (id, EntityGeneration::FIRST)
        };
        Ok(EntityHandle {
            world: self.world,
            region: self.id,
            id,
            generation,
        })
    }

    pub(crate) fn despawn(&mut self, handle: EntityHandle) -> Result<(), WorldError> {
        let entity = self.entity(handle)?;
        let character = entity.character().ok().map(|actor| actor.id);
        // A rider's parked mount leaves with it (ADR-0027).
        if let Some(mount) = entity
            .character()
            .ok()
            .and_then(|actor| actor.riding.parked())
        {
            let _ = self.despawn(mount);
        }
        let entity = self.entity(handle)?;
        self.spatial.remove(handle, entity.pose.position);
        self.entities.remove(&handle.id);
        if let Some(character) = character {
            self.characters.remove(&character);
        }
        self.clear_threats(handle);
        if let Some(generation) = handle.generation.checked_next() {
            self.reusable_generations.insert(handle.id, generation);
        }
        Ok(())
    }

    fn clear_threats(&mut self, handle: EntityHandle) {
        self.threats.remove(&handle);
        self.threats.retain(|_, threats| {
            threats.retain(|threat| *threat != handle);
            !threats.is_empty()
        });
    }

    pub(crate) fn rehydrate_character(
        &mut self,
        handle: EntityHandle,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<EntityHandle, WorldError> {
        let entity = self.entity(handle)?;
        let actor = entity.character()?;
        if actor.id != character {
            return Err(WorldError::StaleEntity);
        }
        if actor.lease.is_some() {
            return Err(WorldError::StaleLease);
        }
        if revision < actor.revision {
            return Err(WorldError::StaleRevision);
        }
        if !self
            .definition
            .is_walkable(position, entity.profile.half_extent_cm())
        {
            return Err(WorldError::InvalidPosition);
        }
        let replacement = EntityHandle {
            generation: handle
                .generation
                .checked_next()
                .ok_or(WorldError::CounterExhausted)?,
            ..handle
        };
        let from = entity.pose.position;
        let experience = actor.experience;
        let weapon_id = actor.weapon_id;
        let mount_key = actor.mount_key.clone();
        let entity = self.entity_mut(handle)?;
        // C018-I02/I03. Replace the old public lifetime only once every
        // rehydration precondition is known to hold.
        entity.handle = replacement;
        let mut actor = Character::new(character, revision);
        actor.experience = experience;
        actor.weapon_id = weapon_id;
        actor.mount_key = mount_key;
        entity.kind = EntityKind::Character(actor);
        entity.pose = MovePose {
            position,
            facing: Facing::North,
        };
        self.spatial.remove(handle, from);
        self.spatial.insert(replacement, position);
        self.characters.insert(character, replacement);
        self.clear_threats(handle);
        Ok(replacement)
    }

    pub(crate) fn attach(
        &mut self,
        handle: EntityHandle,
        generation: SessionGeneration,
    ) -> Result<ControlLease, WorldError> {
        let run = self.run;
        let actor = self.entity_mut(handle)?.character_mut()?;
        let lease = ControlLease::new(handle, actor.id, generation, run);
        actor.replace_control(Some(lease));
        Ok(lease)
    }

    pub(crate) fn detach(&mut self, lease: ControlLease) -> Result<(), WorldError> {
        let actor = self.current_actor(lease)?;
        actor.replace_control(None);
        Ok(())
    }

    pub(crate) fn passage_for(
        &self,
        entry: PassageEntry,
    ) -> Result<&PassageDefinition, WorldError> {
        let entity = self.entity(entry.lease.entity())?;
        let actor = entity.character()?;
        actor.verify(entry.lease)?;
        if actor.passage_fenced {
            return Err(WorldError::TransferPending);
        }
        self.definition
            .passages()
            .get(entry.passage)
            .filter(|passage| passage.trigger().contains(entity.pose.position))
            .ok_or(WorldError::InvalidPassage)
    }

    pub(crate) fn fence_passage(&mut self, entry: PassageEntry) -> Result<(), WorldError> {
        self.passage_for(entry)?;
        if !self
            .entity(entry.lease.entity())?
            .vitals
            .passage_allowed(self.tick)
        {
            return Err(WorldError::TransferPending);
        }
        let actor = self.current_actor(entry.lease)?;
        actor.passage_fenced = true;
        actor.held_direction = Direction::NEUTRAL;
        Ok(())
    }

    pub(crate) fn resume_passage(&mut self, handle: EntityHandle) -> Result<(), WorldError> {
        let actor = self.entity_mut(handle)?.character_mut()?;
        actor.passage_fenced = false;
        Ok(())
    }

    pub(crate) fn transfer_to(
        &mut self,
        destination: &mut Self,
        source: EntityHandle,
        reservation: &CharacterReservation,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<(EntityHandle, Option<ControlLease>), WorldError> {
        destination.check_reservation(reservation)?;
        let entity = self.entity(source)?;
        let actor = entity.character()?;
        if actor.id != reservation.character || !actor.passage_fenced {
            return Err(WorldError::InvalidPassage);
        }
        if actor.revision.checked_next() != Some(revision) {
            return Err(WorldError::StaleRevision);
        }
        if !destination
            .definition
            .is_walkable(position, entity.profile.half_extent_cm())
        {
            return Err(WorldError::InvalidPosition);
        }
        let profile = entity.profile;
        let content_key = entity.content_key.clone();
        let character = actor.id;
        let mut vitals = entity.vitals;
        vitals.next_attack = Tick::ZERO;
        vitals.locked_until = Tick::ZERO;
        let connection = actor.lease.map(ControlLease::binding);
        let arrival = destination.allocate_handle()?;
        let lease = connection.map(|binding| {
            ControlLease::new(arrival, character, binding.generation(), destination.run)
        });
        let source_actor = self.entity(source)?.character()?;
        let experience = source_actor.experience;
        let weapon_id = source_actor.weapon_id;
        let mount_key = source_actor.mount_key.clone();
        let mut actor = Character::new(character, revision);
        actor.replace_control(lease);
        actor.experience = experience;
        actor.weapon_id = weapon_id;
        actor.mount_key = mount_key;

        // C017-I07. Validate and allocate before removing the source. Only
        // insert the destination after its source is absent.
        if let Err(error) = self.despawn(source) {
            destination
                .reusable_generations
                .insert(arrival.id, arrival.generation);
            return Err(error);
        }
        destination.reservations.remove(&character);
        destination.characters.insert(character, arrival);
        destination.spatial.insert(arrival, position);
        destination.entities.insert(
            arrival.id,
            Entity {
                handle: arrival,
                kind: EntityKind::Character(actor),
                pose: MovePose {
                    position,
                    facing: Facing::North,
                },
                content_key,
                profile,
                vitals,
                action: crate::EntityAction::None,
                action_until: Tick::ZERO,
                reload_until: Tick::ZERO,
                action_seq: 0,
            },
        );
        Ok((arrival, lease))
    }

    pub(crate) fn enqueue_movement(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        direction: Direction,
    ) -> Result<IngressOrder, WorldError> {
        self.enqueue_input(lease, client_seq, direction, None, None)
    }

    /// ADR-0027: mount and dismount requests share the movement order.
    pub(crate) fn enqueue_ride(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        command: RideCommand,
    ) -> Result<IngressOrder, WorldError> {
        self.enqueue_input(lease, client_seq, Direction::NEUTRAL, Some(command), None)
    }

    /// ADR-0030: weapon & stable-mount switches share the ordered input queue.
    pub(crate) fn enqueue_loadout(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        command: LoadoutCommand,
    ) -> Result<IngressOrder, WorldError> {
        self.enqueue_input(lease, client_seq, Direction::NEUTRAL, None, Some(command))
    }

    fn enqueue_input(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        direction: Direction,
        ride: Option<RideCommand>,
        loadout: Option<LoadoutCommand>,
    ) -> Result<IngressOrder, WorldError> {
        let ingress = self.next_ingress.ok_or(WorldError::CounterExhausted)?;
        let entity = self.entity(lease.entity())?;
        let actor = entity.character()?;
        actor.verify(lease)?;
        if actor.passage_fenced || entity.vitals.hp == 0 {
            return Err(WorldError::TransferPending);
        }
        if actor.latest_enqueued.is_some_and(|last| client_seq <= last) {
            return Err(WorldError::StaleSequence);
        }
        if self.pending.len() >= MAX_PENDING_PER_REGION
            || self
                .pending
                .iter()
                .filter(|item| item.lease == lease)
                .count()
                >= MAX_PENDING_PER_LEASE
        {
            return Err(WorldError::CommandCapacity);
        }
        self.current_actor(lease)?.latest_enqueued = Some(client_seq);
        self.pending.push_back(PendingMove {
            lease,
            client_seq,
            ingress,
            direction,
            ride,
            loadout,
        });
        self.next_ingress = ingress.checked_next();
        Ok(ingress)
    }

    pub(crate) fn confirm_checkpoint(
        &mut self,
        handle: EntityHandle,
        character: CharacterId,
        expected: CharacterRevision,
        committed: CharacterRevision,
    ) -> Result<(), WorldError> {
        let actor = self.entity_mut(handle)?.character_mut()?;
        if actor.id != character {
            return Err(WorldError::StaleEntity);
        }
        if actor.revision != expected || expected.checked_next() != Some(committed) {
            return Err(WorldError::StaleRevision);
        }
        actor.revision = committed;
        Ok(())
    }

    pub(crate) fn step(
        &mut self,
        tick: Tick,
        actions: &[CombatAction],
        reserve: &mut dyn FnMut(DefeatEvent) -> bool,
    ) -> Result<StepResult, WorldError> {
        if self.tick.checked_next() != Some(tick) {
            return Err(WorldError::UnexpectedTick);
        }
        if actions.len() > MAX_PENDING_PER_REGION {
            return Err(WorldError::CommandCapacity);
        }
        let movement_results = self.apply_movement_inputs();
        let passage_entries = self.integrate_movement();
        self.advance_riding();
        let encounter_event = self.advance_creature(tick);
        self.advance_fauna(tick);
        let (attack_results, defeats) = self.resolve_combat(tick, actions, reserve);
        self.evolve_characters();
        self.tick = tick;
        Ok(StepResult {
            tick,
            movement_results,
            passage_entries,
            attack_results,
            defeats,
            encounter_event,
            oldest_spawn_due_ticks: 0,
        })
    }

    fn apply_movement_inputs(&mut self) -> Vec<MovementResult> {
        let mut results = Vec::new();
        let mut applied = BTreeMap::new();
        for _ in 0..self.pending.len() {
            let Some(input) = self.pending.pop_front() else {
                break;
            };
            let count = applied.entry(input.lease.entity()).or_insert(0);
            let defeated = self
                .entity(input.lease.entity())
                .is_ok_and(|entity| entity.vitals.hp == 0);
            let resolution = match self.current_actor(input.lease) {
                Ok(actor) if actor.passage_fenced || defeated => Err(WorldError::TransferPending),
                Ok(_) if *count >= MAX_APPLIED_PER_LEASE => {
                    self.pending.push_back(input);
                    continue;
                }
                Ok(actor) => {
                    *count += 1;
                    if input.ride.is_none() && input.loadout.is_none() {
                        actor.held_direction = input.direction;
                    }
                    Ok(())
                }
                Err(error) => Err(error),
            };
            let resolution = match (resolution, input.ride, input.loadout) {
                (Ok(()), Some(command), _) => self.begin_ride(input.lease.entity(), command),
                (Ok(()), None, Some(command)) => self.apply_loadout(input.lease.entity(), command),
                (resolution, _, _) => resolution,
            };
            results.push(MovementResult {
                lease: input.lease,
                client_seq: input.client_seq,
                ingress: input.ingress,
                resolution,
            });
        }
        results
    }

    fn integrate_movement(&mut self) -> Vec<PassageEntry> {
        let mut entries = Vec::new();
        // Collect character handles in deterministic entity_id order so each mover
        // queries the live SpatialIndex for nearby blocking bodies (MOTION08-09).
        let movers: Vec<EntityHandle> = self
            .entities
            .values()
            .filter_map(|entity| {
                let EntityKind::Character(actor) = &entity.kind else {
                    return None;
                };
                (!actor.passage_fenced && entity.vitals.hp > 0 && actor.riding.moving())
                    .then_some(entity.handle)
            })
            .collect();

        for handle in movers {
            let Ok((old_pose, profile, direction, category, lease_if_mounted)) =
                self.entity(handle).and_then(|entity| {
                    let actor = entity.character()?;
                    let cat = if actor.riding == Riding::Mounted {
                        CollisionCategory::MountedPlayer
                    } else {
                        CollisionCategory::OnFootPlayer
                    };
                    Ok((
                        entity.pose,
                        entity.profile,
                        actor.held_direction,
                        cat,
                        actor.lease.filter(|_| actor.riding == Riding::Mounted),
                    ))
                })
            else {
                continue;
            };
            let old_position = old_pose.position;
            let neighbors = self.blocking_neighbors(handle, old_position, 260);
            let allow_escape = self.in_anti_blocking_zone(old_position);
            let next_pose = sweep_and_slide(
                &self.definition,
                old_pose,
                profile,
                direction,
                category,
                &neighbors,
                allow_escape,
            );
            if let Ok(entity) = self.entity_mut(handle) {
                entity.pose = next_pose;
            }
            self.spatial
                .update(handle, old_position, next_pose.position);
            // ADR-0027: only a mounted character uses a passage.
            let Some(lease) = lease_if_mounted else {
                continue;
            };
            if old_position != next_pose.position
                && let Some(passage) = self.definition.passages().iter().position(|passage| {
                    let trigger = passage.trigger();
                    !trigger.contains(old_position) && trigger.contains(next_pose.position)
                })
            {
                entries.push(PassageEntry { lease, passage });
            }
        }
        entries
    }

    /// Nearby live blocking entity colliders from the spatial broad-phase (MOTION08).
    pub(super) fn blocking_neighbors(
        &self,
        exclude: EntityHandle,
        center: Position,
        radius_cm: i32,
    ) -> Vec<BodyCollider> {
        let mut out = Vec::with_capacity(8);
        for candidate in self.spatial.nearby(center, radius_cm) {
            if candidate == exclude {
                continue;
            }
            let Ok(entity) = self.entity(candidate) else {
                continue;
            };
            if entity.vitals.hp == 0 {
                continue;
            }
            let category = match &entity.kind {
                EntityKind::Character(actor) => {
                    // Disconnected characters waiting in disconnect grace do not
                    // hard-block live players, preventing disconnect grief-blocking.
                    if actor.lease.is_none() {
                        continue;
                    }
                    match actor.riding {
                        Riding::Mounted | Riding::Dismounting { .. } => {
                            CollisionCategory::MountedPlayer
                        }
                        Riding::OnFoot { .. } | Riding::Mounting { .. } => {
                            CollisionCategory::OnFootPlayer
                        }
                    }
                }
                EntityKind::ParkedMount => CollisionCategory::ParkedMount,
                EntityKind::Fauna(_) => CollisionCategory::FarmCreature,
                EntityKind::Creature(_) => CollisionCategory::HostileCreature,
            };
            out.push(BodyCollider {
                center: entity.pose.position,
                radius_cm: entity.profile.half_extent_cm(),
                category,
            });
        }
        out
    }

    /// Chokepoint safeguard: passages, arrival pads, and Casa da Montaria yard
    /// allow overlap separation so crowds never deadlock key settlement areas.
    fn in_anti_blocking_zone(&self, at: Position) -> bool {
        if self
            .definition
            .passages()
            .iter()
            .any(|passage| passage.trigger().contains(at))
        {
            return true;
        }
        if self
            .definition
            .stable()
            .is_some_and(|stable| stable.contains(at))
        {
            return true;
        }
        self.definition.arrival_positions().iter().any(|pad| {
            (i64::from(at.x_cm) - i64::from(pad.x_cm)).abs() <= 140
                && (i64::from(at.z_cm) - i64::from(pad.z_cm)).abs() <= 140
        })
    }

    fn current_actor(&mut self, lease: ControlLease) -> Result<&mut Character, WorldError> {
        let actor = self.entity_mut(lease.entity())?.character_mut()?;
        actor.verify(lease)?;
        Ok(actor)
    }

    fn entity(&self, handle: EntityHandle) -> Result<&Entity, WorldError> {
        if handle.world != self.world || handle.region != self.id {
            return Err(WorldError::WrongRegion);
        }
        self.entities
            .get(&handle.id)
            .filter(|entity| entity.handle == handle)
            .ok_or(WorldError::StaleEntity)
    }

    fn entity_mut(&mut self, handle: EntityHandle) -> Result<&mut Entity, WorldError> {
        if handle.world != self.world || handle.region != self.id {
            return Err(WorldError::WrongRegion);
        }
        self.entities
            .get_mut(&handle.id)
            .filter(|entity| entity.handle == handle)
            .ok_or(WorldError::StaleEntity)
    }
}
