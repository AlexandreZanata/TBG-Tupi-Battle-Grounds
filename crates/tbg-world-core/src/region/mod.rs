//! The single mutation stream for a fixed-step region and its committed AOI.

mod admission;
mod arena;
mod arsenal;
mod checkpoint;
mod combat;
mod contact;
pub(crate) use contact::ContactRules;
mod counter;
mod mount_gear;
pub(crate) use checkpoint::RegionImage;
mod encounter;
mod entitlement;
mod farmers;
mod fauna;
pub(crate) mod mount_individual;
pub use mount_individual::{
    MountGrowth, MountIndividual, MountPreview, OwnedMountView, RosterEntry,
};
mod justice;
mod life;
mod loadout;
mod movement;
mod outfit;
mod passage;
mod progression;
mod respawn;
mod riding;
mod stable_ownership;
mod stamina;
mod vault;
mod view;

pub use arena::{
    ArenaEntrant, ArenaEvent, ArenaInvite, ArenaRefusal, ArenaStatus, BoutKind, BoutPhase,
    BoutRecord, BoutView, FighterView, Knockout, MAX_BOUTS, MAX_INCOMING_INVITES, MAX_INVITES,
};
pub(crate) use arsenal::Arsenal;
pub use arsenal::{ArmedWeapon, MAX_ARMED, UNARMED, WeaponProfile, upgraded_damage};
pub(crate) use combat::WeaponRules;
pub use encounter::EncounterEvent;
pub use justice::{
    AGGRESSION_TICKS, BANDIT_CAP_TICKS, BANDIT_KILL_TICKS, BANDIT_TICKS, FUGITIVE_TICKS,
    INITIATOR_TAG_TICKS, OUTSIDER_TICKS, Reputation, Standing, VIGILANTE_TICKS,
};
pub use life::{
    DEFAULT_HUMAN_HP, HumanVitals, INCAPACITATION_WEAR_PERCENT, LifeEvent, MountHealth,
    PVE_DEATH_WEAR_PERCENT, PVP_DEATH_WEAR_PERCENT,
};
pub use loadout::LoadoutCommand;
pub(crate) use loadout::StableMountRule;
pub use mount_gear::{
    BODY_SLOT, GEAR_SPEED_MAX_BPS, GEAR_SPEED_MIN_BPS, GearModifiers, GearPiece, MAX_GEAR_SLOTS,
    SADDLE_SLOT, gear_totals, with_gear,
};
pub use outfit::{
    MAX_WEAR_SLOTS, OutfitTotals, WEAR_DEFENSE_MAX, WEAR_HP_MAX, WEAR_SPEED_MAX_BPS,
    WEAR_SPEED_MIN_BPS, WearModifiers, WornPiece, outfit_totals, walking_step,
};
pub(crate) use progression::Form;
pub use riding::RideCommand;
pub(crate) use riding::RiderRules;
pub use view::ViewCandidates;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::content::{AttackTuning, CreatureTuning, RegionDefinition};
use crate::entity::{Character, Entity, EntityKind};
use crate::spatial::SpatialIndex;
use crate::{
    AttackResult, CharacterId, CharacterRevision, ClientSeq, CombatAction, ControlLease,
    CreatureLifetime, DefeatEvent, Direction, EntityGeneration, EntityHandle, EntityId,
    IngressOrder, RegionId, RegionRunId, SimulationRng, SpawnOrdinal, Tick, WorldError, WorldId,
};

pub const MAX_CHARACTERS_PER_REGION: usize = 64;
pub const MAX_ENTITIES_PER_REGION: usize = 128;
pub(super) const MAX_PENDING_PER_LEASE: usize = 8;
pub(super) const MAX_PENDING_PER_REGION: usize = MAX_CHARACTERS_PER_REGION * MAX_PENDING_PER_LEASE;
pub(super) const MAX_APPLIED_PER_LEASE: usize = 2;

