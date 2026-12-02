//! Farm fauna AI plan progression, grazing, wandering, fleeing, pursuing, and body-slide steps.

use crate::combat::after;
use crate::content::Temperament;
use crate::movement::glide_to;
use crate::{EntityAction, EntityHandle, MovePose, MoveProfile, Position, Tick};

use super::super::RegionState;
use super::combat::AGGRO_PERIOD_TICKS;
use super::state::{Plan, facing_toward};

/// How far ahead a frightened member aims while it runs.
const FLEE_REACH_CM: i64 = 600;

impl RegionState {
    pub(super) fn plan_step(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        tick: Tick,
    ) -> MovePose {
        let member = self.territories[territory].members[slot];
        let species = self.territories[territory].species(&member).clone();
        if species.temperament == Temperament::Territorial
            && matches!(member.plan, Plan::Graze | Plan::Wander(_))
            && tick.get() % AGGRO_PERIOD_TICKS == 0
            && let Some(intruder) = self.intruder(territory, pose.position, species.tuning.aggro_cm)
        {
            self.chase(territory, slot, intruder, tick);
        }
        let member = self.territories[territory].members[slot];
        match member.plan {
            Plan::Graze => {
                if tick >= member.until {
                    self.choose_plan(territory, slot, tick);
                }
                pose
            }
            Plan::Wander(to) | Plan::Return(to) => {
                let moved = self.body_step(handle, pose, species.walk, to);
                if moved.position == to || moved.position == pose.position || tick >= member.until {
                    self.graze(territory, slot, tick);
                }
                moved
            }
            Plan::Flee(threat) => self.flee_step(territory, slot, handle, pose, threat, tick),
            Plan::Pursue(target) => self.pursue_step(territory, slot, handle, pose, target, tick),
            Plan::Windup(target, facing) => {
                if tick >= member.until {
                    self.start_charge(territory, slot, handle, target, facing, tick);
                } else {
                    self.act(handle, EntityAction::Windup, 2, tick);
                }
                MovePose { facing, ..pose }
            }
            Plan::Charge(target, facing) => {
                self.charge_step(territory, slot, handle, pose, (target, facing), tick)
            }
            Plan::Recover(target) => {
                if tick >= member.until {
                    let state = &mut self.territories[territory].members[slot];
                    state.plan = if tick < state.chase_until {
                        Plan::Pursue(target)
                    } else {
                        Plan::Graze
                    };
                }
                pose
            }
        }
    }

    fn flee_step(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        threat: EntityHandle,
        tick: Tick,
    ) -> MovePose {
        let member = self.territories[territory].members[slot];
        let threat_position = self.entity(threat).ok().map(|entity| entity.pose.position);
        let Some(from) = threat_position.filter(|_| tick < member.until) else {
            self.graze(territory, slot, tick);
            return pose;
        };
        let away_x = i64::from(pose.position.x_cm) - i64::from(from.x_cm);
        let away_z = i64::from(pose.position.z_cm) - i64::from(from.z_cm);
        let length = (away_x * away_x + away_z * away_z).isqrt().max(1);
        let aim = Position::new(
            (i64::from(pose.position.x_cm) + away_x * FLEE_REACH_CM / length) as i32,
            (i64::from(pose.position.z_cm) + away_z * FLEE_REACH_CM / length) as i32,
        );
        let species = self.territories[territory].species(&member).clone();
        let aim = self.territories[territory].clamp(aim, species.run.half_extent_cm());
        self.body_step(handle, pose, species.run, aim)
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
        let member = self.territories[territory].members[slot];
        let species = self.territories[territory].species(&member).clone();
        let target_state = self.entity(target).ok().and_then(|entity| {
            let character = entity.character().ok()?;
            (entity.vitals.hp > 0 && !character.passage_fenced)
                .then_some((entity.pose.position, entity.profile.half_extent_cm()))
        });
        // The leash: a chase ends with time or when the target leaves the habitat.
        let Some((at, extent)) = target_state.filter(|(at, _)| {
            tick < member.chase_until && self.territories[territory].contains(*at)
        }) else {
            let home = self.territories[territory].home;
            let member = &mut self.territories[territory].members[slot];
            member.plan = Plan::Return(home);
            member.until = after(tick, 400).unwrap_or(tick);
            return pose;
        };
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
            return MovePose { facing, ..pose };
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
        if edge <= reach * reach && self.definition.clear_attack_line(pose.position, at) {
            self.fauna_strike(handle, target, attack, tick);
            return MovePose {
                facing: facing_toward(pose.position, at).unwrap_or(pose.facing),
                ..pose
            };
        }
        self.body_step(handle, pose, species.run, at)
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
        if !self.overlaps_animal(Some(handle), species.body(moved.position, moved.facing)) {
            return moved;
        }
        let along_x = Position::new(moved.position.x_cm, pose.position.z_cm);
        let along_z = Position::new(pose.position.x_cm, moved.position.z_cm);
        for slide in [along_x, along_z] {
            if slide != pose.position
                && !self.overlaps_animal(Some(handle), species.body(slide, moved.facing))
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
        let member = self.territories[territory].members[slot];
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
        let member = self.territories[territory].members[slot];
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
