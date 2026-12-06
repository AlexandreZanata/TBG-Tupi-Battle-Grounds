//! Farm fauna aggression, herd alarms, melee strikes, and telegraphed charges (ADR-0025).

use crate::combat::after;
use crate::content::{FaunaAttack, FaunaCharge, Temperament};
use crate::entity::FaunaMember;
use crate::movement::step_movement;
use crate::spatial::in_radius;
use crate::{Direction, EntityAction, EntityHandle, Facing, MovePose, MoveProfile, Position, Tick};

use super::super::{RegionState, encounter::squared_distance};
use super::state::{BODY_GAP_CM, Plan, facing_vector};

/// A strike stays visible to viewers this long (ADR-0025).
pub(in crate::region) const STRIKE_SHOWN_TICKS: u16 = 6;
/// Territorial members look for intruders this often.
pub(super) const AGGRO_PERIOD_TICKS: u64 = 5;
/// After a charge the member stands still this long.
const RECOVER_TICKS: u16 = 12;

impl RegionState {
    /// A strike landed on a farm member (C012 rules already checked).
    pub(in crate::region) fn fauna_struck(
        &mut self,
        target: EntityHandle,
        hitter: EntityHandle,
        tick: Tick,
    ) {
        let Ok(entity) = self.entity(target) else {
            return;
        };
        let Some(FaunaMember { territory, slot }) = entity.fauna_member() else {
            return;
        };
        let (position, defeated) = (entity.pose.position, entity.vitals.hp == 0);
        let member = self.territories[territory].members[slot].clone();
        let species = self.territories[territory].species(&member).clone();
        if defeated {
            let member = &mut self.territories[territory].members[slot];
            member.remove_at = Some(after(tick, species.tuning.corpse_ticks).unwrap_or(tick));
            member.plan = Plan::Graze;
            self.grant_experience(hitter, species.experience);
        } else {
            self.react(territory, slot, hitter, tick);
        }
        self.alarm(territory, slot, position, hitter, tick);
    }

    /// A passive herbivore may be frightened again on its way home; combatants disengage fully.
    pub(in crate::region) fn flees_when_struck(&self, handle: EntityHandle) -> bool {
        self.species_of(handle)
            .is_some_and(|species| species.temperament == Temperament::Passive)
    }

    /// Passive members flee; the others chase the striker.
    pub(super) fn react(
        &mut self,
        territory: usize,
        slot: usize,
        threat: EntityHandle,
        tick: Tick,
    ) {
        let member = self.territories[territory].members[slot].clone();
        let species = self.territories[territory].species(&member).clone();
        if matches!(
            member.plan,
            Plan::Windup(..) | Plan::Charge(..) | Plan::PlantedAttack(..)
        ) || (matches!(member.plan, Plan::Return(_) | Plan::RestAtHome)
            && species.temperament != Temperament::Passive)
        {
            return;
        }
        if let Some(handle) = member.handle
            && let Ok(entity) = self.entity_mut(handle)
        {
            entity.vitals.returning = false;
        }
        match species.temperament {
            Temperament::Passive => {
                let member = &mut self.territories[territory].members[slot];
                if member.plan != Plan::Flee(threat) {
                    member.waypoint = None;
                    member.replan_at = None;
                }
                member.plan = Plan::Flee(threat);
                member.until = after(tick, species.tuning.flee_ticks).unwrap_or(tick);
            }
            Temperament::Defensive | Temperament::Territorial => {
                self.chase(territory, slot, threat, tick);
            }
        }
    }

    pub(super) fn chase(
        &mut self,
        territory: usize,
        slot: usize,
        target: EntityHandle,
        tick: Tick,
    ) {
        let member = self.territories[territory].members[slot].clone();
        let pursue = self.territories[territory]
            .species(&member)
            .tuning
            .pursue_ticks;
        let member = &mut self.territories[territory].members[slot];
        // Repeated hits cannot extend the original deadline indefinitely.
        if !matches!(member.plan, Plan::Pursue(_) | Plan::Recover(_)) {
            member.chase_until = after(tick, pursue).unwrap_or(tick);
        }
        if member.plan != Plan::Pursue(target) {
            member.waypoint = None;
            member.replan_at = None;
            member.blocked_since = None;
        }
        member.plan = Plan::Pursue(target);
    }

