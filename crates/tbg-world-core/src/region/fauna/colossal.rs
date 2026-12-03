//! Planted titan attacks resolve once against live actors at the authored contact frame.

use crate::combat::after;
use crate::content::{ColossalContact, PrimaryContact};
use crate::{EntityAction, EntityHandle, MovePose, Position, Tick};

use super::super::{RegionState, encounter::squared_distance};
use super::combat::STRIKE_SHOWN_TICKS;
use super::state::{Plan, facing_vector};

fn rear(pose: MovePose, point: Position) -> bool {
    let (x, z) = facing_vector(pose.facing);
    let dx = i64::from(point.x_cm) - i64::from(pose.position.x_cm);
    let dz = i64::from(point.z_cm) - i64::from(pose.position.z_cm);
    dx * i64::from(x) + dz * i64::from(z) < 0
}

fn inside(
    pose: MovePose,
    point: Position,
    extent: i32,
    action: EntityAction,
    profile: ColossalContact,
) -> bool {
    let radius = match action {
        EntityAction::TailSweep if rear(pose, point) => profile.sweep_radius_cm,
        EntityAction::Bite if !rear(pose, point) => profile.primary_radius_cm,
        EntityAction::Stomp => profile.primary_radius_cm,
        _ => return false,
    };
    squared_distance(pose.position, point) <= i128::from(radius + extent).pow(2)
}

impl RegionState {
    pub(super) fn try_planted_attack(
        &mut self,
        territory: usize,
        slot: usize,
        (target, at, extent): (EntityHandle, Position, i32),
        pose: MovePose,
        profile: ColossalContact,
        tick: Tick,
    ) -> bool {
        let (action, windup) = if rear(pose, at) {
            (EntityAction::TailSweep, profile.sweep_ticks)
        } else {
            let action = match profile.primary {
                PrimaryContact::Stomp => EntityAction::Stomp,
                PrimaryContact::Bite => EntityAction::Bite,
            };
            (action, profile.primary_ticks)
        };
        if !inside(pose, at, extent, action, profile)
            || !self.definition.clear_attack_line(pose.position, at)
        {
            return false;
        }
        let Some(handle) = self.territories[territory].members[slot].handle else {
            return false;
        };
        if self
            .entity(handle)
            .is_ok_and(|e| tick >= e.vitals.next_attack)
        {
            let member = &mut self.territories[territory].members[slot];
            member.plan = Plan::PlantedAttack(target, action);
            member.until = after(tick, windup).unwrap_or(tick);
            self.act(handle, action, windup + 1, tick);
        }
        true
    }

    pub(super) fn resolve_planted_attack(
        &mut self,
        territory: usize,
        slot: usize,
        target: EntityHandle,
        action: EntityAction,
        tick: Tick,
    ) {
        let state = &self.territories[territory];
        let member = state.members[slot].clone();
        let Some(handle) = member.handle else {
            return;
        };
        let Some(attack) = state.species(&member).attack else {
            return;
        };
        let Some(profile) = attack.contact else {
            return;
        };
        let Ok(pose) = self.entity(handle).map(|e| e.pose) else {
            return;
        };
        let margin = state.species(&member).tuning.leash_margin_cm;
        let radius = profile.primary_radius_cm.max(profile.sweep_radius_cm) + 200;
        let victims: Vec<_> = self
            .spatial
            .nearby(pose.position, radius)
            .filter(|&other| {
                (action != EntityAction::Bite || other == target)
                    && self.live_threat(other).is_some_and(|(at, extent)| {
                        state.inside_leash(at, margin)
                            && inside(pose, at, extent, action, profile)
                            && self.definition.clear_attack_line(pose.position, at)
                    })
            })
            .collect();
        for victim in victims {
            if let Some(times) = self.strike_times(tick) {
                self.apply_damage(handle, victim, times, attack.damage_hp);
            }
        }
        if let Ok(entity) = self.entity_mut(handle) {
            entity.vitals.next_attack = after(tick, attack.cooldown_ticks).unwrap_or(tick);
        }
        let member = &mut self.territories[territory].members[slot];
        member.plan = Plan::Recover(target);
        member.until = after(tick, STRIKE_SHOWN_TICKS).unwrap_or(tick);
        self.act(handle, EntityAction::Strike, STRIKE_SHOWN_TICKS, tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Facing, content::Catalog};

    #[test]
    fn rex_bite_and_tail_cover_opposite_sides_of_its_planted_facing() {
        let catalog = Catalog::shipped().unwrap();
        let (_, rex) = catalog.species("tyrannosaurus-rex").unwrap();
        let profile = rex.attack().unwrap().contact.unwrap();
        let pose = MovePose {
            position: Position::new(100, 200),
            facing: Facing::East,
        };
        let front = Position::new(100 + profile.primary_radius_cm, 200);
        let rear = Position::new(100 - profile.sweep_radius_cm, 200);
        assert!(inside(pose, front, 0, EntityAction::Bite, profile));
        assert!(!inside(pose, rear, 0, EntityAction::Bite, profile));
        assert!(inside(pose, rear, 0, EntityAction::TailSweep, profile));
        assert!(!inside(pose, front, 0, EntityAction::TailSweep, profile));
        assert!(!inside(
            pose,
            Position::new(rear.x_cm - 1, 200),
            0,
            EntityAction::TailSweep,
            profile
        ));
    }
}
