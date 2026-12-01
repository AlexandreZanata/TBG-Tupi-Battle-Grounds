//! Resolve ordered player strikes and ranged shots, the creature strike, and character life resets.

use crate::{
    AttackKind, AttackOutcome, AttackResult, CharacterId, CharacterRevision, CombatAction,
    ControlLease, DefeatEvent, EntityAction, EntityHandle, Facing, MovePose, Position, Tick,
    WorldError,
    combat::{Vitals, after},
};

use super::{EntityKind, RegionState, fauna::STRIKE_SHOWN_TICKS};
use crate::entity::Riding;

/// Authoritative tuning for the starter ranged weapon (ADR-0028).
#[derive(Clone, Copy)]
pub(crate) struct WeaponRules {
    pub(crate) range_cm: i32,
    pub(crate) damage_hp: u16,
    pub(crate) cooldown_ticks: u16,
    pub(crate) reload_ticks: u16,
}

impl WeaponRules {
    /// Ticks spent showing recoil (`EntityAction::Shoot`) before reload starts.
    fn shoot_ticks(self) -> u16 {
        self.cooldown_ticks.saturating_sub(self.reload_ticks).max(1)
    }
}

#[derive(Clone, Copy)]
pub(super) struct StrikeTimes {
    ready: Tick,
    lock: Tick,
    respawn: Tick,
}

impl RegionState {
    pub(crate) fn configure_weapons(&mut self, rules: Vec<WeaponRules>) {
        self.weapons = rules;
    }

    fn active_weapon(&self, weapon_id: u8) -> Option<WeaponRules> {
        self.weapons
            .get(usize::from(weapon_id))
            .or_else(|| self.weapons.first())
            .copied()
    }

    pub(super) fn resolve_combat(
        &mut self,
        tick: Tick,
        actions: &[CombatAction],
        reserve: &mut dyn FnMut(DefeatEvent) -> bool,
    ) -> (Vec<AttackResult>, Vec<DefeatEvent>) {
        let mut results = Vec::with_capacity(actions.len());
        let mut defeats = Vec::new();
        for &action in actions {
            let (outcome, defeat) = self.player_action(tick, action, reserve);
            results.push(AttackResult {
                candidate: action.candidate,
                outcome,
            });
            defeats.extend(defeat);
        }
        self.creature_strike(tick);
        (results, defeats)
    }

    fn player_action(
        &mut self,
        tick: Tick,
        action: CombatAction,
        reserve: &mut dyn FnMut(DefeatEvent) -> bool,
    ) -> (AttackOutcome, Option<DefeatEvent>) {
        let candidate = action.candidate;
        if self
            .entity(candidate.target)
            .is_ok_and(|target| target.fauna_member().is_some())
        {
            return (self.strike_fauna(tick, action), None);
        }
        let prepared = self.prepare_player_action(tick, action);
        let (times, damage, defeat, hitter_position) = match prepared {
            Ok(value) => value,
            Err(outcome) => return (outcome, None),
        };
        if defeat.is_some_and(|event| !reserve(event)) {
            return (AttackOutcome::Busy, None);
        }

        let hitter = candidate.lease.entity();
        self.apply_damage(hitter, candidate.target, times, damage);
        self.record_player_action(hitter, action.kind, times.ready, tick);
        if defeat.is_some() {
            // Remove the defeated entity before another candidate can resolve.
            let _ = self.despawn(candidate.target);
            if let Some(encounter) = self.encounter.as_mut() {
                encounter.defeated(tick);
            }
        } else if let Some(encounter) = self.encounter.as_mut() {
            encounter.engage(hitter, hitter_position, tick);
        }
        (AttackOutcome::Applied, defeat)
    }

    fn prepare_player_action(
        &self,
        tick: Tick,
        action: CombatAction,
    ) -> Result<(StrikeTimes, u16, Option<DefeatEvent>, Position), AttackOutcome> {
        let candidate = action.candidate;
        let target = self
            .entity(candidate.target)
            .map_err(|_| AttackOutcome::UnknownTarget)?;
        let EntityKind::Creature(lifetime) = target.kind else {
            return Err(AttackOutcome::RuleRejected);
        };
        let actor = self
            .entity(candidate.lease.entity())
            .map_err(|_| AttackOutcome::RuleRejected)?;
        let character = actor.character().map_err(|_| AttackOutcome::RuleRejected)?;
        character
            .verify(candidate.lease)
            .map_err(|_| AttackOutcome::RuleRejected)?;
        let encounter = self.encounter.ok_or(AttackOutcome::RuleRejected)?;
        let (range_cm, damage, cooldown) =
            self.player_attack_params(action.kind, character.riding, character.weapon_id)?;
        if character.passage_fenced
            || actor.vitals.hp == 0
            || target.vitals.hp == 0
            || target.vitals.returning
            || tick < actor.vitals.next_attack
            || encounter.creature != Some(candidate.target)
            || !encounter.contains(actor.pose.position)
            || !encounter.contains(target.pose.position)
            || !self.in_reach(actor, target, range_cm)
        {
            return Err(AttackOutcome::RuleRejected);
        }
        let times = self
            .action_times(tick, cooldown)
            .ok_or(AttackOutcome::RuleRejected)?;
        let defeat = (target.vitals.hp <= damage).then_some(DefeatEvent {
            lease: candidate.lease,
            lifetime,
        });
        Ok((times, damage, defeat, actor.pose.position))
    }