    /// Live members near the struck one react to the same striker.
    fn alarm(
        &mut self,
        territory: usize,
        struck: usize,
        origin: Position,
        threat: EntityHandle,
        tick: Tick,
    ) {
        for slot in 0..self.territories[territory].members.len() {
            let member = self.territories[territory].members[slot].clone();
            let species = self.territories[territory].species(&member);
            let radius = species.tuning.alarm_cm;
            let response = species.tuning.herd;
            let kin = member.population == self.territories[territory].members[struck].population;
            if (!kin && !response.assist_companions)
                || !matches!(member.plan, Plan::Graze | Plan::Wander(_) | Plan::Alert(_))
            {
                continue;
            }
            let joins = match species.temperament {
                Temperament::Passive => response.flee_together,
                _ => (kin && response.defend_kin) || (!kin && response.assist_companions),
            };
            let Some(handle) = member.handle.filter(|_| member.remove_at.is_none()) else {
                continue;
            };
            if slot != struck
                && self
                    .entity(handle)
                    .is_ok_and(|entity| in_radius(origin, entity.pose.position, radius))
            {
                if joins {
                    self.react(territory, slot, threat, tick);
                } else if response.alert_together {
                    let member = &mut self.territories[territory].members[slot];
                    member.plan = Plan::Alert(threat);
                    member.until = after(tick, AGGRO_PERIOD_TICKS as u16 * 2).unwrap_or(tick);
                }
            }
        }
    }

    pub(super) fn charge_window(&self, from: Position, to: Position, charge: FaunaCharge) -> bool {
        let dx = i64::from(to.x_cm) - i64::from(from.x_cm);
        let dz = i64::from(to.z_cm) - i64::from(from.z_cm);
        let distance = (dx * dx + dz * dz).isqrt();
        (i64::from(charge.min_cm)..=i64::from(charge.max_cm)).contains(&distance)
            && self.definition.clear_attack_line(from, to)
    }

    pub(super) fn start_charge(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        target: EntityHandle,
        facing: Facing,
        tick: Tick,
    ) {
        let member = self.territories[territory].members[slot].clone();
        let Some(charge) = self.territories[territory].species(&member).charge else {
            return;
        };
        let member = &mut self.territories[territory].members[slot];
        member.plan = Plan::Charge(target, facing);
        member.until = after(tick, charge.charge_ticks).unwrap_or(tick);
        member.charged.clear();
        self.act(handle, EntityAction::Charge, charge.charge_ticks, tick);
    }

    /// A straight run along the telegraphed heading that hits each character once.
    pub(super) fn charge_step(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        (target, facing): (EntityHandle, Facing),
        tick: Tick,
    ) -> MovePose {
        let member = self.territories[territory].members[slot].clone();
        let species = self.territories[territory].species(&member).clone();
        let Some(charge) = species.charge else {
            return pose;
        };
        let profile =
            MoveProfile::new(charge.step_cm, species.run.half_extent_cm()).unwrap_or(species.run);
        let (x, z) = facing_vector(facing);
        let direction = Direction::new(x, z).unwrap_or(Direction::NEUTRAL);
        let mut next = step_movement(&self.definition, pose, profile, direction);
        let territory_state = &self.territories[territory];
        if !territory_state.inside_leash(next.position, species.tuning.leash_margin_cm)
            || !species
                .body(next.position, facing)
                .clear_terrain(&self.definition)
            || (!self.dynamic_contact()
                && self.overlaps_animal(Some(handle), species.body(next.position, facing)))
        {
            next = pose;
        }
        next.facing = facing;
        self.charge_hits(
            territory,
            slot,
            handle,
            next,
            profile.half_extent_cm(),
            charge,
            tick,
        );
        if tick >= member.until || next.position == pose.position {
            let member = &mut self.territories[territory].members[slot];
            member.plan = Plan::Recover(target);
            member.charged.clear();
            member.until = after(tick, RECOVER_TICKS).unwrap_or(tick);
        }
        next
    }

