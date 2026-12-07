//! Character reservation, spawning, control binding, rehydration, and respawn across regions.

use crate::{
    CharacterId, CharacterReservation, CharacterRevision, ControlLease, EntityHandle, Position,
    RegionId,
};

use super::{WorldError, WorldState};

impl WorldState {
    /// Install the authoritative result of admission or a committed vault operation.
    pub fn set_carried_weapons(
        &mut self,
        handle: EntityHandle,
        mask: u16,
    ) -> Result<(), WorldError> {
        self.owning_region(handle)?
            .set_carried_weapons(handle, mask)
    }

    /// ECO05: install the mount gear persistence confirmed, by mount instance; `spawned` when
    /// the character is entering the world (its HP share is kept instead of its HP).
    pub fn set_mount_gear(
        &mut self,
        handle: EntityHandle,
        gear: std::collections::BTreeMap<u64, Vec<crate::GearPiece>>,
        spawned: bool,
    ) -> Result<(), WorldError> {
        self.owning_region(handle)?
            .set_mount_gear(handle, gear, spawned)
    }

    /// ADR-0056: install the outfit persistence confirmed at `revision`. Install it before
    /// the stored life at a login, so health above the base maximum survives.
    pub fn set_outfit(
        &mut self,
        handle: EntityHandle,
        pieces: Vec<crate::WornPiece>,
        revision: u32,
    ) -> Result<(), WorldError> {
        self.owning_region(handle)?
            .set_outfit(handle, pieces, revision)
    }

    /// ECO06: install the explorer's and each dinosaur's stored health (a login). Nothing
    /// heals here; a dinosaur stored as fallen leaves its explorer on foot.
    pub fn set_life(
        &mut self,
        handle: EntityHandle,
        human_hp: u16,
        mounts: std::collections::BTreeMap<u64, crate::MountHealth>,
        life: u32,
    ) -> Result<(), WorldError> {
        self.owning_region(handle)?
            .set_life(handle, human_hp, mounts, life)
    }

    /// ECO06: install the criminal record persistence confirmed (a login).
    pub fn set_standing(
        &mut self,
        handle: EntityHandle,
        standing: crate::Standing,
    ) -> Result<(), WorldError> {
        self.owning_region(handle)?.set_standing(handle, standing)
    }

    /// ECO06: the stable stood a fallen dinosaur up with `hp`, which the authority computed.
    pub fn recover_mount(
        &mut self,
        handle: EntityHandle,
        instance: u64,
        hp: u16,
    ) -> Result<(), WorldError> {
        self.owning_region(handle)?
            .recover_mount(handle, instance, hp)
    }

    /// ECO06: a consumable healed the explorer (`mount` none) or one standing dinosaur.
    pub fn heal(
        &mut self,
        handle: EntityHandle,
        mount: Option<u64>,
        amount: u16,
    ) -> Result<u16, WorldError> {
        self.owning_region(handle)?.heal(handle, mount, amount)
    }

    /// ECO04: install the carried weapon instances persistence confirmed.
    pub fn set_arsenal(
        &mut self,
        handle: EntityHandle,
        weapons: Vec<crate::ArmedWeapon>,
    ) -> Result<(), WorldError> {
        self.owning_region(handle)?.set_arsenal(handle, weapons)
    }

    /// ADR-0035: the weapons this character owns; carriage never exceeds them.
    pub fn set_entitled_weapons(
        &mut self,
        handle: EntityHandle,
        mask: u16,
    ) -> Result<(), WorldError> {
        self.owning_region(handle)?
            .set_entitled_weapons(handle, mask)
    }
    /// Charge a destination against both occupancy limits before publishing it.
    pub fn reserve_character(
        &mut self,
        region: RegionId,
        character: CharacterId,
    ) -> Result<CharacterReservation, WorldError> {
        self.regions
            .get_mut(&region)
            .ok_or(WorldError::UnknownRegion)?
            .reserve_character(character)
    }