    fn player_attack_params(
        &self,
        kind: AttackKind,
        riding: Riding,
        weapon_id: u8,
    ) -> Result<(i32, u16, u16), AttackOutcome> {
        match kind {
            AttackKind::Melee => {
                if riding != Riding::Mounted {
                    return Err(AttackOutcome::RuleRejected);
                }
                Ok((
                    self.attack.range_cm,
                    self.attack.damage_hp,
                    self.attack.cooldown_ticks,
                ))
            }
            AttackKind::Ranged => {
                let weapon = self
                    .active_weapon(weapon_id)
                    .ok_or(AttackOutcome::RuleRejected)?;
                // ADR-0028 / ADR-0030: equipped ranged weapon fires mounted and on foot, never while climbing.
                if !riding.moving() {
                    return Err(AttackOutcome::RuleRejected);
                }
                Ok((weapon.range_cm, weapon.damage_hp, weapon.cooldown_ticks))
            }
        }
    }

    fn record_player_action(
        &mut self,
        hitter: EntityHandle,
        kind: AttackKind,
        ready: Tick,
        tick: Tick,
    ) {
        let weapon_id = self
            .entity(hitter)
            .ok()
            .and_then(|entity| entity.character().ok())
            .map_or(0, |character| character.weapon_id);
        match kind {
            AttackKind::Melee => {
                self.act(hitter, EntityAction::Strike, STRIKE_SHOWN_TICKS, tick);
                if let Ok(entity) = self.entity_mut(hitter) {
                    entity.action_seq = entity.action_seq.wrapping_add(1);
                }
            }
            AttackKind::Ranged => {
                let shoot_ticks = self
                    .active_weapon(weapon_id)
                    .map_or(STRIKE_SHOWN_TICKS, WeaponRules::shoot_ticks);
                self.act(hitter, EntityAction::Shoot, shoot_ticks, tick);
                if let Ok(entity) = self.entity_mut(hitter) {
                    entity.reload_until = ready;
                    entity.action_seq = entity.action_seq.wrapping_add(1);
                }
            }
        }
    }

    fn creature_strike(&mut self, tick: Tick) {
        let Some(encounter) = self.encounter else {
            return;
        };
        let (Some(attacker), Some(target)) = (encounter.creature, encounter.focus()) else {
            return;
        };
        let Some(target_position) = self.encounter_target(encounter, target, tick) else {
            return;
        };
        let Ok(creature) = self.entity(attacker) else {
            return;
        };
        if tick < creature.vitals.next_attack
            || !self.contact_at(
                creature.pose.position,
                creature.profile.half_extent_cm(),
                target_position,
                self.extent(target),
            )
        {
            return;
        }
        if let Some(times) = self.strike_times(tick) {
            self.apply_strike(attacker, target, times);
            self.act(attacker, EntityAction::Strike, STRIKE_SHOWN_TICKS, tick);
        }
        if self
            .entity(target)
            .is_ok_and(|entity| entity.vitals.hp == 0)
        {
            if let Some(encounter) = self.encounter.as_mut() {
                encounter.returning(tick);
            }
            if let Ok(creature) = self.entity_mut(attacker) {
                creature.vitals.returning = true;
            }
        }
    }

    pub(super) fn strike_times(&self, at: Tick) -> Option<StrikeTimes> {
        self.action_times(at, self.attack.cooldown_ticks)
    }

    fn action_times(&self, at: Tick, cooldown_ticks: u16) -> Option<StrikeTimes> {
        Some(StrikeTimes {
            ready: after(at, cooldown_ticks)?,
            lock: after(at, self.attack.combat_lock_ticks)?,
            respawn: after(at, self.attack.character_respawn_ticks)?,
        })
    }