    #[allow(clippy::too_many_arguments)]
    fn charge_hits(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        extent: i32,
        charge: FaunaCharge,
        tick: Tick,
    ) {
        let at = pose.position;
        let torso = self
            .colossal_body(handle)
            .map(|body| super::state::BodyBox { center: at, ..body });
        let charger = self.entity(handle).ok();
        let reach = torso
            .map_or(extent, |body| {
                i32::try_from(body.half_length).unwrap_or(i32::MAX)
            })
            .saturating_add(crate::content::MAX_BODY_REACH_CM)
            .saturating_add(BODY_GAP_CM);
        let struck: Vec<EntityHandle> = self
            .spatial
            .nearby(at, reach)
            .filter(|other| {
                self.entity(*other).is_ok_and(|entity| {
                    entity.character().is_ok_and(|character| {
                        !character.passage_fenced && character.lease.is_some()
                    }) && entity.vitals.hp > 0
                        && {
                            let (center, radius) = torso.map_or((at, extent), |body| {
                                body.nearest_spine(entity.pose.position)
                            });
                            in_radius(
                                center,
                                entity.pose.position,
                                radius + entity.profile.half_extent_cm() + BODY_GAP_CM,
                            )
                            // ADR-0044: bodies now meet at their surfaces, so a charge also
                            // strikes whoever its contact volume runs into.
                            || charger
                                .and_then(|charger| self.contact_gap(charger, pose, entity))
                                .is_some_and(|gap| gap <= i64::from(BODY_GAP_CM))
                        }
                })
            })
            .collect();
        for target in struck {
            let member = &mut self.territories[territory].members[slot];
            if member.charged.contains(&Some(target)) {
                continue;
            }
            member.charged.push(Some(target));
            if let Some(times) = self.strike_times(tick) {
                self.apply_damage(handle, target, times, charge.damage_hp);
            }
        }
    }

    pub(super) fn fauna_strike(
        &mut self,
        handle: EntityHandle,
        target: EntityHandle,
        attack: FaunaAttack,
        tick: Tick,
    ) {
        let ready = self
            .entity(handle)
            .is_ok_and(|entity| tick >= entity.vitals.next_attack);
        if !ready {
            return;
        }
        if let Some(times) = self.strike_times(tick) {
            self.apply_damage(handle, target, times, attack.damage_hp);
        }
        if let Ok(entity) = self.entity_mut(handle) {
            entity.vitals.next_attack = after(tick, attack.cooldown_ticks).unwrap_or(tick);
        }
        self.act(handle, EntityAction::Strike, STRIKE_SHOWN_TICKS, tick);
    }

    /// The nearest live character inside the territory within `radius`.
    pub(super) fn intruder(
        &self,
        territory: usize,
        from: Position,
        radius: i32,
    ) -> Option<EntityHandle> {
        self.spatial
            .nearby(from, radius)
            .filter_map(|handle| {
                let entity = self.entity(handle).ok()?;
                let character = entity.character().ok()?;
                let at = entity.pose.position;
                (character.lease.is_some()
                    && !character.passage_fenced
                    && entity.vitals.hp > 0
                    && self.territories[territory].contains(at)
                    && in_radius(from, at, radius))
                .then_some((handle, at))
            })
            .min_by_key(|&(handle, at)| (squared_distance(from, at), handle))
            .map(|(handle, _)| handle)
    }

    pub(in crate::region) fn act(
        &mut self,
        handle: EntityHandle,
        action: EntityAction,
        ticks: u16,
        tick: Tick,
    ) {
        if let Ok(entity) = self.entity_mut(handle) {
            entity.action = action;
            entity.action_until = after(tick, ticks).unwrap_or(tick);
        }
    }
}
