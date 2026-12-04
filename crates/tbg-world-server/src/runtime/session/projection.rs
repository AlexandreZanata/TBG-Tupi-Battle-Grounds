//! Recipient-specific AOI snapshot projection onto wire `EntityRow`s (`C006`).

use std::{collections::BTreeMap, sync::Arc};

use tbg_world_core::{EntityHandle, RegionState, content::Catalog};
use tbg_world_protocol::{EntityRow, PlayerIdentities, PlayerIdentityRow, ServerMsg, Snapshot};
use tokio::time::Instant;

use super::{Projection, SessionState};
use crate::persistence::VersionedIdentity;

type PresentPlayer = (u8, Option<Arc<VersionedIdentity>>);

const _: () =
    assert!(tbg_world_core::MAX_CHARACTERS_PER_REGION <= tbg_world_protocol::MAX_PLAYER_IDENTITIES);

impl SessionState {
    pub(in crate::runtime) fn publish(
        &mut self,
        region: &RegionState,
        catalog: &Catalog,
        players: &BTreeMap<EntityHandle, PresentPlayer>,
        now: Instant,
    ) -> Projection {
        let tick = region.tick().get();
        if !self.force_view && !tick.is_multiple_of(2) {
            return Projection::Idle;
        }
        let recipient = self.lease.entity();
        let Ok(view) = region.project_view(
            recipient,
            &self.previous,
            region.effective_threats(recipient),
        ) else {
            return Projection::Failed;
        };
        let Some(view_seq) = self.view_seq.checked_add(1) else {
            return Projection::Failed;
        };
        let index = |handle| {
            view.iter()
                .position(|e| e.handle == handle)
                .map_or(0, |i| (i + 1) as u8)
        };
        let rows = view
            .iter()
            .map(|entity| {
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
                        tbg_world_core::EntityLife::Returning => {
                            tbg_world_protocol::EntityLife::Returning
                        }
                        tbg_world_core::EntityLife::Defeated => {
                            tbg_world_protocol::EntityLife::Defeated
                        }
                        tbg_world_core::EntityLife::Parked => {
                            tbg_world_protocol::EntityLife::Parked
                        }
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
                        tbg_world_core::EntityAction::TailSweep => {
                            tbg_world_protocol::ACTION_TAIL_SWEEP
                        }
                    },
                    weapon_id: entity.weapon_id,
                    action_seq: entity.action_seq,
                    // ECO05: the saddle and armor visuals ride beside the PvP bits.
                    pvp_flags: region.player_combat_flags(entity.handle)
                        | region.gear_visuals(entity.handle),
                    appearance: players.get(&entity.handle).map_or(0, |player| player.0),
                    rider: {
                        let hint = tbg_world_protocol::RiderPose {
                            aim_row: entity.aim_target.map_or(0, index),
                            parked_row: entity.parked_mount.map_or(0, index),
                            ticks_left: u8::try_from(entity.climb_ticks_left).ok()?,
                            landing_delta_cm: entity.landing.and_then(|p| {
                                Some((
                                    i16::try_from(p.x_cm.checked_sub(entity.pose.position.x_cm)?)
                                        .ok()?,
                                    i16::try_from(p.z_cm.checked_sub(entity.pose.position.z_cm)?)
                                        .ok()?,
                                ))
                            }),
                        };
                        (hint != Default::default()).then_some(hint)
                    },
                    level: entity.level,
                    standing: region.standing_flags(entity.handle),
                })
            })
            .collect::<Option<Vec<_>>>();
        let Some(rows) = rows else {
            return Projection::Failed;
        };
        let Ok(attack_ready_tick) = region.attack_ready_tick(recipient) else {
            return Projection::Failed;
        };
        let Ok(experience) = region.character_experience(recipient) else {
            return Projection::Failed;
        };
        self.publish_player_identities(view.iter().map(|entity| entity.handle), players, now);
        self.snapshots.send_replace(Some(Arc::new(Snapshot {
            region_epoch: self.epoch.get(),
            view_seq,
            server_tick: tick,
            last_applied_move_seq: self.last_applied,
            last_resolved_client_seq: self.last_resolved,
            self_attack_ready_tick: attack_ready_tick.get(),
            self_experience: experience,
            rows,
        })));
        self.previous = view.iter().map(|entity| entity.handle).collect();
        self.view_seq = view_seq;
        self.force_view = false;
        Projection::Published(self.previous.len())
    }

    fn publish_player_identities(
        &mut self,
        visible: impl Iterator<Item = EntityHandle>,
        players: &BTreeMap<EntityHandle, PresentPlayer>,
        now: Instant,
    ) {
        if !self.wants_player_identities {
            return;
        }
        let current: Vec<_> = visible
            .filter_map(|handle| Some((handle, players.get(&handle)?.1.clone()?)))
            .collect();
        if self.identities_sent.as_ref() == Some(&current) {
            return;
        }
        let Some(slot) = self.reserve_control() else {
            return;
        };
        let rows = current
            .iter()
            .map(|(handle, identity)| PlayerIdentityRow {
                entity_id: handle.id.get(),
                generation: handle.generation.get(),
                display_name: identity.profile.display_name.clone(),
                player_id: identity.profile.player_id.clone(),
            })
            .collect();
        let view = PlayerIdentities {
            epoch: self.epoch.get(),
            rows,
        };
        if self.send(ServerMsg::PlayerIdentities(view), slot, now) {
            self.identities_sent = Some(current);
        }
    }
}
