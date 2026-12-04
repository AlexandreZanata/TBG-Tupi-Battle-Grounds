//! Persistent escape and detour intentions, territorial reset and home recovery.

use super::super::{RegionState, encounter::squared_distance};
use super::state::Plan;
use crate::combat::after;
use crate::spatial::in_radius;
use crate::{EntityHandle, Facing, MovePose, MoveProfile, Position, Tick};

const REPLAN_TICKS: u16 = 8;
const HEADINGS: [(i32, i32); 8] = [
    (0, 100),
    (71, 71),
    (100, 0),
    (71, -71),
    (0, -100),
    (-71, -71),
    (-100, 0),
    (-71, 71),
];

impl RegionState {
    pub(super) fn live_threat(&self, handle: EntityHandle) -> Option<(Position, i32)> {
        let entity = self.entity(handle).ok()?;
        let character = entity.character().ok()?;
        (character.lease.is_some() && !character.passage_fenced && entity.vitals.hp > 0)
            .then_some((entity.pose.position, entity.profile.half_extent_cm()))
    }

    pub(super) fn turn_in_place(
        &self,
        handle: EntityHandle,
        pose: MovePose,
        facing: Facing,
    ) -> MovePose {
        if facing == pose.facing
            || self.species_of(handle).is_some_and(|species| {
                self.blocks_fauna_step(
                    handle,
                    species.body(pose.position, pose.facing),
                    species.body(pose.position, facing),
                )
            })
        {
            return pose;
        }
        MovePose { facing, ..pose }
    }

    pub(super) fn retreat(&mut self, territory: usize, slot: usize, handle: EntityHandle) {
        let state = &mut self.territories[territory];
        let member = &mut state.members[slot];
        member.plan = Plan::Return(member.nest.unwrap_or(state.home));
        member.waypoint = None;
        member.replan_at = None;
        member.blocked_since = None;
        if let Ok(entity) = self.entity_mut(handle) {
            entity.vitals.returning = true;
        }
    }

    pub(super) fn flee_step(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        threat: EntityHandle,
        tick: Tick,
    ) -> MovePose {
        let state = &self.territories[territory];
        let member = state.members[slot].clone();
        let Some((from, _)) = self.live_threat(threat).filter(|_| tick < member.until) else {
            self.retreat(territory, slot, handle);
            return pose;
        };
        let species = state.species(&member);
        let run = species.run;
        if let Some(to) = member.waypoint
            && squared_distance(to, from) >= squared_distance(pose.position, from)
            && to != pose.position
        {
            let next = self.body_step(handle, pose, run, to);
            if next.position != pose.position {
                return next;
            }
        }
        if member.replan_at.is_some_and(|due| tick < due) {
            return pose;
        }
        let distance = species.tuning.flee_distance_cm;
        let aim = HEADINGS
            .iter()
            .filter_map(|&(dx, dz)| {
                let raw = Position::new(
                    pose.position.x_cm + dx * distance / 100,
                    pose.position.z_cm + dz * distance / 100,
                );
                let to = state.clamp(raw, run.half_extent_cm());
                let safety = squared_distance(to, from);
                // A cornered herd member can hold its ground instead of pacing between two worse points.
                (safety > squared_distance(pose.position, from)
                    && self.definition.is_walkable(to, run.half_extent_cm())
                    && self.body_step(handle, pose, run, to).position != pose.position)
                    .then_some((safety, to))
            })
            .max_by_key(|(safety, _)| *safety)
            .map(|(_, to)| to);
        let member = &mut self.territories[territory].members[slot];
        member.waypoint = aim;
        member.replan_at = after(tick, REPLAN_TICKS);
        aim.map_or(pose, |to| self.body_step(handle, pose, run, to))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn navigate(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        profile: MoveProfile,
        goal: Position,
        tick: Tick,
    ) -> MovePose {
        let state = &self.territories[territory];
        let member = state.members[slot].clone();
        if let Some(to) = member.waypoint
            && member.replan_at.is_some_and(|due| tick < due)
            && to != pose.position
        {
            return self.body_step(handle, pose, profile, to);
        }
        let direct = self.body_step(handle, pose, profile, goal);
        if direct.position != pose.position || member.replan_at.is_some_and(|due| tick < due) {
            return direct;
        }
        let margin = state.species(&member).tuning.leash_margin_cm;
        let probe = (profile.step_cm() * i32::from(REPLAN_TICKS)).max(80);
        let candidate = HEADINGS
            .iter()
            .filter_map(|&(dx, dz)| {
                let to = Position::new(
                    pose.position.x_cm + dx * probe / 100,
                    pose.position.z_cm + dz * probe / 100,
                );
                (state.inside_leash(to, margin)
                    && self.definition.is_walkable(to, profile.half_extent_cm())
                    && self.body_step(handle, pose, profile, to).position != pose.position)
                    .then_some(to)
            })
            .min_by_key(|&to| squared_distance(to, goal));
        let member = &mut self.territories[territory].members[slot];
        member.waypoint = candidate;
        member.replan_at = after(tick, REPLAN_TICKS);
        candidate.map_or(pose, |to| self.body_step(handle, pose, profile, to))
    }

    pub(super) fn return_step(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        pose: MovePose,
        goal: Position,
        tick: Tick,
    ) -> MovePose {
        let state = &self.territories[territory];
        let member = state.members[slot].clone();
        let species = state.species(&member);
        let walk = species.walk;
        let memory = species.tuning.threat_memory_ticks;
        let quiet = species.tuning.home_recovery_ticks;
        let in_home = in_radius(pose.position, state.home, state.spread.max(100));
        if in_radius(pose.position, goal, walk.half_extent_cm().max(50))
            || (in_home
                && member
                    .blocked_since
                    .is_some_and(|at| crate::combat::elapsed(tick, at, memory)))
        {
            let member = &mut self.territories[territory].members[slot];
            member.plan = Plan::RestAtHome;
            member.until = after(tick, quiet).unwrap_or(tick);
            return pose;
        }
        let moved = self.navigate(territory, slot, handle, pose, walk, goal, tick);
        let since = &mut self.territories[territory].members[slot].blocked_since;
        if squared_distance(moved.position, goal) < squared_distance(pose.position, goal) {
            *since = None;
        } else {
            since.get_or_insert(tick);
        }
        moved
    }

    pub(super) fn recover_at_home(
        &mut self,
        territory: usize,
        slot: usize,
        handle: EntityHandle,
        tick: Tick,
    ) {
        let state = &self.territories[territory];
        let member = state.members[slot].clone();
        let quiet = state.species(&member).tuning.home_recovery_ticks;
        let left = member.until.get().saturating_sub(tick.get());
        if let Ok(entity) = self.entity_mut(handle) {
            let vital = &mut entity.vitals;
            if left == 0 {
                vital.hp = vital.max_hp;
                vital.returning = false;
            } else if left % 10 == 0 {
                let increment = ((u32::from(vital.max_hp) * 10) / u32::from(quiet)).max(1) as u16;
                vital.hp = vital.hp.saturating_add(increment).min(vital.max_hp);
            }
        }
        if left == 0 {
            self.graze(territory, slot, tick);
        }
    }
}
