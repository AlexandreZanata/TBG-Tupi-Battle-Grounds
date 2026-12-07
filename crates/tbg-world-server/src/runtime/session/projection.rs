//! Recipient-specific AOI snapshot projection onto wire `EntityRow`s (`C006`).

use std::{
    collections::{BTreeMap, HashMap},
    hash::{BuildHasherDefault, Hasher},
    sync::Arc,
};

use tbg_world_core::{EntityHandle, EntityView, RegionState, ViewCandidates, content::Catalog};
use tbg_world_protocol::{EntityRow, RiderPose, Snapshot};

use super::{Projection, SessionState};

/// Fast non-cryptographic hasher for internal per-tick `EntityHandle` tables (not attacker-seeded).
#[derive(Default)]
struct HandleHasher(u64);

impl Hasher for HandleHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = self.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ u64::from(byte);
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0 ^ value).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }
}

/// Cached recipient-independent entity row and rider metadata built once per projection pass.
struct CachedRow {
    row: EntityRow,
    aim_target: Option<EntityHandle>,
    parked_mount: Option<EntityHandle>,
    ticks_left: u8,
    landing_delta_cm: Option<(i16, i16)>,
}

/// Work one projection pass shares between its views: each cell range's AOI candidates and
/// each entity's public row, built once. It describes the world as the pass found it, so a
/// pass that changes the world (a detach) starts afresh with `ProjectionPass::default()`.
#[derive(Default)]
pub(in crate::runtime) struct ProjectionPass {
    candidates: ViewCandidates,
    /// `None` marks an entity whose row cannot be represented; each view holding it fails
    /// (C006-I07).
    rows: HashMap<EntityHandle, Option<CachedRow>, BuildHasherDefault<HandleHasher>>,
}

impl SessionState {
    pub(in crate::runtime) fn will_project(&self, region: &RegionState) -> bool {
        self.force_view || region.tick().get().is_multiple_of(2)
    }

    pub(in crate::runtime) fn publish(
        &mut self,
        region: &RegionState,
        catalog: &Catalog,
        appearances: &BTreeMap<EntityHandle, super::Look>,
        pass: &mut ProjectionPass,
    ) -> Projection {
        let tick = region.tick().get();
        if !self.force_view && !tick.is_multiple_of(2) {
            return Projection::Idle;
        }
        let recipient = self.lease.entity();
        let Ok(handles) = region.project_handles_with(
            &mut pass.candidates,
            recipient,
            &self.previous,
            region.effective_threats(recipient),
        ) else {
            return Projection::Failed;
        };
        let Some(view_seq) = self.view_seq.checked_add(1) else {
            return Projection::Failed;
        };
        // Sized up front: collecting through `Option` cannot see the length and regrows.
        let mut rows = Vec::with_capacity(handles.len());
        for &handle in &handles {
            let Some(cached) = pass.rows.entry(handle).or_insert_with(|| {
                let entity = region.visible_entity_view(handle).ok()?;
                cached_row(region, catalog, appearances, &entity)
            }) else {
                return Projection::Failed;
            };
            let mut row = cached.row.clone();
            row.rider = rider(&handles, cached);
            rows.push(row);
        }
        let Ok(attack_ready_tick) = region.attack_ready_tick(recipient) else {
            return Projection::Failed;
        };
        let Ok(experience) = region.character_experience(recipient) else {
            return Projection::Failed;
        };
        let Ok(stamina) = region.stamina_reading(recipient) else {
            return Projection::Failed;
        };
        self.snapshots.send_replace(Some(Arc::new(Snapshot {
            region_epoch: self.epoch.get(),
            view_seq,
            server_tick: tick,
            last_applied_move_seq: self.last_applied,
            last_resolved_client_seq: self.last_resolved,
            self_attack_ready_tick: attack_ready_tick.get(),
            self_experience: experience,
            self_stamina: stamina,
            rows,
        })));
        self.previous = handles;
        self.view_seq = view_seq;
        self.force_view = false;
        Projection::Published(self.previous.len())
    }
}

