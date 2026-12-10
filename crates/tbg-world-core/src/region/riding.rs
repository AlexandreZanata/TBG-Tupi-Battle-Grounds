//! Mounting and dismounting (ADR-0027).
//!
//! A mounted character may dismount: it stands still while the rider climbs
//! down, then the rider lands beside the mount, on foot with its own speed
//! and footprint, and the mount stays where it stood as a parked entity. On
//! foot, within reach of its own parked mount, the rider may mount: it stands
//! still while it climbs up, then rides again where the mount stood. Riders
//! on foot cannot use the mount's attack. Roads preserve walking and carry
//! the parked companion when there is room in the destination.

use super::RegionState;
use crate::{
    Direction, EntityHandle, MovePose, MoveProfile, Position, WorldError,
    collision::{BODY_MARGIN_CM, dismount_clearance_cm},
    contact::{BodyShape, separation},
    entity::{EntityKind, Riding},
    movement::facing_axes,
};

/// A request carried in the movement queue, in client order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum RideCommand {
    Dismount,
    Mount,
}

/// The rider's catalog rules, shared by every region.
#[derive(Clone, Debug)]
pub(crate) struct RiderRules {
    pub(crate) key: String,
    pub(crate) profile: MoveProfile,
    pub(crate) range_cm: i32,
    pub(crate) mount_ticks: u16,
    pub(crate) dismount_ticks: u16,
    pub(crate) offset_cm: i32,
    pub(crate) mounted_aim_rear_permille: u16,
}

impl RegionState {
    pub(crate) fn configure_rider(&mut self, rules: RiderRules) {
        self.rider = Some(rules);
    }

    /// Start climbing down or up; the character stops where it stands.
    pub(super) fn begin_ride(
        &mut self,
        handle: EntityHandle,
        command: RideCommand,
    ) -> Result<(), WorldError> {
        let rules = self.rider.clone().ok_or(WorldError::InvalidRide)?;
        let entity = self.entity(handle)?;
        let character = entity.character()?;
        if entity.vitals.hp == 0 || character.passage_fenced {
            return Err(WorldError::InvalidRide);
        }
        let riding = match (command, character.riding) {
            (RideCommand::Dismount, Riding::Mounted) => {
                self.check_entity_capacity()?;
                let landing = self
                    .landing(
                        handle,
                        entity.pose,
                        rules.profile.half_extent_cm(),
                        dismount_clearance_cm(
                            rules.offset_cm,
                            entity.profile.half_extent_cm(),
                            rules.profile.half_extent_cm(),
                        ),
                    )
                    .ok_or(WorldError::InvalidRide)?;
                Riding::Dismounting {
                    ticks_left: rules.dismount_ticks,
                    landing,
                }
            }
            (RideCommand::Mount, Riding::OnFoot { mount }) => {
                let parked = self.entity(mount)?;
                if distance(parked.pose.position, entity.pose.position) > i64::from(rules.range_cm)
                {
                    return Err(WorldError::InvalidRide);
                }
                Riding::Mounting {
                    ticks_left: rules.mount_ticks,
                    mount,
                }
            }
            _ => return Err(WorldError::InvalidRide),
        };
        let actor = self.entity_mut(handle)?.character_mut()?;
        actor.riding = riding;
        actor.held_direction = Direction::NEUTRAL;
        Ok(())
    }

    /// Count down every climb and finish the ones that are done.
    pub(super) fn advance_riding(&mut self) {
        if self.characters.is_empty() {
            return;
        }
        let mut handles = std::mem::take(&mut self.scratch_handles);
        handles.clear();
        for &handle in self.characters.values() {
            if let Ok(entity) = self.entity(handle)
                && let Ok(actor) = entity.character()
                && matches!(
                    actor.riding,
                    Riding::Dismounting { .. } | Riding::Mounting { .. }
                )
            {
                handles.push(handle);
            }
        }
        for &handle in &handles {
            let Ok(entity) = self.entity_mut(handle) else {
                continue;
            };
            let alive = entity.vitals.hp > 0;
            let Ok(actor) = entity.character_mut() else {
                continue;
            };
            match actor.riding {
                Riding::Dismounting {
                    ticks_left,
                    landing,
                } if alive => {
                    if ticks_left > 1 {
                        actor.riding = Riding::Dismounting {
                            ticks_left: ticks_left - 1,
                            landing,
                        };
                    } else {
                        self.finish_dismount(handle, landing);
                    }
                }
                Riding::Mounting { ticks_left, mount } if alive => {
                    if ticks_left > 1 {
                        actor.riding = Riding::Mounting {
                            ticks_left: ticks_left - 1,
                            mount,
                        };
                    } else {
                        self.finish_mount(handle, mount);
                    }
                }
                _ => {}
            }
        }
        self.scratch_handles = handles;
    }

