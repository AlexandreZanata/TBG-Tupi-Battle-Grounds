//! Resolve ordered player strikes, simultaneous mounted dual attacks, ranged shots, and creature strikes.

mod armor;
mod pvp;
pub(crate) use pvp::{COMBAT_TAG_TICKS, RESPAWN_SHIELD_TICKS};

use crate::{
    AttackKind, AttackOutcome, AttackResult, CombatAction, DefeatEvent, EntityAction, EntityHandle,
    Position, Tick, WorldError, combat::after, entity::Entity,
};

use super::{EntityKind, RegionState, fauna::STRIKE_SHOWN_TICKS};
use crate::entity::Riding;

// Give the terminal snapshot and Death clip time to play after authoritative removal.
const ENCOUNTER_CORPSE_TICKS: u16 = 60;

/// Authoritative tuning for an equipped ranged weapon (ADR-0028, ADR-0030).
#[derive(Clone, Copy)]
pub(crate) struct WeaponRules {
    pub(crate) range_cm: i32,
    pub(crate) damage_hp: u16,
    pub(crate) cooldown_ticks: u16,
    pub(crate) reload_ticks: u16,
}

impl WeaponRules {
    /// Ticks spent showing recoil (`EntityAction::Shoot` / `DualAttack`) before reload starts.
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

#[derive(Clone, Copy)]
struct PlannedStrike {
    action: EntityAction,
    damage: u16,
    next_melee: Option<Tick>,
    next_attack: Option<Tick>,
    reload_until: Option<Tick>,
    lock: Tick,
    respawn: Tick,
    shown_ticks: u16,
}

impl RegionState {
    pub(crate) fn configure_weapons(&mut self, rules: Vec<WeaponRules>) {
        self.weapons = rules;
    }

