//! Farm fauna AI plan progression, grazing, wandering, fleeing, pursuing, and body-slide steps.

use crate::combat::after;
use crate::content::Temperament;
use crate::movement::glide_to;
use crate::{EntityAction, EntityHandle, MovePose, MoveProfile, Position, Tick};

use super::super::RegionState;
use super::combat::AGGRO_PERIOD_TICKS;
use super::state::{Plan, facing_toward};

impl RegionState {
    pub(super) fn plan_step(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        tick: Tick,
    ) -> MovePose {
        let (plan, temperament, aggro_cm, leash_margin_cm, walk) = {
            let area = &self.territories[territory];
            let member = &area.members[slot];
            let species = area.species(member);
            (
                member.plan,
                species.temperament,
                species.tuning.aggro_cm,
                species.tuning.leash_margin_cm,
                species.walk,
            )
        };
        if temperament == Temperament::Territorial
            && matches!(plan, Plan::Graze | Plan::Wander(_))
            && tick.get() % AGGRO_PERIOD_TICKS == 0
            && let Some(intruder) = self.intruder(territory, pose.position, aggro_cm)
        {
            self.chase(territory, slot, intruder, tick);
        }
        let (plan, until, chase_until) = {
            let member = &self.territories[territory].members[slot];
            (member.plan, member.until, member.chase_until)
        };
        let engaged = match plan {
            Plan::Pursue(t)
            | Plan::PlantedAttack(t, _)
            | Plan::Windup(t, _)
            | Plan::Charge(t, _)
            | Plan::Recover(t) => Some(t),
            _ => None,
        };
        if let Some(target) = engaged
            && (tick >= chase_until
                || !self.live_threat(target).is_some_and(|(at, _)| {
                    self.territories[territory].inside_leash(at, leash_margin_cm)
                }))
        {
            self.retreat(territory, slot, handle);
            return pose;
        }
        match plan {
            Plan::Graze => {
                if tick >= until {
                    self.choose_plan(territory, slot, tick);
                }
                pose
            }
            Plan::Wander(to) => {
                let moved = self.body_step(handle, pose, walk, to);
                if moved.position == to || moved.position == pose.position || tick >= until {
                    self.graze(territory, slot, tick);
                }
                moved
            }
            Plan::Alert(threat) => {
                if tick >= until || self.live_threat(threat).is_none() {
                    self.graze(territory, slot, tick);
                    return pose;
                }
                let facing = self
                    .live_threat(threat)
                    .and_then(|(at, _)| facing_toward(pose.position, at))
                    .unwrap_or(pose.facing);
                self.turn_in_place(handle, pose, facing)
            }
            Plan::Return(to) => self.return_step(territory, slot, handle, pose, to, tick),
            Plan::RestAtHome => {
                self.recover_at_home(territory, slot, handle, tick);
                pose
            }
            Plan::Flee(threat) => self.flee_step(territory, slot, handle, pose, threat, tick),
            Plan::Pursue(target) => self.pursue_step(territory, slot, handle, pose, target, tick),
            Plan::Windup(target, facing) => {
                if tick >= until {
                    self.start_charge(territory, slot, handle, target, facing, tick);
                } else {
                    self.act(handle, EntityAction::Windup, 2, tick);
                }
                self.turn_in_place(handle, pose, facing)
            }
            Plan::PlantedAttack(target, action) => {
                if tick >= until {
                    self.resolve_planted_attack(territory, slot, target, action, tick);
                }
                pose
            }
            Plan::Charge(target, facing) => {
                self.charge_step(territory, slot, handle, pose, (target, facing), tick)
            }
            Plan::Recover(target) => {
                if tick >= until {
                    let state = &mut self.territories[territory].members[slot];
                    state.plan = Plan::Pursue(target);
                }
                pose
            }
        }
    }