/// A destination slot held by one world and one run of its region.
#[must_use = "release the slot or consume it by spawning the reserved character"]
#[derive(Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CharacterReservation {
    pub(super) world: WorldId,
    pub(crate) region: RegionId,
    pub(super) run: RegionRunId,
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
    /// ECO06: dinosaurs incapacitated and explorers defeated this tick.
    pub life_events: Vec<LifeEvent>,
    /// ADR-0070: arena entries, knockouts and finished bouts since the previous tick.
    pub arena_events: Vec<ArenaEvent>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PassageEntry {
    pub lease: ControlLease,
    pub(super) passage: usize,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct PendingMove {
    pub(super) lease: ControlLease,
    pub(super) client_seq: ClientSeq,
    pub(super) ingress: IngressOrder,
    pub(super) direction: Direction,
    /// The pace held with the direction (ADR-0062).
    pub(super) pace: crate::Pace,
    /// A mount or dismount request rides the same ordered queue (ADR-0027).
    pub(super) ride: Option<RideCommand>,
    /// A weapon or stable-mount loadout switch rides the same ordered queue (ADR-0030).
    pub(super) loadout: Option<LoadoutCommand>,
}

pub struct RegionState {
    pub(super) world: WorldId,
    pub(super) id: RegionId,
    pub(super) run: RegionRunId,
    pub(super) definition: RegionDefinition,
    pub(super) tick: Tick,
    pub(super) rng: SimulationRng,
    /// The secret wildlife birth key; never derived from or fed back into `rng` (ADR-0035).
    pub(super) birth_key: crate::genetics::BirthSeed,
    pub(super) next_entity: Option<EntityId>,
    pub(super) next_ingress: Option<IngressOrder>,
    pub(super) next_spawn: Option<SpawnOrdinal>,
    pub(super) entities: BTreeMap<EntityId, Entity>,
    farmers: Vec<EntityHandle>,
    pub(super) reusable_generations: BTreeMap<EntityId, EntityGeneration>,
    /// Extra AOI reach needed for rounded colossal trunks in this region.
    extended_body_reach_cm: i32,
    pub(super) spatial: SpatialIndex,
    pub(super) characters: BTreeMap<CharacterId, EntityHandle>,
    pub(super) reservations: BTreeSet<CharacterId>,
    pub(super) threats: BTreeMap<EntityHandle, Vec<EntityHandle>>,
    pub(super) pending: VecDeque<PendingMove>,
    pub(super) attack: AttackTuning,
    pub(super) encounter: Option<encounter::Encounter>,
    /// The encounter's last defeated model, retained only for client presentation.
    encounter_corpse: Option<(Entity, Tick)>,
    pub(super) territories: Vec<fauna::Territory>,
    pub(super) forms: Vec<Form>,
    pub(super) rider: Option<RiderRules>,
    pub(super) weapons: Vec<WeaponRules>,
    pub(super) stable_mounts: Vec<StableMountRule>,
    pub(super) mount_rules: Option<mount_individual::MountGrowth>,
    /// ADR-0062: running and stamina tuning; `None` never runs.
    pub(super) run_rules: Option<crate::RunRules>,
    /// ECO06: dinosaurs that fell, shown on the ground until the tick they leave.
    pub(super) fallen: Vec<(EntityHandle, Tick)>,
    /// ECO06: defeats and incapacitations awaiting durable settlement.
    pub(super) life_events: Vec<life::LifeEvent>,
    /// Dynamic Body Contact rules (ADR-0044); `None` keeps MOTION08–09 blocking.
    pub(super) contact: Option<ContactRules>,
    contact_scratch: contact::ContactScratch,
    /// Reusable handle buffer for per-tick character passes (zero per-tick heap churn).
    pub(super) scratch_handles: Vec<EntityHandle>,
    /// ADR-0057: dynamic feature flag gating Red Zone lawless rules (falls back to Yellow if false).
    pub(super) red_zones_enabled: bool,
    /// ADR-0070: the arena's bouts, challenges and timers; idle where there is no arena.
    pub(super) arena: arena::ArenaState,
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
            extended_body_reach_cm: definition
                .species()
                .iter()
                .flat_map(|s| std::iter::once(s).chain(s.elite()))
                .filter(|s| s.attack().is_some_and(|a| a.contact.is_some()))
                .map(|s| s.body_half_length_cm())
                .max()
                .unwrap_or(0),
            definition,
            tick: Tick::ZERO,
            rng: SimulationRng::new(seed),
            birth_key: crate::genetics::wildlife_key(seed, id.get()),
            next_entity: Some(EntityId::FIRST),
            next_ingress: Some(IngressOrder::FIRST),
            next_spawn: Some(SpawnOrdinal::FIRST),
            entities: BTreeMap::new(),
            farmers: Vec::new(),
            reusable_generations: BTreeMap::new(),
            spatial: SpatialIndex::default(),
            characters: BTreeMap::new(),
            reservations: BTreeSet::new(),
            threats: BTreeMap::new(),
            pending: VecDeque::new(),
            attack,
            encounter: None,
            encounter_corpse: None,
            territories: Vec::new(),
            forms: Vec::new(),
            rider: None,
            weapons: Vec::new(),
            stable_mounts: Vec::new(),
            mount_rules: None,
            run_rules: None,
            fallen: Vec::new(),
            life_events: Vec::new(),
            contact: None,
            contact_scratch: contact::ContactScratch::default(),
            scratch_handles: Vec::with_capacity(MAX_CHARACTERS_PER_REGION),
            red_zones_enabled: true,
            arena: arena::ArenaState::default(),
        }
    }

    pub(crate) fn configure_lawless(&mut self, red_zones_enabled: bool) {
        self.red_zones_enabled = red_zones_enabled;
    }

    /// Resolve the active risk tier at `position` honoring the region's feature flags (`ADR-0057`).
    pub fn risk_tier_at(&self, position: crate::Position) -> crate::RiskTier {
        self.definition
            .risk_tier_with_flags(position, self.red_zones_enabled)
    }

    /// True if `handle` currently holds an active PvP combat tag.
    pub fn is_pvp_tagged(&self, handle: EntityHandle) -> bool {
        self.entity(handle)
            .is_ok_and(|entity| self.tick < entity.vitals.pvp_tag_until)
    }

    /// Return `(mount_instance_id, mount_coat_key)` for `handle`'s active dinosaur, if any.
    pub fn active_mount_info(&self, handle: EntityHandle) -> Option<(u64, String)> {
        let character = self.entity(handle).ok()?.character().ok()?;
        let instance = character.ridden_instance()?;
        Some((instance, character.mount_key.clone()))
    }

    /// Return all player characters within Euclidean `radius_cm` of `origin` using the spatial index.
    pub fn nearby_characters(&self, origin: crate::Position, radius_cm: i32) -> Vec<CharacterId> {
        let limit_sq = i64::from(radius_cm.max(0)).pow(2);
        let mut out = Vec::new();
        for handle in self.spatial.nearby(origin, radius_cm) {
            let Some(entity) = self.entities.get(&handle.id) else {
                continue;
            };
            let Ok(character) = entity.character() else {
                continue;
            };
            let dx = i64::from(entity.pose.position.x_cm) - i64::from(origin.x_cm);
            let dz = i64::from(entity.pose.position.z_cm) - i64::from(origin.z_cm);
            if dx * dx + dz * dz <= limit_sq {
                out.push(character.id);
            }
        }
        out
    }

    /// Update the 2-bit visual commercial cargo tier (0..=3) carried by `handle`'s mount.
    pub(crate) fn set_cargo_tier(
        &mut self,
        handle: EntityHandle,
        tier: u8,
    ) -> Result<(), WorldError> {
        self.entity_mut(handle)?.character_mut()?.cargo_tier = tier.min(3);
        Ok(())
    }

    pub(crate) fn configure_encounter(&mut self, home: crate::Position, tuning: CreatureTuning) {
        self.encounter = Some(encounter::Encounter::new(home, tuning, self.tick));
    }

    pub const fn id(&self) -> RegionId {
        self.id
    }

    pub const fn tick(&self) -> Tick {
        self.tick
    }

    /// This region's run identity (unique per activation of the region).
    pub const fn run(&self) -> RegionRunId {
        self.run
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
        self.begin_contact();
        self.advance_stamina();
        let mut passage_entries = self.integrate_movement();
        self.advance_riding();
        let encounter_event = self.advance_creature(tick);
        self.advance_fauna(tick);
        self.advance_farmers(tick);
        // ADR-0044: every living body's proposal resolves together, once per tick.
        self.resolve_contacts();
        self.resolve_passage_entries(&mut passage_entries);
        let (attack_results, defeats) = self.resolve_combat(tick, actions, reserve);
        self.advance_justice(tick);
        self.evolve_characters();
        self.tick = tick;
        self.advance_arena(tick);
        self.clear_fallen();
        Ok(StepResult {
            tick,
            movement_results,
            passage_entries,
            attack_results,
            defeats,
            encounter_event,
            oldest_spawn_due_ticks: 0,
            life_events: self.take_life_events(),
            arena_events: self.take_arena_events(),
        })
    }

    pub(super) fn current_actor(
        &mut self,
        lease: ControlLease,
    ) -> Result<&mut Character, WorldError> {
        let actor = self.entity_mut(lease.entity())?.character_mut()?;
        actor.verify(lease)?;
        Ok(actor)
    }

    pub(super) fn entity(&self, handle: EntityHandle) -> Result<&Entity, WorldError> {
        if handle.world != self.world || handle.region != self.id {
            return Err(WorldError::WrongRegion);
        }
        self.entities
            .get(&handle.id)
            .filter(|entity| entity.handle == handle)
            .ok_or(WorldError::StaleEntity)
    }

    pub(super) fn entity_mut(&mut self, handle: EntityHandle) -> Result<&mut Entity, WorldError> {
        if handle.world != self.world || handle.region != self.id {
            return Err(WorldError::WrongRegion);
        }
        self.entities
            .get_mut(&handle.id)
            .filter(|entity| entity.handle == handle)
            .ok_or(WorldError::StaleEntity)
    }
}
