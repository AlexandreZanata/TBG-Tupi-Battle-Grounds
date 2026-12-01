//! Farm herds: grazing, wandering, alarm, flight, a defensive bite, corpses
//! and respawn (ADR-0024). Herd members never pursue players.

use crate::{
    EntityHandle, Facing, MovePose, MoveProfile, Position, Tick, WorldError,
    combat::after,
    content::{HerdDefinition, HerdTuning},
    entity::{EntityKind, HerdMember},
    movement::glide_to,
    spatial::in_radius,
};

use super::RegionState;

/// How far ahead a frightened member aims while it runs.
const FLEE_REACH_CM: i64 = 600;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Plan {
    Graze,
    Wander(Position),
    Flee(EntityHandle),
}

#[derive(Clone, Copy)]
pub(super) struct Member {
    handle: Option<EntityHandle>,
    plan: Plan,
    until: Tick,
    /// While set, the defeated member stays visible as a corpse.
    remove_at: Option<Tick>,
    respawn_at: Option<Tick>,
    /// The latest striker, bitten back once if it is still in contact.
    retaliate: Option<EntityHandle>,
}

pub(super) struct Herd {
    key: String,
    home: Position,
    walk: MoveProfile,
    run: MoveProfile,
    max_hp: u16,
    experience: u32,
    tuning: HerdTuning,
    members: Vec<Member>,
}

impl Herd {
    fn new(definition: &HerdDefinition, home: Position) -> Option<Self> {
        let extent = definition.footprint_half_extent_cm();
        let empty = Member {
            handle: None,
            plan: Plan::Graze,
            until: Tick::ZERO,
            remove_at: None,
            respawn_at: Some(Tick::ZERO),
            retaliate: None,
        };
        Some(Self {
            key: definition.key().to_owned(),
            home,
            walk: MoveProfile::new(definition.step_cm(), extent)?,
            run: MoveProfile::new(definition.run_step_cm(), extent)?,
            max_hp: definition.max_hp(),
            experience: definition.experience(),
            tuning: definition.tuning(),
            members: vec![empty; usize::from(definition.count())],
        })
    }

    /// Keep a point inside the habitat, minus the member's footprint.
    fn clamp(&self, position: Position) -> Position {
        let reach = self.tuning.habitat_half_extent_cm - self.walk.half_extent_cm();
        let clamp = |value: i32, center: i32| value.clamp(center - reach, center + reach);
        Position::new(
            clamp(position.x_cm, self.home.x_cm),
            clamp(position.z_cm, self.home.z_cm),
        )
    }
}

impl RegionState {
    pub(crate) fn configure_herd(&mut self, definition: &HerdDefinition) -> Result<(), WorldError> {
        let home = self
            .definition
            .spawn_pad_position(definition.home_pad_key())
            .ok_or(WorldError::InvalidContent)?;
        let herd = Herd::new(definition, home).ok_or(WorldError::InvalidContent)?;
        self.herds.push(herd);
        Ok(())
    }

    pub(super) fn advance_herds(&mut self, tick: Tick) {
        for herd in 0..self.herds.len() {
            for slot in 0..self.herds[herd].members.len() {
                self.advance_member(herd, slot, tick);
            }
        }
    }

    /// A player strike landed on a herd member (C012 rules already checked).
    pub(super) fn herd_struck(&mut self, target: EntityHandle, hitter: EntityHandle, tick: Tick) {
        let Ok(entity) = self.entity(target) else {
            return;
        };
        let Some(HerdMember { herd, slot }) = entity.herd_member() else {
            return;
        };
        let (position, defeated) = (entity.pose.position, entity.vitals.hp == 0);
        let tuning = self.herds[herd].tuning;
        let flee_until = after(tick, tuning.flee_ticks).unwrap_or(tick);
        if defeated {
            let member = &mut self.herds[herd].members[slot];
            member.remove_at = Some(after(tick, tuning.corpse_ticks).unwrap_or(tick));
            member.retaliate = None;
            let experience = self.herds[herd].experience;
            self.grant_experience(hitter, experience);
        } else {
            let member = &mut self.herds[herd].members[slot];
            member.plan = Plan::Flee(hitter);
            member.until = flee_until;
            member.retaliate = (tuning.bite_damage_hp > 0).then_some(hitter);
        }
        self.alarm(herd, position, hitter, flee_until);
    }