    pub(super) fn resolve_combat(
        &mut self,
        tick: Tick,
        actions: &[CombatAction],
        reserve: &mut dyn FnMut(DefeatEvent) -> bool,
    ) -> (Vec<AttackResult>, Vec<DefeatEvent>) {
        let mut results = Vec::with_capacity(actions.len());
        let mut defeats = Vec::new();
        let mut exchanges = Vec::new();
        for &action in actions {
            let is_player = self
                .entity(action.candidate.target)
                .is_ok_and(|entity| entity.character().is_ok());
            let (outcome, defeat) = if is_player {
                let result = self.prepare_player_hit(tick, action);
                match result {
                    Ok(hit) => {
                        exchanges.push(hit);
                        (AttackOutcome::Applied, None)
                    }
                    Err(outcome) => (outcome, None),
                }
            } else {
                self.player_action(tick, action, reserve)
            };
            results.push(AttackResult {
                candidate: action.candidate,
                outcome,
            });
            defeats.extend(defeat);
        }
        // Each shooter spends its own cooldown immediately. Damage lands together so
        // two lethal shots on the same tick can defeat both players.
        for hit in exchanges {
            self.commit_player_hit(hit);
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
            return self.strike_fauna(tick, action, reserve);
        }
        let prepared = self.prepare_player_action(tick, action);
        let (plan, defeat, hitter_position) = match prepared {
            Ok(value) => value,
            Err(outcome) => return (outcome, None),
        };
        if defeat.as_ref().is_some_and(|event| !reserve(event.clone())) {
            return (AttackOutcome::Busy, None);
        }

        let hitter = candidate.lease.entity();
        self.apply_planned_strike(hitter, candidate.target, plan, tick);
        if defeat.is_some() {
            // Remove the defeated entity before another candidate can resolve.
            if let (Ok(corpse), Some(until)) = (
                self.remove_entity(candidate.target),
                after(tick, ENCOUNTER_CORPSE_TICKS),
            ) {
                self.encounter_corpse = Some((corpse, until));
            }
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
    ) -> Result<(PlannedStrike, Option<DefeatEvent>, Position), AttackOutcome> {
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
        if character.passage_fenced
            || actor.vitals.hp == 0
            || target.vitals.hp == 0
            || target.vitals.returning
            || encounter.creature != Some(candidate.target)
            || !encounter.contains(actor.pose.position)
            || !encounter.contains(target.pose.position)
        {
            return Err(AttackOutcome::RuleRejected);
        }
        let plan = self.resolve_player_plan(
            tick,
            action.kind,
            actor,
            target,
            character.riding,
            self.armed_rules(character),
        )?;
        let defeat = (target.vitals.hp <= plan.damage).then_some(DefeatEvent {
            lease: candidate.lease,
            lifetime,
            species: target.content_key.clone(),
            position: target.pose.position,
            encounter: true,
            level: 0,
            drop_bps: DefeatEvent::NEUTRAL_DROP_BPS,
            drop_ceiling: 100,
            risk: self.risk_tier_at(target.pose.position),
        });
        Ok((plan, defeat, actor.pose.position))
    }

    /// Resolve the strike, then let the target's armor take its share (ADR-0035). Every
    /// player hit, on wildlife, the encounter or another player, passes here.
    fn resolve_player_plan(
        &self,
        tick: Tick,
        kind: AttackKind,
        actor: &Entity,
        target: &Entity,
        riding: Riding,
        weapon: Option<WeaponRules>,
    ) -> Result<PlannedStrike, AttackOutcome> {
        let mut plan = self.plan_strike(tick, kind, actor, target, riding, weapon)?;
        plan.damage = crate::genetics::mitigate(plan.damage, self.defense_of(target));
        Ok(plan)
    }

    /// Resolve whether an attack fires mount melee, ranged shot, or both together (`DualAttack`).
    /// `weapon` is the armed instance's effective profile; `None` when unarmed or broken.
    fn plan_strike(
        &self,
        tick: Tick,
        kind: AttackKind,
        actor: &Entity,
        target: &Entity,
        riding: Riding,
        weapon: Option<WeaponRules>,
    ) -> Result<PlannedStrike, AttackOutcome> {
        let melee_ready = riding == Riding::Mounted
            && tick >= actor.vitals.next_melee
            && self.in_reach(actor, target, self.attack.range_cm);
        let within_arc = riding != Riding::Mounted
            || self.rider.as_ref().is_some_and(|rider| {
                crate::mounted_shot_in_arc(
                    actor.pose,
                    target.pose.position,
                    rider.mounted_aim_rear_permille,
                )
            });
        let ranged_ready = within_arc
            && riding.moving()
            && weapon.is_some_and(|w| {
                tick >= actor.vitals.next_attack && self.in_reach(actor, target, w.range_cm)
            });

        match kind {
            AttackKind::Melee => {
                if !melee_ready {
                    return Err(AttackOutcome::RuleRejected);
                }
                let times = self
                    .action_times(tick, self.attack.cooldown_ticks)
                    .ok_or(AttackOutcome::RuleRejected)?;
                Ok(PlannedStrike {
                    action: EntityAction::Strike,
                    damage: self.natural_damage(actor),
                    next_melee: Some(times.ready),
                    next_attack: None,
                    reload_until: None,
                    lock: times.lock,
                    respawn: times.respawn,
                    shown_ticks: STRIKE_SHOWN_TICKS,
                })
            }
            AttackKind::Ranged => {
                // ECO04: without a usable weapon the mount still defends its rider.
                if weapon.is_none() && melee_ready {
                    return self.plan_strike(tick, AttackKind::Melee, actor, target, riding, None);
                }
                if weapon.is_none() || !riding.moving() {
                    return Err(AttackOutcome::RuleRejected);
                }
                if melee_ready && ranged_ready {
                    let w = weapon.ok_or(AttackOutcome::RuleRejected)?;
                    let melee_t = self
                        .action_times(tick, self.attack.cooldown_ticks)
                        .ok_or(AttackOutcome::RuleRejected)?;
                    let ranged_t = self
                        .action_times(tick, w.cooldown_ticks)
                        .ok_or(AttackOutcome::RuleRejected)?;
                    return Ok(PlannedStrike {
                        action: EntityAction::DualAttack,
                        damage: self.natural_damage(actor).saturating_add(w.damage_hp),
                        next_melee: Some(melee_t.ready),
                        next_attack: Some(ranged_t.ready),
                        reload_until: Some(ranged_t.ready),
                        lock: melee_t.lock.max(ranged_t.lock),
                        respawn: melee_t.respawn.max(ranged_t.respawn),
                        shown_ticks: w.shoot_ticks().max(STRIKE_SHOWN_TICKS),
                    });
                }
                if ranged_ready {
                    let w = weapon.ok_or(AttackOutcome::RuleRejected)?;
                    let ranged_t = self
                        .action_times(tick, w.cooldown_ticks)
                        .ok_or(AttackOutcome::RuleRejected)?;
                    return Ok(PlannedStrike {
                        action: EntityAction::Shoot,
                        damage: w.damage_hp,
                        next_melee: None,
                        next_attack: Some(ranged_t.ready),
                        reload_until: Some(ranged_t.ready),
                        lock: ranged_t.lock,
                        respawn: ranged_t.respawn,
                        shown_ticks: w.shoot_ticks(),
                    });
                }
                if melee_ready {
                    let melee_t = self
                        .action_times(tick, self.attack.cooldown_ticks)
                        .ok_or(AttackOutcome::RuleRejected)?;
                    return Ok(PlannedStrike {
                        action: EntityAction::Strike,
                        damage: self.natural_damage(actor),
                        next_melee: Some(melee_t.ready),
                        next_attack: None,
                        reload_until: None,
                        lock: melee_t.lock,
                        respawn: melee_t.respawn,
                        shown_ticks: STRIKE_SHOWN_TICKS,
                    });
                }
                Err(AttackOutcome::RuleRejected)
            }
        }
    }

    fn apply_planned_strike(
        &mut self,
        hitter: EntityHandle,
        target: EntityHandle,
        plan: PlannedStrike,
        tick: Tick,
    ) {
        self.apply_attacker_plan(hitter, target, plan, tick, true);
        self.apply_target_damage(target, plan.damage, plan.lock, plan.respawn, Some(hitter));
    }

    fn apply_attacker_plan(
        &mut self,
        hitter: EntityHandle,
        target: EntityHandle,
        plan: PlannedStrike,
        tick: Tick,
        wear: bool,
    ) {
        if let Ok(entity) = self.entity_mut(hitter) {
            if let Some(next_melee) = plan.next_melee {
                entity.vitals.next_melee = next_melee;
            }
            if let Some(next_attack) = plan.next_attack {
                entity.vitals.next_attack = next_attack;
            }
            entity.vitals.locked_until = entity.vitals.locked_until.max(plan.lock);
        }
        self.act(hitter, plan.action, plan.shown_ticks, tick);
        if let Ok(entity) = self.entity_mut(hitter) {
            if let Ok(c) = entity.character_mut() {
                c.aim_target = Some(target);
                if plan.next_attack.is_some() {
                    c.shot = Some((target, c.weapon_id));
                    // ADR-0070: arena bouts never wear a weapon.
                    if wear {
                        c.wear_armed();
                    }
                }
            }
            if let Some(reload_until) = plan.reload_until {
                entity.reload_until = reload_until;
            }
            entity.action_seq = entity.action_seq.wrapping_add(1);
        }
    }

    pub(super) fn apply_target_damage(
        &mut self,
        target: EntityHandle,
        damage: u16,
        lock: Tick,
        respawn: Tick,
        hitter: Option<EntityHandle>,
    ) {
        // ADR-0070: an arena entrant fights on temporary pools; whatever strikes it, the blow
        // never wears, incapacitates or kills.
        if self.arena_entrant(target) {
            self.apply_arena_damage(target, damage, lock, hitter);
            return;
        }
        // ECO05: a landed hit wears the gear of the dinosaur the target rides; ADR-0056: on
        // foot, the explorer's own outfit.
        if damage > 0 {
            self.wear_ridden_gear(target);
            self.wear_outfit(target);
        }
        let by = hitter
            .and_then(|h| self.entity(h).ok())
            .and_then(|e| e.character().ok())
            .map(|c| c.id);
        let Ok(entity) = self.entity_mut(target) else {
            return;
        };
        entity.vitals.hp = entity.vitals.hp.saturating_sub(damage);
        entity.vitals.locked_until = entity.vitals.locked_until.max(lock);
        if entity.vitals.hp > 0 {
            return;
        }
        let Ok(character) = entity.character_mut() else {
            return;
        };
        character.held_direction = crate::Direction::NEUTRAL;
        // ECO06: a ridden dinosaur absorbs the blow; at zero it falls and its rider lives.
        let ridden = matches!(
            character.riding,
            crate::entity::Riding::Mounted | crate::entity::Riding::Dismounting { .. }
        ) && character.roster
            && character.ridden().is_some();
        if ridden {
            self.incapacitate_ridden(target, by);
            return;
        }
        let (id, life, mount_instance, position) = (
            character.id,
            character.life,
            character.mount_instance,
            entity.pose.position,
        );
        entity.vitals.respawn_at = Some(respawn);
        let region_id = self.id;
        let risk = self.risk_tier_at(position);
        self.wear_on_death(target, by.is_some());
        self.life_events.push(super::LifeEvent::HumanDefeated {
            character: id,
            life,
            by,
            region: region_id,
            position,
            risk,
            mount_instance,
        });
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
            || !(self.contact_at(
                creature.pose.position,
                creature.profile.half_extent_cm(),
                target_position,
                self.extent(target),
            ) || self.contact_reach(attacker, creature.pose, target, self.attack.range_cm))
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
    fn strike_fauna(
        &mut self,
        tick: Tick,
        action: CombatAction,
        reserve: &mut dyn FnMut(DefeatEvent) -> bool,
    ) -> (AttackOutcome, Option<DefeatEvent>) {
        let candidate = action.candidate;
        let hitter = candidate.lease.entity();
        let (Ok(actor), Ok(target)) = (self.entity(hitter), self.entity(candidate.target)) else {
            return (AttackOutcome::UnknownTarget, None);
        };
        let Ok(character) = actor.character() else {
            return (AttackOutcome::RuleRejected, None);
        };
        if character.verify(candidate.lease).is_err()
            || character.passage_fenced
            || actor.vitals.hp == 0
            || (target.vitals.returning && !self.flees_when_struck(candidate.target))
            || target.vitals.hp == 0
        {
            return (AttackOutcome::RuleRejected, None);
        }
        let Ok(plan) = self.resolve_player_plan(
            tick,
            action.kind,
            actor,
            target,
            character.riding,
            self.armed_rules(character),
        ) else {
            return (AttackOutcome::RuleRejected, None);
        };
        let mut defeat = None;
        if target.vitals.hp <= plan.damage {
            let Some(ordinal) = self.next_spawn else {
                return (AttackOutcome::Busy, None);
            };
            let (level, drop_bps, drop_ceiling) = self
                .species_of(candidate.target)
                .map_or((0, DefeatEvent::NEUTRAL_DROP_BPS, 100), |s| {
                    (s.level, s.drop_bps, s.drop_ceiling)
                });
            let event = DefeatEvent {
                lease: candidate.lease,
                lifetime: crate::CreatureLifetime {
                    region_run: self.run,
                    ordinal,
                },
                species: target.content_key.clone(),
                position: target.pose.position,
                encounter: false,
                level,
                drop_bps,
                drop_ceiling,
                risk: self.risk_tier_at(target.pose.position),
            };
            if !reserve(event.clone()) {
                return (AttackOutcome::Busy, None);
            }
            self.next_spawn = ordinal.checked_next();
            defeat = Some(event);
        }
        self.apply_planned_strike(hitter, candidate.target, plan, tick);
        self.fauna_struck(candidate.target, hitter, tick);
        (AttackOutcome::Applied, defeat)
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
        // Creature attacks land here: the struck body's armor applies once.
        let damage = match self.entity(target) {
            Ok(struck) => crate::genetics::mitigate(damage, self.defense_of(struck)),
            Err(_) => damage,
        };
        self.apply_target_damage(target, damage, times.lock, times.respawn, None);
    }

    pub fn attack_ready_tick(&self, handle: EntityHandle) -> Result<Tick, WorldError> {
        let entity = self.entity(handle)?;
        let character = entity.character()?;
        let ready = if character.riding == Riding::Mounted {
            match (entity.vitals.next_melee, entity.vitals.next_attack) {
                (m, r) if m == Tick::ZERO => r,
                (m, r) if r == Tick::ZERO => m,
                (m, r) => m.min(r),
            }
        } else {
            entity.vitals.next_attack
        };
        Ok(ready)
    }
}
