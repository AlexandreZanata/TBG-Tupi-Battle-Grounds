//! The region's Dynamic Body Contact pass over every living body (ADR-0044).
//!
//! The region records where every live body stands when the tick begins. Players, the
//! encounter creature, fauna and farmers then propose their own moves through static
//! geometry only, and one deterministic pass resolves every body contact together. A
//! push never triggers a passage, never changes a body's facing and is never an attack.

use std::collections::BTreeMap;

use crate::contact::{BodyPhysics, BodyShape, ContactBody, ContactSolver, ContactStats};
use crate::content::{BodyPhysicsProfile, ContactMode, ContactTuning, PhysicsDefinition};
use crate::entity::{Entity, EntityKind, Riding};
use crate::{EntityHandle, MovePose, MoveProfile};

use super::{PassageEntry, RegionState};

/// The catalog's contact rules for one region; configuration, not checkpointed state.
pub(crate) struct ContactRules {
    tuning: ContactTuning,
    profiles: BTreeMap<String, BodyPhysicsProfile>,
    rider_mass_kg: u32,
}

impl ContactRules {
    /// `None` in legacy mode: the region keeps MOTION08–09 blocking (the rollback path).
    pub(crate) fn new(physics: &PhysicsDefinition, rider_key: &str) -> Option<Self> {
        if physics.contact().mode != ContactMode::Dynamic {
            return None;
        }
        let profiles: BTreeMap<String, BodyPhysicsProfile> = physics
            .profiles()
            .map(|(key, profile)| (key.to_owned(), profile))
            .collect();
        Some(Self {
            tuning: physics.contact(),
            rider_mass_kg: profiles.get(rider_key).map_or(0, |rider| rider.mass_kg),
            profiles,
        })
    }

    pub(super) fn profile(&self, key: &str) -> Option<&BodyPhysicsProfile> {
        self.profiles.get(key)
    }
}

/// Buffers reused by every tick of the region.
#[derive(Default)]
pub(super) struct ContactScratch {
    solver: ContactSolver,
    /// Live bodies at the start of the tick, in entity order: pose and riding state.
    starts: Vec<(EntityHandle, MovePose, u8)>,
    /// Parked mounts their riders are climbing onto this tick.
    locked: Vec<EntityHandle>,
    handles: Vec<EntityHandle>,
    bodies: Vec<ContactBody>,
    stats: ContactStats,
}

impl RegionState {
    pub(crate) fn configure_contact(&mut self, physics: &PhysicsDefinition, rider_key: &str) {
        self.contact = ContactRules::new(physics, rider_key);
    }

    /// Dynamic contact replaces circle blocking in this region.
    pub(super) fn dynamic_contact(&self) -> bool {
        self.contact.is_some()
    }

    /// The last tick's broad-phase and solver counters.
    pub fn contact_stats(&self) -> ContactStats {
        self.contact_scratch.stats
    }

    /// Edge-to-edge distance between `body` standing at `pose` and `other` where it
    /// stands, measured on their contact volumes; `None` in legacy mode.
    pub(super) fn contact_gap(&self, body: &Entity, pose: MovePose, other: &Entity) -> Option<i64> {
        let rules = self.contact.as_ref()?;
        let shape = |entity: &Entity| {
            rules.profile(&entity.content_key).map_or_else(
                || BodyShape::circle(entity.profile.half_extent_cm()),
                |p| p.body,
            )
        };
        let placed = shape(body).placed(pose.position, pose.facing);
        let against = shape(other).placed(other.pose.position, other.pose.facing);
        Some(crate::contact::separation(&placed, &against).gap_cm)
    }