    fn pursue_step(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        target: EntityHandle,
        tick: Tick,
    ) -> MovePose {
        let member = self.territories[territory].members[slot].clone();
        let species = self.territories[territory].species(&member).clone();
        let Some((at, extent)) = self.live_threat(target) else {
            return pose;
        };
        if let Some(contact) = species.attack.and_then(|attack| attack.contact) {
            if self.try_planted_attack(territory, slot, (target, at, extent), pose, contact, tick) {
                return pose;
            }
        }
        if let Some(charge) = species.charge
            && tick >= member.next_charge
            && self.charge_window(pose.position, at, charge)
            && let Some(facing) = facing_toward(pose.position, at)
        {
            let member = &mut self.territories[territory].members[slot];
            member.plan = Plan::Windup(target, facing);
            member.until = after(tick, charge.windup_ticks).unwrap_or(tick);
            member.next_charge = after(tick, charge.cooldown_ticks).unwrap_or(tick);
            self.act(handle, EntityAction::Windup, 2, tick);
            return self.turn_in_place(handle, pose, facing);
        }
        let Some(attack) = species.attack else {
            return pose;
        };
        let edge = i64::from(pose.position.x_cm - at.x_cm).pow(2)
            + i64::from(pose.position.z_cm - at.z_cm).pow(2);
        // The head is half a body length ahead of the center: strike from
        // there, so a long animal does not walk into its target.
        let front = species.half_length.max(species.run.half_extent_cm());
        let reach = i64::from(attack.range_cm + front + extent);
        if attack.contact.is_none()
            && ((edge <= reach * reach && self.definition.clear_attack_line(pose.position, at))
                || self.contact_reach(handle, pose, target, attack.range_cm))
        {
            self.fauna_strike(handle, target, attack, tick);
            let facing = facing_toward(pose.position, at).unwrap_or(pose.facing);
            return self.turn_in_place(handle, pose, facing);
        }
        let moved = self.navigate(territory, slot, handle, pose, species.run, at, tick);
        let blocked = &mut self.territories[territory].members[slot].blocked_since;
        if moved.position != pose.position
            && super::super::encounter::squared_distance(moved.position, at)
                < super::super::encounter::squared_distance(pose.position, at)
        {
            *blocked = None;
        } else {
            let since = *blocked.get_or_insert(tick);
            if crate::combat::elapsed(tick, since, species.tuning.threat_memory_ticks) {
                self.retreat(territory, slot, handle);
            }
        }
        moved
    }

    /// One step toward `to` that never enters another animal's body:
    /// the full step, else one axis, else none.
    pub(super) fn body_step(
        &self,
        handle: EntityHandle,
        pose: MovePose,
        profile: MoveProfile,
        to: Position,
    ) -> MovePose {
        let moved = glide_to(&self.definition, pose, profile, to);
        let Some(species) = self.species_of(handle) else {
            return moved;
        };
        let before = species.body(pose.position, pose.facing);
        if !self.blocks_fauna_step(handle, before, species.body(moved.position, moved.facing)) {
            return moved;
        }
        let along_x = Position::new(moved.position.x_cm, pose.position.z_cm);
        let along_z = Position::new(pose.position.x_cm, moved.position.z_cm);
        for slide in [along_x, along_z] {
            if slide != pose.position
                && !self.blocks_fauna_step(handle, before, species.body(slide, moved.facing))
            {
                return MovePose {
                    position: slide,
                    facing: moved.facing,
                };
            }
        }
        pose
    }

    pub(super) fn graze(&mut self, territory: usize, slot: usize, tick: Tick) {
        let member = self.territories[territory].members[slot].clone();
        let ticks = self.jitter(
            self.territories[territory]
                .species(&member)
                .tuning
                .graze_ticks,
        );
        let member = &mut self.territories[territory].members[slot];
        member.plan = Plan::Graze;
        member.until = after(tick, ticks).unwrap_or(tick);
    }

    /// Keep grazing, or walk to a fresh spot near home.
    fn choose_plan(&mut self, territory: usize, slot: usize, tick: Tick) {
        if self.rng.next_u64() % 3 == 0 {
            self.graze(territory, slot, tick);
            return;
        }
        let member = self.territories[territory].members[slot].clone();
        let species = self.territories[territory].species(&member).clone();
        let spot = self.random_spot(territory, species.walk.half_extent_cm());
        let member = &mut self.territories[territory].members[slot];
        member.plan = Plan::Wander(spot);
        member.until = after(tick, species.tuning.wander_ticks.saturating_mul(3)).unwrap_or(tick);
    }

    /// Between half and one and a half times the authored duration.
    fn jitter(&mut self, ticks: u16) -> u16 {
        let base = u64::from(ticks);
        (base / 2 + self.rng.next_u64() % (base + 1)).min(u64::from(u16::MAX)) as u16
    }

    pub(super) fn random_spot(&mut self, territory: usize, extent: i32) -> Position {
        let spread = self.territories[territory].spread;
        let span = 2 * u64::try_from(spread).unwrap_or(0) + 1;
        let dx = (self.rng.next_u64() % span) as i32 - spread;
        let dz = (self.rng.next_u64() % span) as i32 - spread;
        let home = self.territories[territory].home;
        self.territories[territory].clamp(Position::new(home.x_cm + dx, home.z_cm + dz), extent)
    }
}
