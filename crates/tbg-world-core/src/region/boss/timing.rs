//! Drive preparation, regrouping and telegraphed area attacks from the fixed tick.

use std::collections::BTreeSet;

use super::{BossAbilityKind, BossActor, BossPhase, BossTelegraph, RegionState};
use crate::spatial::in_radius;
use crate::{
    CollisionCategory, Direction, EntityAction, EntityHandle, Facing, Position, Tick,
    sweep_and_slide,
};

impl RegionState {
    pub(in crate::region) fn advance_world_boss(&mut self, tick: Tick) {
        let Some(mut boss) = self.boss.take() else {
            return;
        };
        if !boss.snapshot.phase.terminal() {
            self.advance_boss_phase(&mut boss);
            if matches!(
                boss.snapshot.phase,
                BossPhase::Combat | BossPhase::Vulnerable
            ) {
                self.advance_boss_ability(&mut boss, tick);
            }
        }
        self.boss = Some(boss);
    }

    fn advance_boss_phase(&self, boss: &mut BossActor) {
        let snapshot = &mut boss.snapshot;
        snapshot.elapsed_ticks = snapshot
            .elapsed_ticks
            .saturating_add(1)
            .min(snapshot.rules.encounter_ticks);
        if snapshot.elapsed_ticks == snapshot.rules.encounter_ticks {
            snapshot.phase = BossPhase::Failed;
            snapshot.telegraph = None;
            return;
        }
        match snapshot.phase {
            BossPhase::Preparing
                if snapshot.elapsed_ticks >= u32::from(snapshot.rules.preparation_ticks)
                    && self.boss_presence(snapshot.home, snapshot.rules.territory_radius_cm)
                        >= usize::from(snapshot.rules.minimum_participants) =>
            {
                snapshot.phase = BossPhase::Combat;
                snapshot.next_ability =
                    snapshot.elapsed_ticks + u32::from(snapshot.rules.abilities[0].cooldown_ticks);
            }
            BossPhase::Combat | BossPhase::Vulnerable
                if snapshot.hp <= snapshot.vulnerable_at() =>
            {
                if self.boss_has_quorum(snapshot) {
                    snapshot.phase = BossPhase::Vulnerable;
                } else {
                    snapshot.phase = BossPhase::Regrouping;
                    snapshot.regrouped_at = snapshot.elapsed_ticks;
                    snapshot.telegraph = None;
                }
            }
            BossPhase::Regrouping if self.boss_has_quorum(snapshot) => {
                snapshot.phase = BossPhase::Vulnerable;
                snapshot.next_ability = snapshot.elapsed_ticks
                    + u32::from(snapshot.rules.abilities[snapshot.ability_index].cooldown_ticks);
            }
            BossPhase::Regrouping
                if snapshot.elapsed_ticks - snapshot.regrouped_at
                    >= u32::from(snapshot.rules.regroup_ticks) =>
            {
                snapshot.phase = BossPhase::Failed;
            }
            _ => {}
        }
    }

    fn boss_presence(&self, home: Position, radius: i32) -> usize {
        self.boss_identities
            .iter()
            .filter_map(|(&id, identity)| {
                self.boss_active_actor(id, home, radius)
                    .map(|_| identity.account)
            })
            .collect::<BTreeSet<_>>()
            .len()
    }

    fn advance_boss_ability(&mut self, boss: &mut BossActor, tick: Tick) {
        let duration = boss.snapshot.elapsed_ticks;
        let ability = boss.snapshot.rules.abilities[boss.snapshot.ability_index];
        if let Some(telegraph) = boss.snapshot.telegraph {
            if duration < telegraph.windup_ends_tick {
                let remaining = (telegraph.windup_ends_tick - duration) as u16;
                self.act(boss.handle, EntityAction::Windup, remaining, tick);
            }
            if duration >= telegraph.windup_ends_tick {
                self.resolve_boss_area(boss, telegraph, tick, ability.damage_hp);
                boss.snapshot.telegraph = None;
                boss.snapshot.ability_index =
                    (boss.snapshot.ability_index + 1) % boss.snapshot.rules.abilities.len();
                boss.snapshot.next_ability = duration + u32::from(ability.cooldown_ticks);
            }
            return;
        }
        if duration >= boss.snapshot.next_ability && self.move_boss(boss) {
            boss.snapshot.telegraph = Some(BossTelegraph {
                kind: ability.kind,
                at: boss.snapshot.position,
                radius_cm: ability.radius_cm,
                windup_ends_tick: duration + u32::from(ability.windup_ticks),
            });
            self.act(
                boss.handle,
                EntityAction::Windup,
                ability.windup_ticks,
                tick,
            );
        } else if duration < boss.snapshot.next_ability {
            self.move_boss(boss);
        }
    }