    pub fn release_character_reservation(
        &mut self,
        reservation: CharacterReservation,
    ) -> Result<(), WorldError> {
        self.regions
            .get_mut(&reservation.region)
            .ok_or(WorldError::UnknownRegion)?
            .release_reservation(reservation)
    }

    /// Consume the reservation and publish the character on the same mutation stream.
    pub fn spawn_reserved_character(
        &mut self,
        reservation: CharacterReservation,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<EntityHandle, WorldError> {
        self.spawn_reserved_experienced(reservation, revision, position, 0)
    }

    /// As `spawn_reserved_character`, with stored experience (ADR-0024).
    pub fn spawn_reserved_experienced(
        &mut self,
        reservation: CharacterReservation,
        revision: CharacterRevision,
        position: Position,
        experience: u32,
    ) -> Result<EntityHandle, WorldError> {
        self.spawn_reserved_with_mounts(reservation, revision, position, experience, &[])
    }

    /// As `spawn_reserved_experienced`, with what the character's other mounts
    /// earned before (ADR-0031). `experience` belongs to the starter mount.
    pub fn spawn_reserved_with_mounts(
        &mut self,
        reservation: CharacterReservation,
        revision: CharacterRevision,
        position: Position,
        experience: u32,
        stabled: &[(String, u32)],
    ) -> Result<EntityHandle, WorldError> {
        let region = reservation.region;
        let character = reservation.character;
        self.release_character_reservation(reservation)?;
        let handle =
            self.spawn_experienced_character(region, character, revision, position, experience)?;
        self.owning_region(handle)?
            .stable_experience(handle, stabled)?;
        Ok(handle)
    }

    /// As `spawn_reserved_with_mounts`, with the server's roster of owned dinosaurs
    /// (ADR-0035), each with its own experience (ADR-0052). An empty roster admits an
    /// explorer on foot with no dinosaur.
    pub fn spawn_reserved_with_roster(
        &mut self,
        reservation: CharacterReservation,
        revision: CharacterRevision,
        position: Position,
        experience: u32,
        stabled: &[(String, u32)],
        roster: &[crate::RosterEntry],
    ) -> Result<EntityHandle, WorldError> {
        let handle =
            self.spawn_reserved_with_mounts(reservation, revision, position, experience, stabled)?;
        self.owning_region(handle)?.admit_roster(handle, roster)?;
        Ok(handle)
    }

    /// ADR-0052: a dinosaur the character just acquired joins its live roster, unselected.
    pub fn admit_individual(
        &mut self,
        handle: EntityHandle,
        entry: &crate::RosterEntry,
    ) -> Result<(), WorldError> {
        self.owning_region(handle)?.admit_individual(handle, entry)
    }

    pub fn set_effective_threats(
        &mut self,
        recipient: EntityHandle,
        threats: &[EntityHandle],
    ) -> Result<(), WorldError> {
        self.owning_region(recipient)?
            .set_effective_threats(recipient, threats)
    }

    pub fn spawn_character(
        &mut self,
        region: RegionId,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<EntityHandle, WorldError> {
        self.spawn_experienced_character(region, character, revision, position, 0)
    }

    /// Spawn with stored experience; the matching Evolution form applies at once.
    pub fn spawn_experienced_character(
        &mut self,
        region: RegionId,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
        experience: u32,
    ) -> Result<EntityHandle, WorldError> {
        if self
            .regions
            .values()
            .any(|other| other.character_handle(character).is_some())
        {
            return Err(WorldError::DuplicateCharacter);
        }
        let owner = self
            .regions
            .get_mut(&region)
            .ok_or(WorldError::UnknownRegion)?;
        owner.spawn_character(
            character,
            revision,
            position,
            &self.mount.catalog_key,
            self.mount.movement,
            self.mount.max_hp,
            experience,
        )
    }

    pub fn spawn_creature(&mut self) -> Result<EntityHandle, WorldError> {
        let owner = self
            .regions
            .get_mut(&self.creature_region)
            .ok_or(WorldError::UnknownRegion)?;
        owner.spawn_creature(
            self.creature_home,
            &self.creature.catalog_key,
            self.creature.movement,
            self.creature.max_hp,
        )
    }

    pub fn despawn(&mut self, handle: EntityHandle) -> Result<(), WorldError> {
        self.owning_region(handle)?.despawn(handle)
    }

    /// Call only after the runtime validates the new connection's durable identity.
    pub fn attach_control(&mut self, handle: EntityHandle) -> Result<ControlLease, WorldError> {
        let generation = self.next_session.ok_or(WorldError::CounterExhausted)?;
        let lease = self.owning_region(handle)?.attach(handle, generation)?;
        self.next_session = generation.checked_next();
        Ok(lease)
    }

    /// A stale close fails without detaching the current controller.
    pub fn detach_control(&mut self, lease: ControlLease) -> Result<(), WorldError> {
        self.owning_region(lease.entity())?.detach(lease)
    }

    /// C015-I03. Record a confirmed location revision after the storage worker commits it.
    pub fn confirm_checkpoint(
        &mut self,
        handle: EntityHandle,
        character: CharacterId,
        expected: CharacterRevision,
        committed: CharacterRevision,
    ) -> Result<(), WorldError> {
        self.owning_region(handle)?
            .confirm_checkpoint(handle, character, expected, committed)
    }

    /// Replace a detached lifetime using an authoritative, reconciled location.
    pub fn rehydrate_character(
        &mut self,
        handle: EntityHandle,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<EntityHandle, WorldError> {
        self.owning_region(handle)?
            .rehydrate_character(handle, character, revision, position)
    }

    pub fn expire_detached_combat(&mut self, handle: EntityHandle) -> Result<(), WorldError> {
        self.owning_region(handle)?.expire_detached_combat(handle)
    }

    /// Every defeat, PvE or PvP, returns the explorer to the first active region with a
    /// protected arrival pad: Explorer City in the shipped world (owner decision 2026-12-07).
    /// A world with no such region respawns a PvE defeat on its own pad.
    pub fn respawn_destination(
        &self,
        handle: EntityHandle,
    ) -> Option<(CharacterRevision, super::PassageDestination)> {
        let source = self.region(handle.region)?;
        let (revision, local_pad) = source.respawn_plan(handle)?;
        let home = self.regions().find_map(|region| {
            let position = region.definition().default_spawn_position();
            region
                .definition()
                .is_safe_zone(position)
                .then_some(super::PassageDestination {
                    region: region.id(),
                    position,
                })
        });
        if let Some(home) = home.filter(|home| home.region != handle.region) {
            return Some((revision, home));
        }
        (!source.is_pvp_defeat(handle) || source.definition().is_safe_zone(local_pad)).then_some((
            revision,
            super::PassageDestination {
                region: handle.region,
                position: local_pad,
            },
        ))
    }

    pub fn respawn_character(
        &mut self,
        handle: EntityHandle,
        character: CharacterId,
        revision: CharacterRevision,
        position: Position,
    ) -> Result<(EntityHandle, Option<ControlLease>), WorldError> {
        if self
            .respawn_destination(handle)
            .is_none_or(|(_, d)| d.region != handle.region || d.position != position)
        {
            return Err(WorldError::InvalidPosition);
        }
        self.owning_region(handle)?
            .respawn_character(handle, character, revision, position)
    }

    /// Update the 2-bit public mount cargo tier (0..=3) carried in `EntityRow.standing` bits 6..7.
    pub fn set_cargo_tier(&mut self, handle: EntityHandle, tier: u8) -> Result<(), WorldError> {
        self.owning_region(handle)?.set_cargo_tier(handle, tier)
    }
}
