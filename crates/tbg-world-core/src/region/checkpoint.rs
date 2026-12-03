//! Capture and restore the dynamic portion of one region between owner ticks.

use super::{
    MAX_CHARACTERS_PER_REGION, MAX_ENTITIES_PER_REGION, MAX_PENDING_PER_REGION, PendingMove,
    RegionState, encounter::EncounterImage, fauna::TerritoryImage,
};
use crate::entity::{Entity, EntityKind};
use crate::spatial::SpatialIndex;
use crate::{
    CharacterId, ControlLease, EntityGeneration, EntityHandle, EntityId, IngressOrder, RegionId,
    RegionRunId, SessionGeneration, SimulationRng, SpawnOrdinal, Tick, WorldError,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RegionImage {
    pub(crate) id: RegionId,
    pub(crate) run: RegionRunId,
    tick: Tick,
    rng: u64,
    next_entity: Option<EntityId>,
    next_ingress: Option<IngressOrder>,
    next_spawn: Option<SpawnOrdinal>,
    entities: BTreeMap<EntityId, Entity>,
    reusable: BTreeMap<EntityId, EntityGeneration>,
    farmers: Vec<EntityHandle>,
    reservations: BTreeSet<CharacterId>,
    threats: Vec<(EntityHandle, Vec<EntityHandle>)>,
    pending: VecDeque<PendingMove>,
    encounter: Option<EncounterImage>,
    corpse: Option<(Entity, Tick)>,
    #[serde(default)]
    boss: Option<super::boss::BossActor>,
    territories: Vec<TerritoryImage>,
}

impl RegionState {
    /// Count durable character lifetimes, including disconnected residents awaiting expiry.
    pub fn resident_character_count(&self) -> usize {
        self.characters.len()
    }

    pub fn character_control(
        &self,
        handle: EntityHandle,
    ) -> Result<Option<ControlLease>, WorldError> {
        Ok(self.entity(handle)?.character()?.lease)
    }

    pub(crate) fn image(&self) -> RegionImage {
        RegionImage {
            id: self.id,
            run: self.run,
            tick: self.tick,
            rng: self.rng.state(),
            next_entity: self.next_entity,
            next_ingress: self.next_ingress,
            next_spawn: self.next_spawn,
            entities: self.entities.clone(),
            reusable: self.reusable_generations.clone(),
            farmers: self.farmers.clone(),
            reservations: self.reservations.clone(),
            threats: self
                .threats
                .iter()
                .map(|(&key, targets)| (key, targets.clone()))
                .collect(),
            pending: self.pending.clone(),
            encounter: self.encounter.map(|e| e.checkpoint()),
            corpse: self.encounter_corpse.clone(),
            boss: self.boss.clone(),
            territories: self.territories.iter().map(|t| t.checkpoint()).collect(),
        }
    }

    /// Validate all regions before replacing any on the candidate.
    pub(crate) fn validate_image(
        &self,
        image: &RegionImage,
        players: &mut BTreeSet<CharacterId>,
        next_session: Option<SessionGeneration>,
    ) -> bool {
        if image.id != self.id
            || image.entities.len() + image.reservations.len() > MAX_ENTITIES_PER_REGION
            || image.reservations.len() > MAX_CHARACTERS_PER_REGION
            || !image.valid_counters()
            || !image.valid_threats()
            || image.pending.len() > MAX_PENDING_PER_REGION
            || image.encounter.is_some() != self.encounter.is_some()
            || !image.valid_boss()
            || image.farmers.len() != self.farmers.len()
            || image.territories.len() != self.territories.len()
        {
            return false;
        }
        let mut residents = 0;
        for (id, entity) in &image.entities {
            let handle = entity.handle;
            if handle.id != *id
                || handle.world != self.world
                || handle.region != self.id
                || entity.vitals.hp > entity.vitals.max_hp
                || entity.vitals.max_hp == 0
                || image.reusable.contains_key(id)
                || !self.definition.bounds().contains(entity.pose.position)
                || crate::MoveProfile::new(
                    entity.profile.step_cm(),
                    entity.profile.half_extent_cm(),
                )
                .is_none()
            {
                return false;
            }
            if let EntityKind::Character(c) = &entity.kind {
                residents += 1;
                let bad_lease = c.lease.is_some_and(|l| {
                    l != ControlLease::new(handle, c.id, l.generation(), image.run)
                        || next_session.is_some_and(|next| l.generation() >= next)
                });
                if !players.insert(c.id)
                    || image.reservations.contains(&c.id)
                    || bad_lease
                    || usize::from(c.weapon_id) >= self.weapons.len()
                    || c.riding.parked().is_some_and(|mount| {
                        !image
                            .entity(mount)
                            .is_some_and(|e| matches!(e.kind, EntityKind::ParkedMount))
                    })
                {
                    return false;
                }
            }
        }
        if residents + image.reservations.len() > MAX_CHARACTERS_PER_REGION {
            return false;
        }
        if !image.farmers.iter().enumerate().all(|(i, h)| {
            image.entities.get(&h.id).is_some_and(|e| {
                e.handle == *h && matches!(e.kind, EntityKind::Farmer(n) if n as usize == i)
            })
        }) {
            return false;
        }
        for (index, (state, template)) in
            image.territories.iter().zip(&self.territories).enumerate()
        {
            if !state.matches(template, |slot, handle| {
                image.entity(handle).is_some_and(|e| {
                    matches!(e.kind, EntityKind::Fauna(m) if m.territory == index && m.slot == slot)
                })
            }) {
                return false;
            }
        }
        true
    }

    pub(crate) fn restore_image(&mut self, image: RegionImage) {
        self.run = image.run;
        self.tick = image.tick;
        self.rng = SimulationRng::new(image.rng);
        self.next_entity = image.next_entity;
        self.next_ingress = image.next_ingress;
        self.next_spawn = image.next_spawn;
        self.entities = image.entities;
        self.reusable_generations = image.reusable;
        self.farmers = image.farmers;
        self.reservations = image.reservations;
        self.threats = image.threats.into_iter().collect();
        self.pending = image.pending;
        self.encounter_corpse = image.corpse;
        self.boss = image.boss;
        self.boss_identities.clear();
        if let Some((encounter, state)) = self.encounter.as_mut().zip(image.encounter) {
            encounter.restore(state);
        }
        for (territory, data) in self.territories.iter_mut().zip(image.territories) {
            territory.restore(data);
        }
        self.characters.clear();
        self.spatial = SpatialIndex::default();
        for entity in self.entities.values() {
            self.spatial.insert(entity.handle, entity.pose.position);
            if let EntityKind::Character(c) = &entity.kind {
                self.characters.insert(c.id, entity.handle);
            }
        }
    }
}

impl RegionImage {
    fn entity(&self, handle: EntityHandle) -> Option<&Entity> {
        self.entities.get(&handle.id).filter(|e| e.handle == handle)
    }

    fn valid_boss(&self) -> bool {
        let mut actors = self
            .entities
            .values()
            .filter(|entity| matches!(entity.kind, EntityKind::WorldBoss));
        match (self.boss.as_ref(), actors.next(), actors.next()) {
            (None, None, None) => true,
            (Some(boss), Some(entity), None) => {
                boss.handle == entity.handle
                    && boss.snapshot.position == entity.pose.position
                    && boss.snapshot.valid()
            }
            _ => false,
        }
    }

    fn valid_counters(&self) -> bool {
        self.next_entity.is_none_or(|next| {
            self.entities
                .keys()
                .chain(self.reusable.keys())
                .all(|id| *id < next)
        }) && self.pending.iter().all(|p| {
            p.lease
                == ControlLease::new(
                    p.lease.entity(),
                    p.lease.character(),
                    p.lease.generation(),
                    self.run,
                )
                && self.next_ingress.is_none_or(|next| p.ingress < next)
        }) && self.reusable.len() <= MAX_ENTITIES_PER_REGION
    }

    fn valid_threats(&self) -> bool {
        self.threats.len() <= MAX_CHARACTERS_PER_REGION
            && self.threats.iter().all(|(actor, targets)| {
                self.entity(*actor).is_some_and(|e| e.character().is_ok())
                    && targets.len() <= MAX_ENTITIES_PER_REGION
                    && targets.iter().all(|h| self.entity(*h).is_some())
            })
    }
}