    /// ADR-0044 steering courtesy for fauna: would `own` standing at `next` come within the
    /// gap of another live body's contact volume (`animal_gap_cm` from animals,
    /// `other_gap_cm` from anyone else), and closer than it stood at `before`? Animals
    /// still walk around bodies; the contact pass resolves only what touches anyway.
    pub(super) fn crowds_body(
        &self,
        own: EntityHandle,
        (before, next): (MovePose, MovePose),
        (animal_gap_cm, other_gap_cm): (i32, i32),
    ) -> bool {
        let Ok(body) = self.entity(own) else {
            return false;
        };
        let Some(rules) = self.contact.as_ref() else {
            return false;
        };
        let reach = rules
            .profile(&body.content_key)
            .map_or(body.profile.half_extent_cm(), |profile| {
                profile.body.reach_cm()
            })
            + crate::content::MAX_BODY_REACH_CM
            + animal_gap_cm.max(other_gap_cm);
        self.spatial.nearby(next.position, reach).any(|other| {
            let Ok(entity) = self.entity(other) else {
                return false;
            };
            let disconnected = entity.character().is_ok_and(|actor| actor.lease.is_none());
            if other == own || entity.vitals.hp == 0 || disconnected {
                return false;
            }
            let gap = i64::from(if entity.is_animal() {
                animal_gap_cm
            } else {
                other_gap_cm
            });
            let ahead = self.contact_gap(body, next, entity).unwrap_or(i64::MAX);
            ahead < gap && ahead < self.contact_gap(body, before, entity).unwrap_or(i64::MAX)
        })
    }

    /// C012-I01 measured on contact volumes: a body that the solver holds at another's
    /// surface is still within any reach that covers the gap. This only adds to the
    /// footprint-circle reach, so no strike that reached before is lost (ADR-0044).
    pub(super) fn contact_reach(
        &self,
        from: EntityHandle,
        pose: MovePose,
        to: EntityHandle,
        range_cm: i32,
    ) -> bool {
        let (Ok(body), Ok(other)) = (self.entity(from), self.entity(to)) else {
            return false;
        };
        self.contact_gap(body, pose, other)
            .is_some_and(|gap| gap <= i64::from(range_cm.max(0)))
            && self
                .definition
                .clear_attack_line(pose.position, other.pose.position)
    }

    pub(super) fn begin_contact(&mut self) {
        if self.contact.is_none() {
            return;
        }
        let starts = &mut self.contact_scratch.starts;
        starts.clear();
        starts.extend(
            self.entities
                .values()
                .filter(|entity| entity.vitals.hp > 0)
                .map(|entity| (entity.handle, entity.pose, riding_tag(entity))),
        );
    }

    /// Resolve every proposed move together; passage entries survive only if the
    /// character still stands in the trigger after the contacts were resolved.
    pub(super) fn resolve_contacts(&mut self, mut entries: Vec<PassageEntry>) -> Vec<PassageEntry> {
        let Some(rules) = self.contact.as_ref() else {
            return entries;
        };
        let tuning = rules.tuning.solver();
        let mut scratch = std::mem::take(&mut self.contact_scratch);
        self.gather(rules, &mut scratch);
        let definition = &self.definition;
        let ContactScratch {
            solver,
            handles,
            bodies,
            ..
        } = &mut scratch;
        let resolved = solver.solve(bodies, tuning, |from, to, extent| {
            definition.sweep_axis(from, to, extent)
        });
        for ((&handle, body), out) in handles.iter().zip(bodies.iter()).zip(resolved) {
            if out.position == body.proposed && out.facing == body.facing {
                continue;
            }
            if let Some(entity) = self.entities.get_mut(&handle.id) {
                entity.pose = MovePose {
                    position: out.position,
                    facing: out.facing,
                };
            }
            self.spatial.update(handle, body.proposed, out.position);
        }
        scratch.stats = scratch.solver.stats();
        self.contact_scratch = scratch;
        entries.retain(|entry| {
            let trigger = self.definition.passages()[entry.passage].trigger();
            self.entity(entry.lease.entity())
                .is_ok_and(|entity| trigger.contains(entity.pose.position))
        });
        entries
    }

