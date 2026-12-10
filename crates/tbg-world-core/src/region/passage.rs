//! Region passage fencing, resumption, and cross-region character transfers (`C017`).

use crate::content::PassageDefinition;
use crate::entity::{Character, Entity, EntityKind, Riding};
use crate::{
    CharacterRevision, ControlLease, Direction, EntityHandle, Facing, MovePose, Position, Tick,
    WorldError,
};

use super::{CharacterReservation, PassageEntry, RegionState};

impl RegionState {
    pub(super) fn resolve_passage_entries(&mut self, entries: &mut Vec<PassageEntry>) {
        entries.retain(|entry| {
            let Ok((passage, _)) = self.passage_for(*entry) else {
                return false;
            };
            if self.definition.road_seam_goal(passage).is_some()
                && let Ok(actor) = self.current_actor(entry.lease)
            {
                // A refused crossing leaves the explorer on the seam. Wait for fresh
                // steering before requesting another transfer.
                actor.held_direction = Direction::NEUTRAL;
            }
            true
        });
    }
    pub(crate) fn passage_for(
        &self,
        entry: PassageEntry,
    ) -> Result<(&PassageDefinition, &Entity), WorldError> {
        let entity = self.entity(entry.lease.entity())?;
        let actor = entity.character()?;
        actor.verify(entry.lease)?;
        if actor.passage_fenced {
            return Err(WorldError::TransferPending);
        }
        self.definition
            .passages()
            .get(entry.passage)
            .filter(|passage| {
                actor.riding.moving()
                    && (!passage.is_portal() || !matches!(actor.riding, Riding::OnFoot { .. }))
                    && self.definition.at_passage(
                        passage,
                        entity.pose.position,
                        entity.profile.half_extent_cm(),
                    )
            })
            .map(|passage| (passage, entity))
            .ok_or(WorldError::InvalidPassage)
    }

    pub(crate) fn fence_passage(&mut self, entry: PassageEntry) -> Result<(), WorldError> {
        self.passage_for(entry)?;
        let vitals = self.entity(entry.lease.entity())?.vitals;
        // ADR-0057: combat-tagged players cannot escape active PvP through a region portal.
        if !vitals.passage_allowed(self.tick) || self.tick < vitals.pvp_tag_until {
            return Err(WorldError::TransferPending);
        }
        let actor = self.current_actor(entry.lease)?;
        actor.passage_fenced = true;
        actor.held_direction = Direction::NEUTRAL;
        Ok(())
    }

    pub(crate) fn resume_passage(&mut self, handle: EntityHandle) -> Result<(), WorldError> {
        let actor = self.entity_mut(handle)?.character_mut()?;
        actor.passage_fenced = false;
        Ok(())
    }