    /// A farm strike or ranged shot: the C012 checks without the single-encounter reward path.
    fn strike_fauna(&mut self, tick: Tick, action: CombatAction) -> AttackOutcome {
        let candidate = action.candidate;
        let hitter = candidate.lease.entity();
        let (Ok(actor), Ok(target)) = (self.entity(hitter), self.entity(candidate.target)) else {
            return AttackOutcome::UnknownTarget;
        };
        let Ok(character) = actor.character() else {
            return AttackOutcome::RuleRejected;
        };
        let Ok((range_cm, damage, cooldown)) =
            self.player_attack_params(action.kind, character.riding, character.weapon_id)
        else {
            return AttackOutcome::RuleRejected;
        };
        let allowed = character.verify(candidate.lease).is_ok()
            && !character.passage_fenced
            && actor.vitals.hp > 0
            && target.vitals.hp > 0
            && tick >= actor.vitals.next_attack
            && self.in_reach(actor, target, range_cm);
        let Some(times) = allowed.then(|| self.action_times(tick, cooldown)).flatten() else {
            return AttackOutcome::RuleRejected;
        };
        self.apply_damage(hitter, candidate.target, times, damage);
        self.record_player_action(hitter, action.kind, times.ready, tick);
        self.fauna_struck(candidate.target, hitter, tick);
        AttackOutcome::Applied
    }

    fn apply_strike(&mut self, attacker: EntityHandle, target: EntityHandle, times: StrikeTimes) {
        self.apply_damage(attacker, target, times, self.attack.damage_hp);
    }

    pub(super) fn apply_damage(
        &mut self,
        attacker: EntityHandle,
        target: EntityHandle,
        times: StrikeTimes,
        damage: u16,
    ) {
        if let Ok(entity) = self.entity_mut(attacker) {
            entity.vitals.next_attack = times.ready;
            entity.vitals.locked_until = times.lock;
        }
        if let Ok(entity) = self.entity_mut(target) {
            entity.vitals.hp = entity.vitals.hp.saturating_sub(damage);
            entity.vitals.locked_until = times.lock;
            if entity.vitals.hp == 0
                && let Ok(character) = entity.character_mut()
            {
                character.held_direction = crate::Direction::NEUTRAL;
                entity.vitals.respawn_at = Some(times.respawn);
            }
        }
    }

    pub fn attack_ready_tick(&self, handle: EntityHandle) -> Result<Tick, WorldError> {
        let entity = self.entity(handle)?;
        entity.character()?;
        Ok(entity.vitals.next_attack)
    }

    pub fn retained_combat(&self, handle: EntityHandle) -> bool {
        self.entity(handle).is_ok_and(|entity| {
            entity.character().is_ok_and(|character| {
                character.lease.is_none()
                    && !character.retention_expired
                    && entity.vitals.hp > 0
                    && self.tick < entity.vitals.locked_until
            })
        })
    }

    pub(crate) fn expire_detached_combat(
        &mut self,
        handle: EntityHandle,
    ) -> Result<(), WorldError> {
        let character = self.entity_mut(handle)?.character_mut()?;
        if character.lease.is_none() {
            character.retention_expired = true;
        }
        Ok(())
    }

    pub fn respawn_plan(&self, handle: EntityHandle) -> Option<(CharacterRevision, Position)> {
        let entity = self.entity(handle).ok()?;
        let character = entity.character().ok()?;
        let pad = self.definition.default_spawn_position();
        (entity.vitals.hp == 0
            && entity.vitals.respawn_at.is_some_and(|due| self.tick >= due)
            && self
                .definition
                .is_walkable(pad, entity.profile.half_extent_cm()))
        .then_some((character.revision, pad))
    }

    pub(crate) fn respawn_character(
        &mut self,
        handle: EntityHandle,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<(EntityHandle, Option<ControlLease>), WorldError> {
        let Some((expected, pad)) = self.respawn_plan(handle) else {
            return Err(WorldError::InvalidPosition);
        };
        if position != pad || expected.checked_next() != Some(revision) {
            return Err(WorldError::StaleRevision);
        }
        let replacement = EntityHandle {
            generation: handle
                .generation
                .checked_next()
                .ok_or(WorldError::CounterExhausted)?,
            ..handle
        };
        let run = self.run;
        let entity = self.entity_mut(handle)?;
        let from = entity.pose.position;
        let actor = entity.character_mut()?;
        if actor.id != character {
            return Err(WorldError::StaleEntity);
        }
        let lease = actor
            .lease
            .map(|old| ControlLease::new(replacement, character, old.generation(), run));
        actor.revision = revision;
        actor.replace_control(lease);
        entity.handle = replacement;
        entity.pose = MovePose {
            position,
            facing: Facing::North,
        };
        entity.vitals = Vitals::new(entity.vitals.max_hp);
        entity.action = EntityAction::None;
        entity.action_until = Tick::ZERO;
        entity.reload_until = Tick::ZERO;
        self.spatial.remove(handle, from);
        self.spatial.insert(replacement, position);
        self.characters.insert(character, replacement);
        self.clear_threats(handle);
        self.remount(replacement);
        Ok((replacement, lease))
    }
}
