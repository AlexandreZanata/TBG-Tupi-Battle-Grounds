//! Region movement input queue, dynamic body collision slide, and passage detection (`MOTION08`).

use std::collections::BTreeMap;

use crate::collision::{BodyCollider, CollisionCategory, sweep_and_slide};
use crate::entity::{EntityKind, Riding};
use crate::step_movement;
use crate::{
    ClientSeq, ControlLease, Direction, EntityHandle, IngressOrder, MoveProfile, Pace, Position,
    Runner, WorldError,
};

use super::{
    LoadoutCommand, MAX_APPLIED_PER_LEASE, MAX_PENDING_PER_LEASE, MAX_PENDING_PER_REGION,
    MovementResult, PassageEntry, PendingMove, RegionState, RideCommand,
};

/// A ride or loadout command holds no movement setting of its own.
const HALT: (Direction, Pace) = (Direction::NEUTRAL, Pace::Walk);

impl RegionState {
    pub(crate) fn enqueue_movement(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        direction: Direction,
        pace: Pace,
    ) -> Result<IngressOrder, WorldError> {
        self.enqueue_input(lease, client_seq, (direction, pace), None, None)
    }

    /// ADR-0027: mount and dismount requests share the movement order.
    pub(crate) fn enqueue_ride(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        command: RideCommand,
    ) -> Result<IngressOrder, WorldError> {
        self.enqueue_input(lease, client_seq, HALT, Some(command), None)
    }

    /// ADR-0030: weapon & stable-mount switches share the ordered input queue.
    pub(crate) fn enqueue_loadout(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        command: LoadoutCommand,
    ) -> Result<IngressOrder, WorldError> {
        self.enqueue_input(lease, client_seq, HALT, None, Some(command))
    }

    fn enqueue_input(
        &mut self,
        lease: ControlLease,
        client_seq: ClientSeq,
        (direction, pace): (Direction, Pace),
        ride: Option<RideCommand>,
        loadout: Option<LoadoutCommand>,
    ) -> Result<IngressOrder, WorldError> {
        let ingress = self.next_ingress.ok_or(WorldError::CounterExhausted)?;
        let entity = self.entity(lease.entity())?;
        let actor = entity.character()?;
        actor.verify(lease)?;
        if actor.passage_fenced || entity.vitals.hp == 0 {
            return Err(WorldError::TransferPending);
        }
        if actor.latest_enqueued.is_some_and(|last| client_seq <= last) {
            return Err(WorldError::StaleSequence);
        }
        if self.pending.len() >= MAX_PENDING_PER_REGION
            || self
                .pending
                .iter()
                .filter(|item| item.lease == lease)
                .count()
                >= MAX_PENDING_PER_LEASE
        {
            return Err(WorldError::CommandCapacity);
        }
        self.current_actor(lease)?.latest_enqueued = Some(client_seq);
        self.pending.push_back(PendingMove {
            lease,
            client_seq,
            ingress,
            direction,
            pace,
            ride,
            loadout,
        });
        self.next_ingress = ingress.checked_next();
        Ok(ingress)
    }

    pub(super) fn apply_movement_inputs(&mut self) -> Vec<MovementResult> {
        if self.pending.is_empty() {
            return Vec::new();
        }
        let mut results = Vec::with_capacity(self.pending.len());
        let mut applied = BTreeMap::new();
        for _ in 0..self.pending.len() {
            let Some(input) = self.pending.pop_front() else {
                break;
            };
            let count = applied.entry(input.lease.entity()).or_insert(0);
            let defeated = self
                .entity(input.lease.entity())
                .is_ok_and(|entity| entity.vitals.hp == 0);
            let resolution = match self.current_actor(input.lease) {
                Ok(actor) if actor.passage_fenced || defeated => Err(WorldError::TransferPending),
                Ok(_) if *count >= MAX_APPLIED_PER_LEASE => {
                    self.pending.push_back(input);
                    continue;
                }
                Ok(actor) => {
                    *count += 1;
                    if input.ride.is_none() && input.loadout.is_none() {
                        actor.held_direction = input.direction;
                        actor.pace = input.pace;
                    }
                    Ok(())
                }
                Err(error) => Err(error),
            };
            let resolution = match (resolution, input.ride, input.loadout) {
                (Ok(()), Some(command), _) => self.begin_ride(input.lease.entity(), command),
                (Ok(()), None, Some(command)) => self.apply_loadout(input.lease.entity(), command),
                (resolution, _, _) => resolution,
            };
            results.push(MovementResult {
                lease: input.lease,
                client_seq: input.client_seq,
                ingress: input.ingress,
                resolution,
            });
        }
        results
    }