    /// Every live member near the struck one runs from the same striker.
    fn alarm(&mut self, herd: usize, origin: Position, threat: EntityHandle, until: Tick) {
        let radius = self.herds[herd].tuning.alarm_cm;
        for slot in 0..self.herds[herd].members.len() {
            let member = self.herds[herd].members[slot];
            let Some(handle) = member.handle.filter(|_| member.remove_at.is_none()) else {
                continue;
            };
            if self
                .entity(handle)
                .is_ok_and(|entity| in_radius(origin, entity.pose.position, radius))
            {
                let member = &mut self.herds[herd].members[slot];
                member.plan = Plan::Flee(threat);
                member.until = member.until.max(until);
            }
        }
    }

    fn advance_member(&mut self, herd: usize, slot: usize, tick: Tick) {
        let member = self.herds[herd].members[slot];
        let Some(handle) = member.handle else {
            if member.respawn_at.is_some_and(|due| tick >= due) {
                self.respawn_member(herd, slot, tick);
            }
            return;
        };
        if let Some(remove_at) = member.remove_at {
            if tick >= remove_at {
                let _ = self.despawn(handle);
                let respawn = after(tick, self.herds[herd].tuning.respawn_ticks);
                let member = &mut self.herds[herd].members[slot];
                member.handle = None;
                member.remove_at = None;
                member.respawn_at = respawn;
            }
            return;
        }
        let Ok(pose) = self.entity(handle).map(|entity| entity.pose) else {
            self.herds[herd].members[slot].handle = None;
            return;
        };
        if let Some(striker) = member.retaliate {
            self.bite(herd, slot, handle, striker, tick);
        }
        let next = self.plan_step(herd, slot, pose, tick);
        if let Ok(entity) = self.entity_mut(handle) {
            entity.pose = next;
        }
        self.spatial.update(handle, pose.position, next.position);
    }

    /// One fixed step of the member's current plan.
    fn plan_step(&mut self, herd: usize, slot: usize, pose: MovePose, tick: Tick) -> MovePose {
        let member = self.herds[herd].members[slot];
        let walk = self.herds[herd].walk;
        match member.plan {
            Plan::Graze => {
                if tick >= member.until {
                    self.choose_plan(herd, slot, tick);
                }
                pose
            }
            Plan::Wander(to) => {
                let moved = glide_to(&self.definition, pose, walk, to);
                if moved.position == to || moved.position == pose.position || tick >= member.until {
                    self.graze(herd, slot, tick);
                }
                moved
            }
            Plan::Flee(threat) => self.flee_step(herd, slot, pose, threat, tick),
        }
    }

    fn flee_step(
        &mut self,
        herd: usize,
        slot: usize,
        pose: MovePose,
        threat: EntityHandle,
        tick: Tick,
    ) -> MovePose {
        let threat_position = self.entity(threat).ok().map(|entity| entity.pose.position);
        let Some(from) = threat_position.filter(|_| tick < self.herds[herd].members[slot].until)
        else {
            self.graze(herd, slot, tick);
            return pose;
        };
        let away_x = i64::from(pose.position.x_cm) - i64::from(from.x_cm);
        let away_z = i64::from(pose.position.z_cm) - i64::from(from.z_cm);
        let length = (away_x * away_x + away_z * away_z).isqrt().max(1);
        let aim = Position::new(
            (i64::from(pose.position.x_cm) + away_x * FLEE_REACH_CM / length) as i32,
            (i64::from(pose.position.z_cm) + away_z * FLEE_REACH_CM / length) as i32,
        );
        let herd_state = &self.herds[herd];
        glide_to(
            &self.definition,
            pose,
            herd_state.run,
            herd_state.clamp(aim),
        )
    }