    /// The mount stays as a parked entity; the rider lands beside it.
    fn finish_dismount(&mut self, handle: EntityHandle, landing: Position) {
        let Some(rules) = self.rider.clone() else {
            return;
        };
        // ECO06: the dinosaur keeps the health it has; the rider shows their own.
        self.stash_body(handle);
        let mount_hp = self.entity(handle).map(|e| e.vitals.hp).unwrap_or(1);
        let Ok(entity) = self.entity(handle) else {
            return;
        };
        let (pose, key, profile, max_hp) = (
            entity.pose,
            entity.content_key.clone(),
            entity.profile,
            entity.vitals.max_hp,
        );
        let extent = rules.profile.half_extent_cm();
        let offset = dismount_clearance_cm(rules.offset_cm, profile.half_extent_cm(), extent);
        let neighbors = self.blocking_neighbors(handle, pose.position, offset + 235);
        if !self.landing_is_clear(handle, landing, pose, extent, &neighbors) {
            if let Some(next) = self.landing(handle, pose, extent, offset) {
                // Give observers a fresh target before committing the alternative landing.
                self.set_riding(
                    handle,
                    Riding::Dismounting {
                        ticks_left: 3,
                        landing: next,
                    },
                );
            } else {
                self.set_riding(handle, Riding::Mounted);
            }
            return;
        }
        let parked = self.spawn(
            EntityKind::ParkedMount,
            pose.position,
            &key,
            profile,
            max_hp,
        );
        let Ok(mount) = parked else {
            // No room for the mount: stay mounted.
            self.set_riding(handle, Riding::Mounted);
            return;
        };
        if let Ok(parked) = self.entity_mut(mount) {
            parked.pose.facing = pose.facing;
            parked.vitals.hp = mount_hp.max(1);
        }
        if let Ok(entity) = self.entity_mut(handle) {
            entity.content_key = rules.key;
            entity.profile = rules.profile;
            entity.pose = MovePose {
                position: landing,
                facing: pose.facing,
            };
        }
        self.spatial.update(handle, pose.position, landing);
        self.set_riding(handle, Riding::OnFoot { mount });
        self.refresh_mount(handle, super::mount_individual::HpPolicy::Keep);
        self.load_body(handle);
    }