    pub(super) fn integrate_movement(&mut self) -> Vec<PassageEntry> {
        let mut entries = Vec::new();
        if self.characters.is_empty() {
            return entries;
        }
        // Collect character handles in deterministic entity_id order using reusable scratch
        // storage so each mover queries the live SpatialIndex without per-tick Vec allocation.
        let mut movers = std::mem::take(&mut self.scratch_handles);
        movers.clear();
        for &handle in self.characters.values() {
            if let Ok(entity) = self.entity(handle)
                && let EntityKind::Character(actor) = &entity.kind
                && !actor.passage_fenced
                && entity.vitals.hp > 0
                && actor.riding.moving()
            {
                movers.push(handle);
            }
        }
        movers.sort_unstable_by_key(|handle| handle.id);

        for &handle in &movers {
            let Ok((old_pose, profile, direction, category, lease, riding)) =
                self.entity(handle).and_then(|entity| {
                    let actor = entity.character()?;
                    let cat = if actor.riding == Riding::Mounted {
                        CollisionCategory::MountedPlayer
                    } else {
                        CollisionCategory::OnFootPlayer
                    };
                    // ADR-0062: a running tick integrates the running step.
                    let profile = if actor.running {
                        self.running_profile(entity.profile, actor.riding)
                    } else {
                        entity.profile
                    };
                    Ok((
                        entity.pose,
                        profile,
                        actor.held_direction,
                        cat,
                        actor.lease,
                        actor.riding,
                    ))
                })
            else {
                continue;
            };
            let old_position = old_pose.position;
            let next_pose = if self.dynamic_contact() {
                // ADR-0044: propose through static geometry only, exactly as the owner's
                // prediction does; bodies resolve together after every mover proposed.
                step_movement(&self.definition, old_pose, profile, direction)
            } else {
                let neighbors = self.blocking_neighbors(handle, old_position, 260);
                let allow_escape = self.in_anti_blocking_zone(old_position);
                sweep_and_slide(
                    &self.definition,
                    old_pose,
                    profile,
                    direction,
                    category,
                    &neighbors,
                    allow_escape,
                )
            };
            let road = lease.and_then(|_| {
                self.definition
                    .outbound_road_at(next_pose.position, profile, direction)
            });
            if let Ok(entity) = self.entity_mut(handle) {
                entity.pose = next_pose;
            }
            self.spatial
                .update(handle, old_position, next_pose.position);
            let Some(lease) = lease else {
                continue;
            };
            if let Some(passage) = road {
                entries.push(PassageEntry { lease, passage });
            } else if old_position != next_pose.position
                && let Some(passage) = self.definition.passages().iter().position(|passage| {
                    let trigger = passage.trigger();
                    (!passage.is_portal() || matches!(riding, Riding::Mounted | Riding::Unmounted))
                        && !trigger.contains(old_position)
                        && trigger.contains(next_pose.position)
                        && self.definition.road_seam_goal(passage).is_none()
                })
            {
                entries.push(PassageEntry { lease, passage });
            }
        }
        self.scratch_handles = movers;
        entries
    }

    /// Nearby live blocking entity colliders from the spatial broad-phase (MOTION08).
    pub(super) fn blocking_neighbors(
        &self,
        exclude: EntityHandle,
        center: Position,
        radius_cm: i32,
    ) -> Vec<BodyCollider> {
        self.spatial
            .nearby(center, radius_cm + self.extended_body_reach_cm)
            .filter(|&candidate| candidate != exclude)
            .filter_map(|candidate| {
                let mut collider = self.blocking_collider(candidate)?;
                if self.extended_body_reach_cm > 0
                    && collider.category == CollisionCategory::FarmCreature
                    && let Some(body) = self.colossal_body(candidate)
                {
                    (collider.center, collider.radius_cm) = body.nearest_spine(center);
                }
                Some(collider)
            })
            .collect()
    }

    pub(super) fn blocking_collider(&self, candidate: EntityHandle) -> Option<BodyCollider> {
        let entity = self.entity(candidate).ok()?;
        if entity.vitals.hp == 0 {
            return None;
        }
        let category = match &entity.kind {
            EntityKind::Character(actor) => {
                // A disconnected rider in grace must not blockade a live actor.
                actor.lease?;
                match actor.riding {
                    Riding::Mounted | Riding::Dismounting { .. } => {
                        CollisionCategory::MountedPlayer
                    }
                    Riding::OnFoot { .. } | Riding::Mounting { .. } | Riding::Unmounted => {
                        CollisionCategory::OnFootPlayer
                    }
                }
            }
            EntityKind::Farmer(_) => CollisionCategory::OnFootPlayer,
            EntityKind::ParkedMount => CollisionCategory::ParkedMount,
            EntityKind::Fauna(_) => CollisionCategory::FarmCreature,
            EntityKind::Creature(_) => CollisionCategory::HostileCreature,
        };
        Some(BodyCollider {
            center: entity.pose.position,
            radius_cm: entity.profile.half_extent_cm(),
            category,
        })
    }

    /// Chokepoint safeguard: passages, arrival pads, and Casa da Montaria yard
    /// allow overlap separation so crowds never deadlock key settlement areas.
    pub(super) fn in_anti_blocking_zone(&self, at: Position) -> bool {
        self.definition.in_anti_blocking_zone(at)
    }
}

impl RegionState {
    /// The step a body that walks `profile` takes while it runs (ADR-0062).
    fn running_profile(&self, profile: MoveProfile, riding: Riding) -> MoveProfile {
        let runner = if riding == Riding::Mounted {
            Runner::Mount
        } else {
            Runner::Explorer
        };
        self.run_rules
            .and_then(|rules| {
                MoveProfile::new(
                    rules.run_step_cm(runner, profile.step_cm()),
                    profile.half_extent_cm(),
                )
            })
            .unwrap_or(profile)
    }
}