/// Builds the cached recipient-independent wire row and rider metadata once per pass.
fn cached_row(
    region: &RegionState,
    catalog: &Catalog,
    appearances: &BTreeMap<EntityHandle, super::Look>,
    entity: &EntityView<'_>,
) -> Option<CachedRow> {
    let row = public_row(region, catalog, appearances, entity)?;
    let ticks_left = u8::try_from(entity.climb_ticks_left).ok()?;
    let landing_delta_cm = entity.landing.and_then(|p| {
        Some((
            i16::try_from(p.x_cm.checked_sub(entity.pose.position.x_cm)?).ok()?,
            i16::try_from(p.z_cm.checked_sub(entity.pose.position.z_cm)?).ok()?,
        ))
    });
    Some(CachedRow {
        row,
        aim_target: entity.aim_target,
        parked_mount: entity.parked_mount,
        ticks_left,
        landing_delta_cm,
    })
}

/// The recipient-independent part of a row; `rider` is filled per view.
fn public_row(
    region: &RegionState,
    catalog: &Catalog,
    appearances: &BTreeMap<EntityHandle, super::Look>,
    entity: &EntityView<'_>,
) -> Option<EntityRow> {
    Some(EntityRow {
        entity_id: entity.handle.id.get(),
        entity_generation: entity.handle.generation.get(),
        content_ref: catalog.content_ref(entity.content)?,
        x_cm: entity.pose.position.x_cm,
        z_cm: entity.pose.position.z_cm,
        facing: entity.pose.facing as u8,
        hp: entity.hp,
        max_hp: entity.max_hp,
        life: match entity.life {
            tbg_world_core::EntityLife::Live => tbg_world_protocol::EntityLife::Live,
            tbg_world_core::EntityLife::Returning => tbg_world_protocol::EntityLife::Returning,
            tbg_world_core::EntityLife::Defeated => tbg_world_protocol::EntityLife::Defeated,
            tbg_world_core::EntityLife::Parked => tbg_world_protocol::EntityLife::Parked,
        },
        action: match entity.action {
            tbg_world_core::EntityAction::None => 0,
            tbg_world_core::EntityAction::Strike => 1,
            tbg_world_core::EntityAction::Windup => 2,
            tbg_world_core::EntityAction::Charge => 3,
            tbg_world_core::EntityAction::Mounting => 4,
            tbg_world_core::EntityAction::Dismounting => 5,
            tbg_world_core::EntityAction::Shoot => 6,
            tbg_world_core::EntityAction::Reload => 7,
            tbg_world_core::EntityAction::DualAttack => 8,
            tbg_world_core::EntityAction::Working => 9,
            tbg_world_core::EntityAction::Stomp => tbg_world_protocol::ACTION_STOMP,
            tbg_world_core::EntityAction::Bite => tbg_world_protocol::ACTION_BITE,
            tbg_world_core::EntityAction::TailSweep => tbg_world_protocol::ACTION_TAIL_SWEEP,
        },
        weapon_id: entity.weapon_id,
        action_seq: entity.action_seq,
        rider: None,
        // ECO05: the saddle and armor visuals ride beside the PvP bits.
        pvp_flags: region.player_combat_flags(entity.handle) | region.gear_visuals(entity.handle),
        appearance: appearances.get(&entity.handle).map_or(0, |look| look.wire),
        level: entity.level,
        standing: region.standing_flags(entity.handle),
    })
}

/// Rider hints reference rows of this view by their one-based position.
fn rider(handles: &[EntityHandle], cached: &CachedRow) -> Option<RiderPose> {
    if cached.aim_target.is_none()
        && cached.parked_mount.is_none()
        && cached.ticks_left == 0
        && cached.landing_delta_cm.is_none()
    {
        return None;
    }
    // `project_handles_with` returns handles in order, so a binary search finds the same row
    // a scan would, without a scan per aiming rider.
    debug_assert!(handles.windows(2).all(|pair| pair[0] < pair[1]));
    let index = |handle| handles.binary_search(&handle).map_or(0, |i| (i + 1) as u8);
    let hint = RiderPose {
        aim_row: cached.aim_target.map_or(0, index),
        parked_row: cached.parked_mount.map_or(0, index),
        ticks_left: cached.ticks_left,
        landing_delta_cm: cached.landing_delta_cm,
    };
    (hint != RiderPose::default()).then_some(hint)
}