    pub(crate) fn transfer_to(
        &mut self,
        destination: &mut Self,
        source: EntityHandle,
        reservation: &CharacterReservation,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<(EntityHandle, Option<ControlLease>), WorldError> {
        destination.check_reservation(reservation)?;
        // ECO06: the body shown now keeps its health in its pool before the pools travel.
        self.stash_body(source);
        let entity = self.entity(source)?;
        let actor = entity.character()?;
        let walking = self.definition.passages().iter().any(|passage| {
            !passage.is_portal()
                && passage.destination_region() == destination.definition.key()
                && self.definition.at_passage(
                    passage,
                    entity.pose.position,
                    entity.profile.half_extent_cm(),
                )
        });
        let companion = match actor.riding {
            Riding::OnFoot { mount } if walking => self.entity(mount).ok().cloned(),
            _ => None,
        };
        let facing = if walking {
            entity.pose.facing
        } else {
            Facing::North
        };
        // A defeat whose respawn is due returns home across regions, PvE or PvP (C012-I06).
        let pvp_defeat = self.is_pvp_defeat(source);
        let returning_home = self.respawn_plan(source).is_some()
            && destination.definition.default_spawn_position() == position
            && destination.definition.is_safe_zone(position);
        if actor.id != reservation.character || !(actor.passage_fenced || returning_home) {
            return Err(WorldError::InvalidPassage);
        }
        if actor.revision.checked_next() != Some(revision) {
            return Err(WorldError::StaleRevision);
        }
        if !destination
            .definition
            .is_walkable(position, entity.profile.half_extent_cm())
        {
            return Err(WorldError::InvalidPosition);
        }
        let profile = entity.profile;
        let content_key = entity.content_key.clone();
        let character = actor.id;
        let mut vitals = if returning_home {
            crate::combat::Vitals::new(entity.vitals.max_hp)
        } else {
            entity.vitals
        };
        if !returning_home {
            let remaining = vitals
                .spawn_shield_until
                .get()
                .saturating_sub(self.tick.get());
            vitals.spawn_shield_until = Tick::new(destination.tick.get().saturating_add(remaining));
            vitals.pvp_tag_until = Tick::ZERO;
        }
        vitals.next_attack = Tick::ZERO;
        vitals.next_melee = Tick::ZERO;
        vitals.locked_until = Tick::ZERO;
        let connection = actor.lease.map(ControlLease::binding);
        let arrival = destination.allocate_handle()?;
        let lease = connection.map(|binding| {
            ControlLease::new(arrival, character, binding.generation(), destination.run)
        });
        let mut actor = Character::new(character, revision);
        actor.replace_control(lease);
        actor.inherit_loadout(self.entity(source)?.character()?);
        if matches!(
            self.entity(source)?.character()?.riding,
            Riding::OnFoot { .. }
        ) && walking
        {
            actor.riding = Riding::Unmounted;
            if let (Some(mount), Some(instance)) = (&companion, actor.ridden_instance()) {
                actor.mount_health.entry(instance).or_default().hp = Some(mount.vitals.hp);
            }
        }
        if returning_home {
            // ECO06: a new life starts with the explorer's full health; dinosaurs keep theirs.
            actor.life = actor.life.wrapping_add(1);
            actor.human.hp = actor.human.max_hp;
        }

        // C017-I07. Validate and allocate before removing the source. Only
        // insert the destination after its source is absent.
        if let Err(error) = self.despawn(source) {
            destination
                .reusable_generations
                .insert(arrival.id, arrival.generation);
            return Err(error);
        }
        destination.reservations.remove(&character);
        destination.characters.insert(character, arrival);
        destination.spatial.insert(arrival, position);
        destination.entities.insert(
            arrival.id,
            Entity {
                handle: arrival,
                kind: EntityKind::Character(actor),
                pose: MovePose { position, facing },
                content_key,
                profile,
                vitals,
                action: crate::EntityAction::None,
                action_until: Tick::ZERO,
                reload_until: Tick::ZERO,
                action_seq: 0,
                level: 0,
            },
        );
        if returning_home {
            destination.remount(arrival);
            if pvp_defeat {
                destination.protect_pvp_respawn(arrival);
            }
        } else {
            // The arrival starts from a fresh character: armor, natural attack, walking step
            // and public level come back from the ridden individual or the outfit.
            destination.refresh_mount(arrival, super::mount_individual::HpPolicy::Keep);
            if let Some(companion) = companion {
                destination.park_at_road_arrival(arrival, &companion);
            }
        }
        Ok((arrival, lease))
    }

    /// Recreate the existing parked companion beside the walking owner, subject to
    /// the destination's ordinary geometry and entity budget. Its HP is already saved
    /// in the actor's mount pool if it must wait in the roster.
    fn park_at_road_arrival(&mut self, handle: EntityHandle, companion: &Entity) {
        let (Ok(rider), Some(rules)) = (self.entity(handle), self.rider.as_ref()) else {
            return;
        };
        if companion.vitals.hp == 0 {
            return;
        }
        let pose = rider.pose;
        let extent = companion.profile.half_extent_cm();
        let offset = crate::collision::dismount_clearance_cm(
            rules.offset_cm,
            extent,
            rider.profile.half_extent_cm(),
        );
        let Some(at) = self.landing(handle, pose, extent, offset) else {
            return;
        };
        let Ok(mount) = self.spawn(
            EntityKind::ParkedMount,
            at,
            &companion.content_key,
            companion.profile,
            companion.vitals.max_hp,
        ) else {
            return;
        };
        if let Ok(parked) = self.entity_mut(mount) {
            parked.pose.facing = pose.facing;
            parked.vitals.hp = companion.vitals.hp;
        }
        if let Ok(actor) = self
            .entity_mut(handle)
            .and_then(|entity| entity.character_mut())
        {
            actor.riding = Riding::OnFoot { mount };
        }
    }
}