    fn gather(&self, rules: &ContactRules, scratch: &mut ContactScratch) {
        scratch.locked.clear();
        scratch.handles.clear();
        scratch.bodies.clear();
        scratch
            .locked
            .extend(self.entities.values().filter_map(
                |entity| match entity.character().ok()?.riding {
                    Riding::Mounting { mount, .. } => Some(mount),
                    _ => None,
                },
            ));
        for entity in self.entities.values() {
            if let Some(body) = self.contact_body(rules, entity, scratch) {
                scratch.handles.push(entity.handle);
                scratch.bodies.push(body);
            }
        }
    }

    fn contact_body(
        &self,
        rules: &ContactRules,
        entity: &Entity,
        scratch: &ContactScratch,
    ) -> Option<ContactBody> {
        if entity.vitals.hp == 0 {
            return None;
        }
        let (rider_mass, locked, parked, player) = match &entity.kind {
            EntityKind::Character(actor) => {
                // A disconnected rider in grace never blocks a live actor (MOTION08).
                actor.lease?;
                let climbing = matches!(
                    actor.riding,
                    Riding::Mounting { .. } | Riding::Dismounting { .. }
                );
                let carried = matches!(actor.riding, Riding::Mounted | Riding::Dismounting { .. });
                (
                    carried.then_some(rules.rider_mass_kg),
                    climbing,
                    false,
                    true,
                )
            }
            EntityKind::ParkedMount => (None, scratch.locked.contains(&entity.handle), true, false),
            EntityKind::Farmer(_) | EntityKind::Fauna(_) | EntityKind::Creature(_) => {
                (None, false, false, false)
            }
        };
        let profile = rules
            .profile(&entity.content_key)
            .copied()
            .unwrap_or_else(|| fallback_profile(entity.profile));
        let mut physics = BodyPhysics {
            // The rider adds its weight to the mount: one physical set, one volume.
            mass_kg: profile.mass_kg.saturating_add(rider_mass.unwrap_or(0)),
            mobility_permille: profile.mobility_permille,
            resistance_permille: profile.resistance_permille,
            friction_permille: profile.friction_permille,
            max_push_cm_per_tick: profile.max_push_cm_per_tick,
        };
        if parked {
            physics.mobility_permille = (u32::from(physics.mobility_permille)
                * u32::from(rules.tuning.parked_mobility_permille)
                / 1_000) as u16;
        }
        if locked {
            // Mounting and dismounting animations stay aligned with the saddle.
            physics.mobility_permille = 0;
        }
        let start = scratch
            .starts
            .binary_search_by_key(&entity.handle.id, |(handle, _, _)| handle.id)
            .ok()
            .map(|index| scratch.starts[index])
            .filter(|(handle, _, tag)| *handle == entity.handle && *tag == riding_tag(entity))
            // A body that appeared or changed riding state this tick starts where it is.
            .map_or(entity.pose, |(_, pose, _)| pose);
        Some(ContactBody {
            start: start.position,
            start_facing: start.facing,
            proposed: entity.pose.position,
            facing: entity.pose.facing,
            shape: profile.body,
            extent_cm: entity.profile.half_extent_cm(),
            physics,
            ghost: player
                && (self.in_anti_blocking_zone(start.position)
                    || self.in_anti_blocking_zone(entity.pose.position)),
        })
    }
}

/// A riding state changes the body (mount or rider) and may move it a long way.
fn riding_tag(entity: &Entity) -> u8 {
    match entity.character().map(|actor| actor.riding) {
        Ok(Riding::Mounted) => 1,
        Ok(Riding::Dismounting { .. }) => 2,
        Ok(Riding::OnFoot { .. }) => 3,
        Ok(Riding::Mounting { .. }) => 4,
        Ok(Riding::Unmounted) => 5,
        Err(_) => 0,
    }
}

/// Catalogs validate full coverage; a body without a profile still never passes through.
fn fallback_profile(profile: MoveProfile) -> BodyPhysicsProfile {
    BodyPhysicsProfile {
        mass_kg: 100,
        mobility_permille: 1_000,
        resistance_permille: 300,
        friction_permille: 250,
        max_push_cm_per_tick: 4,
        body: BodyShape::circle(profile.half_extent_cm()),
        tether: None,
    }
}