    /// The rider takes the mount's place and form; the parked entity goes.
    fn finish_mount(&mut self, handle: EntityHandle, mount: EntityHandle) {
        // ECO06: the explorer keeps the health they had on foot.
        self.stash_body(handle);
        let Ok(parked) = self.entity(mount) else {
            self.set_riding(handle, Riding::Mounted);
            return;
        };
        let parked_hp = parked.vitals.hp;
        let parked_max_hp = parked.vitals.max_hp;
        let (pose, key, profile) = (parked.pose, parked.content_key.clone(), parked.profile);
        if let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut())
            && let Some(instance) = actor.ridden_instance()
        {
            actor.mount_health.entry(instance).or_default().hp = Some(parked_hp);
        }
        let _ = self.despawn(mount);
        let Ok(entity) = self.entity_mut(handle) else {
            return;
        };
        let from = entity.pose.position;
        entity.content_key = key;
        entity.profile = profile;
        entity.pose = pose;
        entity.vitals.hp = parked_hp;
        entity.vitals.max_hp = parked_max_hp;
        self.spatial.update(handle, from, pose.position);
        self.set_riding(handle, Riding::Mounted);
        self.load_body(handle);
    }

    fn set_riding(&mut self, handle: EntityHandle, riding: Riding) {
        if let Ok(actor) = self
            .entity_mut(handle)
            .and_then(|entity| entity.character_mut())
        {
            actor.riding = riding;
            actor.held_direction = Direction::NEUTRAL;
        }
    }

    /// Back on the mount after a respawn: the form follows experience again
    /// and a parked mount left behind goes away.
    pub(super) fn remount(&mut self, handle: EntityHandle) {
        // ECO06: a parked dinosaur left behind keeps its health; a fallen one is not ridden.
        let parked = self
            .entity(handle)
            .ok()
            .and_then(|e| e.character().ok())
            .and_then(|c| c.riding.parked());
        let parked_hp = parked.and_then(|p| self.entity(p).ok().map(|e| e.vitals.hp));
        if let (Some(hp), Ok(actor)) = (
            parked_hp,
            self.entity_mut(handle).and_then(|e| e.character_mut()),
        ) && let Some(instance) = actor.ridden_instance()
        {
            actor.mount_health.entry(instance).or_default().hp = Some(hp);
        }
        let owner = self
            .entity(handle)
            .and_then(|e| e.character())
            .is_ok_and(|c| c.roster && !c.individuals.is_empty());
        let standing = self.mount_standing(handle);
        if owner && !standing {
            if let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut()) {
                actor.riding = Riding::Unmounted;
            }
            if let Some(mount) = parked {
                let _ = self.despawn(mount);
            }
            if let Some(rules) = self.rider.clone()
                && let Ok(entity) = self.entity_mut(handle)
            {
                entity.content_key = rules.key;
                entity.profile = rules.profile;
            }
            self.refresh_mount(handle, super::mount_individual::HpPolicy::Keep);
            self.load_body(handle);
            return;
        }
        if owner
            && let Ok(actor) = self.entity_mut(handle).and_then(|e| e.character_mut())
            && actor.riding == Riding::Unmounted
        {
            // The dinosaur stands again: the explorer rides it after respawning.
            actor.riding = Riding::Mounted;
        }
        self.remount_form(handle);
        self.load_body(handle);
    }

    pub(super) fn remount_form(&mut self, handle: EntityHandle) {
        let Ok(entity) = self.entity_mut(handle) else {
            return;
        };
        let Ok(actor) = entity.character_mut() else {
            return;
        };
        if actor.riding == Riding::Unmounted {
            // No dinosaur to climb back on: the explorer stays on foot.
            return;
        }
        let parked = actor.riding.parked();
        let experience = actor.experience;
        let mount_key = actor.mount_key.clone();
        actor.riding = Riding::Mounted;
        if let Some(mount) = parked {
            let _ = self.despawn(mount);
        }
        let stable = self
            .stable_mounts
            .iter()
            .any(|entry| entry.key == mount_key);
        if stable {
            if let Some(form) = self.line_form(&mount_key, experience).cloned()
                && let Ok(entity) = self.entity_mut(handle)
            {
                entity.content_key = form.key;
                entity.profile = form.profile;
                entity.vitals.max_hp = form.max_hp;
                entity.vitals.hp = entity.vitals.hp.min(form.max_hp);
            }
            return;
        }
        if let Some(form) = self
            .forms
            .iter()
            .rev()
            .find(|form| form.experience <= experience)
            .cloned()
            && let Ok(entity) = self.entity_mut(handle)
        {
            entity.content_key = form.key;
            entity.profile = form.profile;
        }
    }

    /// MOTION10: deterministic multi-ring candidate landing check (left -> right
    /// -> back -> diagonals -> front, inner then outer ring), rejecting points
    /// inside static obstacles OR live blocking entities so dismounting never
    /// lands inside another player, parked mount, or animal.
    pub(super) fn landing(
        &self,
        rider: EntityHandle,
        pose: MovePose,
        extent: i32,
        offset: i32,
    ) -> Option<Position> {
        let (forward, left) = facing_axes(pose.facing);
        let neighbors = self.blocking_neighbors(rider, pose.position, offset + 200);
        let at = |fx: i64, lx: i64, dist: i32| {
            let norm = (fx * fx + lx * lx).isqrt().max(1);
            let dx = (forward.0 * fx + left.0 * lx) * i64::from(dist) / (1_000 * norm);
            let dz = (forward.1 * fx + left.1 * lx) * i64::from(dist) / (1_000 * norm);
            Some(Position::new(
                i32::try_from(i64::from(pose.position.x_cm) + dx).ok()?,
                i32::try_from(i64::from(pose.position.z_cm) + dz).ok()?,
            ))
        };
        let directions = [
            (0, 1),   // left (preferred canonical dismount side)
            (0, -1),  // right
            (-1, 0),  // back
            (1, 1),   // front-left
            (1, -1),  // front-right
            (-1, 1),  // back-left
            (-1, -1), // back-right
            (1, 0),   // front
        ];
        for dist in [offset, offset + 35] {
            for (fx, lx) in directions {
                if let Some(point) = at(fx, lx, dist)
                    && self.landing_is_clear(rider, point, pose, extent, &neighbors)
                {
                    return Some(point);
                }
            }
        }
        None
    }

    fn landing_is_clear(
        &self,
        rider: EntityHandle,
        landing: Position,
        mount_pose: MovePose,
        extent: i32,
        neighbors: &[crate::collision::BodyCollider],
    ) -> bool {
        if !self.definition.is_walkable(landing, extent)
            || !crate::collision::point_clear_of_bodies(
                landing,
                extent,
                crate::CollisionCategory::OnFootPlayer,
                neighbors,
            )
        {
            return false;
        }
        // Nearby-body queries exclude the climbing actor, whose mount remains
        // parked here. A blocked flank must never send the rider into its head.
        let Ok(entity) = self.entity(rider) else {
            return false;
        };
        let Some(contact) = self.contact.as_ref() else {
            return true; // The landing rings already clear the legacy circle.
        };
        let Some(mount) = contact.profile(&entity.content_key) else {
            return true;
        };
        let foot = BodyShape::circle(extent).placed(landing, mount_pose.facing);
        let body = mount.body.placed(mount_pose.position, mount_pose.facing);
        separation(&foot, &body).gap_cm >= i64::from(BODY_MARGIN_CM)
    }
}

fn distance(a: Position, b: Position) -> i64 {
    let dx = i64::from(a.x_cm) - i64::from(b.x_cm);
    let dz = i64::from(a.z_cm) - i64::from(b.z_cm);
    (dx * dx + dz * dz).isqrt()
}