    fn move_boss(&mut self, boss: &mut BossActor) -> bool {
        let Ok(actor) = self.entity(boss.handle) else {
            return false;
        };
        let old = actor.pose;
        let target = boss
            .snapshot
            .contributions
            .values()
            .filter_map(|row| {
                let handle = self.boss_active_actor(
                    row.character,
                    boss.snapshot.home,
                    boss.snapshot.rules.territory_radius_cm,
                )?;
                let position = self.entity(handle).ok()?.pose.position;
                Some((
                    super::super::encounter::squared_distance(old.position, position),
                    handle,
                    position,
                ))
            })
            .min_by_key(|&(distance, handle, _)| (distance, handle));
        let Some((_, _, target)) = target else {
            return false;
        };
        let direction = Direction::toward(old.position, target);
        let colliders = self.blocking_neighbors(boss.handle, old.position, 450);
        let mut next = sweep_and_slide(
            &self.definition,
            old,
            actor.profile,
            direction,
            CollisionCategory::HostileCreature,
            &colliders,
            false,
        );
        if !in_radius(
            boss.snapshot.home,
            next.position,
            boss.snapshot.rules.territory_radius_cm,
        ) {
            next.position = old.position;
        }
        if let Some(facing) = Facing::from_displacement(
            i64::from(target.x_cm) - i64::from(old.position.x_cm),
            i64::from(target.z_cm) - i64::from(old.position.z_cm),
        ) {
            next.facing = facing;
        }
        if let Ok(actor) = self.entity_mut(boss.handle) {
            actor.pose = next;
        }
        self.spatial
            .update(boss.handle, old.position, next.position);
        boss.snapshot.position = next.position;
        boss.snapshot.facing = next.facing;
        true
    }

    fn resolve_boss_area(
        &mut self,
        boss: &BossActor,
        area: BossTelegraph,
        tick: Tick,
        damage: u16,
    ) {
        let Ok(actor) = self.entity(boss.handle) else {
            return;
        };
        let Some(times) = self.strike_times(tick) else {
            return;
        };
        let facing = actor.pose.facing;
        let targets: Vec<EntityHandle> = self
            .spatial
            .nearby(area.at, area.radius_cm)
            .filter(|&handle| {
                let Ok(entity) = self.entity(handle) else {
                    return false;
                };
                let Ok(character) = entity.character() else {
                    return false;
                };
                entity.vitals.spawn_shield_until <= tick
                    && self
                        .boss_active_actor(
                            character.id,
                            boss.snapshot.home,
                            boss.snapshot.rules.territory_radius_cm,
                        )
                        .is_some()
                    && self.in_reach_at(area.at, 0, entity.pose.position, 0, area.radius_cm)
                    && in_ability_arc(area.kind, area.at, entity.pose.position, facing)
            })
            .collect();
        for target in targets {
            self.apply_target_damage(target, damage, times.lock, times.respawn);
        }
        self.act(
            boss.handle,
            EntityAction::Strike,
            super::super::fauna::STRIKE_SHOWN_TICKS,
            tick,
        );
    }
}

fn in_ability_arc(
    kind: BossAbilityKind,
    center: Position,
    target: Position,
    facing: Facing,
) -> bool {
    if kind == BossAbilityKind::AreaStomp {
        return true;
    }
    let ((x, z), _) = crate::movement::facing_axes(facing);
    let dx = i64::from(target.x_cm) - i64::from(center.x_cm);
    let dz = i64::from(target.z_cm) - i64::from(center.z_cm);
    dx * x + dz * z <= 0
}
