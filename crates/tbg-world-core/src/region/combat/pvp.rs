//! Evaluate live player exchanges on the authoritative regional tick.

use super::{PlannedStrike, RegionState};
use crate::region::arena::Engagement;
use crate::{AttackOutcome, CombatAction, EntityHandle, Tick, combat::after};

pub(crate) const COMBAT_TAG_TICKS: u16 = 60;
pub(crate) const RESPAWN_SHIELD_TICKS: u16 = 80;

pub(super) struct PlayerHit {
    hitter: EntityHandle,
    target: EntityHandle,
    plan: PlannedStrike,
    /// ADR-0070: an arena blow, judged by no law and never fatal.
    arena: bool,
}

impl RegionState {
    pub fn player_combat_flags(&self, handle: EntityHandle) -> u8 {
        self.entity(handle).map_or(0, |e| {
            u8::from(self.tick < e.vitals.pvp_tag_until)
                | (u8::from(self.tick < e.vitals.spawn_shield_until) << 1)
        })
    }

    pub(super) fn prepare_player_hit(
        &mut self,
        tick: Tick,
        action: CombatAction,
    ) -> Result<PlayerHit, AttackOutcome> {
        let candidate = action.candidate;
        let hitter = candidate.lease.entity();
        if hitter == candidate.target {
            return Err(AttackOutcome::RuleRejected);
        }
        let actor = self
            .entity(hitter)
            .map_err(|_| AttackOutcome::RuleRejected)?;
        let target = self
            .entity(candidate.target)
            .map_err(|_| AttackOutcome::UnknownTarget)?;
        let shooter = actor.character().map_err(|_| AttackOutcome::RuleRejected)?;
        let victim = target
            .character()
            .map_err(|_| AttackOutcome::UnknownTarget)?;
        shooter
            .verify(candidate.lease)
            .map_err(|_| AttackOutcome::RuleRejected)?;
        // ADR-0070: the arena field has its own law; a blow across its boundary never lands.
        let arena = match self.arena_engagement(hitter, candidate.target, tick) {
            Engagement::Refused => return Err(AttackOutcome::RuleRejected),
            Engagement::Allowed => true,
            Engagement::Outside => false,
        };
        if shooter.passage_fenced
            || victim.passage_fenced
            // ECO06 combat logging: a fighter who leaves mid-fight stays a target until the
            // fight's lock (the initiator's 30 s) ends. An arena fighter who leaves is gone.
            || (victim.lease.is_none() && (arena || !self.retained_combat(candidate.target)))
            || actor.vitals.hp == 0
            || target.vitals.hp == 0
            || tick < actor.vitals.spawn_shield_until
            || tick < target.vitals.spawn_shield_until
            // ADR-0057: never attack from inside any Green sanctuary or arrival corridor,
            // and never strike into a protected zone unless the target is a combat-tagged fugitive.
            // The arena field is the one sanctioned exception (ADR-0070).
            || (!arena
                && (self.definition.is_protected_zone(actor.pose.position)
                    || (self.definition.is_protected_zone(target.pose.position)
                        && tick >= target.vitals.pvp_tag_until)))
        {
            return Err(AttackOutcome::RuleRejected);
        }
        let plan = self.resolve_player_plan(
            tick,
            action.kind,
            actor,
            target,
            shooter.riding,
            self.armed_rules(shooter),
        )?;
        if arena {
            // ADR-0070: no crime, no combat tag, no wear on the field.
            self.apply_attacker_plan(hitter, candidate.target, plan, tick, false);
            return Ok(PlayerHit {
                hitter,
                target: candidate.target,
                plan,
                arena,
            });
        }
        // ECO06: the law weighs the blow; an initiator stays in combat longer.
        let tag_ticks = self.judge_hit(hitter, candidate.target, tick);
        let tag = after(tick, tag_ticks).ok_or(AttackOutcome::RuleRejected)?;
        self.apply_attacker_plan(hitter, candidate.target, plan, tick, true);
        if let Ok(entity) = self.entity_mut(hitter) {
            entity.vitals.pvp_tag_until = tag;
            entity.vitals.locked_until = entity.vitals.locked_until.max(tag);
        }
        Ok(PlayerHit {
            hitter,
            target: candidate.target,
            plan,
            arena,
        })
    }

    pub(super) fn commit_player_hit(&mut self, hit: PlayerHit) {
        if hit.arena {
            // The target may have been knocked out by a blow landing on the same tick.
            if self.arena_entrant(hit.target) {
                self.apply_arena_damage(
                    hit.target,
                    hit.plan.damage,
                    hit.plan.lock,
                    Some(hit.hitter),
                );
            }
            return;
        }
        self.apply_target_damage(
            hit.target,
            hit.plan.damage,
            hit.plan.lock,
            hit.plan.respawn,
            Some(hit.hitter),
        );
        if let Ok(target) = self.entity_mut(hit.target)
            && target.vitals.hp == 0
        {
            target.vitals.defeated_in_pvp = true;
            self.judge_kill(hit.hitter, hit.target);
        }
    }
}