    fn graze(&mut self, herd: usize, slot: usize, tick: Tick) {
        let ticks = self.jitter(self.herds[herd].tuning.graze_ticks);
        let member = &mut self.herds[herd].members[slot];
        member.plan = Plan::Graze;
        member.until = after(tick, ticks).unwrap_or(tick);
        member.retaliate = None;
    }

    /// Keep grazing, or walk to a fresh spot near the herd.
    fn choose_plan(&mut self, herd: usize, slot: usize, tick: Tick) {
        if self.rng.next_u64() % 3 == 0 {
            self.graze(herd, slot, tick);
            return;
        }
        let spread = self.herds[herd].tuning.spread_cm;
        let spot = self.random_spot(herd, spread);
        let ticks = self.herds[herd].tuning.wander_ticks.saturating_mul(3);
        let member = &mut self.herds[herd].members[slot];
        member.plan = Plan::Wander(spot);
        member.until = after(tick, ticks).unwrap_or(tick);
    }

    /// Between half and one and a half times the authored duration.
    fn jitter(&mut self, ticks: u16) -> u16 {
        let base = u64::from(ticks);
        (base / 2 + self.rng.next_u64() % (base + 1)).min(u64::from(u16::MAX)) as u16
    }

    fn random_spot(&mut self, herd: usize, spread: i32) -> Position {
        let span = 2 * u64::try_from(spread).unwrap_or(0) + 1;
        let dx = (self.rng.next_u64() % span) as i32 - spread;
        let dz = (self.rng.next_u64() % span) as i32 - spread;
        let home = self.herds[herd].home;
        self.herds[herd].clamp(Position::new(home.x_cm + dx, home.z_cm + dz))
    }

    fn respawn_member(&mut self, herd: usize, slot: usize, tick: Tick) {
        let spread = self.herds[herd].tuning.spread_cm;
        let position = self.random_spot(herd, spread);
        let state = &self.herds[herd];
        let (key, profile, max_hp) = (state.key.clone(), state.walk, state.max_hp);
        // Capacity or placement failures retry on a later tick.
        let Ok(handle) = self.spawn(
            EntityKind::Herd(HerdMember { herd, slot }),
            position,
            &key,
            profile,
            max_hp,
        ) else {
            return;
        };
        let member = &mut self.herds[herd].members[slot];
        member.handle = Some(handle);
        member.respawn_at = None;
        self.graze(herd, slot, tick);
    }

    /// The defensive bite: once, only in contact, only when ready.
    fn bite(
        &mut self,
        herd: usize,
        slot: usize,
        handle: EntityHandle,
        striker: EntityHandle,
        tick: Tick,
    ) {
        self.herds[herd].members[slot].retaliate = None;
        let tuning = self.herds[herd].tuning;
        let (Ok(member), Ok(target)) = (self.entity(handle), self.entity(striker)) else {
            return;
        };
        if tick < member.vitals.next_attack
            || target.vitals.hp == 0
            || target.character().is_err()
            || !self.contact(member, target)
        {
            return;
        }
        let facing = Facing::from_displacement(
            i64::from(target.pose.position.x_cm) - i64::from(member.pose.position.x_cm),
            i64::from(target.pose.position.z_cm) - i64::from(member.pose.position.z_cm),
        );
        if let Some(times) = self.strike_times(tick) {
            self.apply_damage(handle, striker, times, tuning.bite_damage_hp);
        }
        if let Ok(member) = self.entity_mut(handle) {
            member.vitals.next_attack = after(tick, tuning.bite_cooldown_ticks).unwrap_or(tick);
            if let Some(facing) = facing {
                member.pose.facing = facing;
            }
        }
    }
}
