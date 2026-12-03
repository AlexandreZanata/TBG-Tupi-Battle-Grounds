//! Admit effective health loss only after an authenticated, legally resolved attack.

use super::{BossContribution, BossPhase, BossSnapshot, MAX_CHARACTERS_PER_REGION, RegionState};
use crate::{AttackOutcome, CombatAction, Tick};

impl BossSnapshot {
    pub fn eligible(&self, contribution: &BossContribution) -> bool {
        contribution.damage >= self.rules.minimum_damage
            && u64::from(contribution.damage) * 1_000
                >= u64::from(self.rules.max_health) * u64::from(self.rules.minimum_damage_permille)
    }

    pub(super) fn vulnerable_at(&self) -> u32 {
        (u64::from(self.rules.max_health) * u64::from(self.rules.vulnerable_at_permille) / 1_000)
            .max(1) as u32
    }
}

impl RegionState {
    pub(in crate::region) fn strike_world_boss(
        &mut self,
        tick: Tick,
        action: CombatAction,
    ) -> AttackOutcome {
        match self.apply_boss_strike(tick, action) {
            Ok(()) => AttackOutcome::Applied,
            Err(outcome) => outcome,
        }
    }

    fn apply_boss_strike(&mut self, tick: Tick, action: CombatAction) -> Result<(), AttackOutcome> {
        let rejected = AttackOutcome::RuleRejected;
        let candidate = action.candidate;
        let (boss, handle) = self.boss().ok_or(rejected)?;
        let character_id = candidate.lease.character();
        let actor_handle = self
            .boss_active_actor(character_id, boss.home, boss.rules.territory_radius_cm)
            .ok_or(rejected)?;
        let (actor, target) = (
            self.entity(actor_handle).map_err(|_| rejected)?,
            self.entity(handle).map_err(|_| rejected)?,
        );
        let character = actor.character().map_err(|_| rejected)?;
        character.verify(candidate.lease).map_err(|_| rejected)?;
        let plan = self.resolve_player_plan(
            tick,
            action.kind,
            actor,
            target,
            character.riding,
            character.weapon_id,
        )?;
        let identity = self
            .boss_identities
            .get(&character_id)
            .ok_or(rejected)?
            .clone();
        let quorum = self.boss_has_quorum(boss);
        let boss = &mut self.boss.as_mut().ok_or(rejected)?.snapshot;
        let effective = boss
            .effective_damage(identity.account, character_id, plan.damage, quorum)
            .ok_or(rejected)?;
        let row = boss
            .contributions
            .entry(identity.account)
            .or_insert_with(|| BossContribution {
                character: character_id,
                clan: identity.clan,
                damage: 0,
                attacks: 0,
                first_tick: boss.elapsed_ticks,
                last_tick: boss.elapsed_ticks,
            });
        row.damage += effective;
        row.attacks += 1;
        row.last_tick = boss.elapsed_ticks;
        boss.hp -= effective;
        if boss.hp == 0 {
            boss.phase = BossPhase::Defeated;
            boss.telegraph = None;
        }
        self.apply_attacker_plan(actor_handle, handle, plan, tick);
        self.project_boss_hp();
        Ok(())
    }

    pub(super) fn boss_has_quorum(&self, boss: &BossSnapshot) -> bool {
        boss.contributions
            .iter()
            .filter(|&(account, row)| {
                boss.eligible(row)
                    && self
                        .boss_identities
                        .get(&row.character)
                        .is_some_and(|identity| identity.account == *account)
                    && self
                        .boss_active_actor(row.character, boss.home, boss.rules.territory_radius_cm)
                        .is_some()
            })
            .take(usize::from(boss.rules.minimum_participants))
            .count()
            >= usize::from(boss.rules.minimum_participants)
    }
}

impl BossSnapshot {
    fn effective_damage(
        &self,
        account: i64,
        character: crate::CharacterId,
        damage: u16,
        quorum: bool,
    ) -> Option<u32> {
        let prior = self.contributions.get(&account);
        if self.phase.terminal()
            || self.phase == BossPhase::Preparing
            || prior.is_some_and(|row| row.character != character)
            || (prior.is_none()
                && (self.contributions.len() >= MAX_CHARACTERS_PER_REGION
                    || self
                        .contributions
                        .values()
                        .any(|row| row.character == character)))
        {
            return None;
        }
        let scaled = u32::from(damage) * u32::from(self.rules.player_damage_multiplier);
        let defended = scaled * u32::from(1_000 - self.rules.defense_permille) / 1_000;
        let amount = if quorum && self.hp <= self.vulnerable_at() {
            scaled
        } else {
            defended.max(1)
        };
        let allowed = if quorum {
            self.hp
        } else if self.hp > self.vulnerable_at() {
            self.hp - self.vulnerable_at()
        } else if prior.is_none_or(|row| !self.eligible(row)) {
            // During regrouping, fresh contributors can earn actual health loss.
            // Reserve enough health to avoid a permanent last-point immunity.
            let floor = u32::from(self.rules.minimum_participants) * self.rules.minimum_damage;
            self.hp.saturating_sub(floor)
        } else {
            0
        };
        let effective = amount.min(allowed);
        (effective > 0).then_some(effective)
    }
}
