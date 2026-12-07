//! Runtime dispatch and event-driven replication for physical PvP loot bags and mount caravans.

use std::time::Duration;

use tbg_world_core::{CharacterId, RiskTier};
use tbg_world_protocol::{CaravanAction, LootBagAction, LootBagsView, ResultCode, ServerMsg};
use tokio::sync::oneshot::error::TryRecvError;
use tokio::time::Instant;

use super::PendingOp;
use crate::persistence::{caravan::CaravanRequest, life::bags::BagRequest};
use crate::runtime::Owner;

const BAG_SYNC_INTERVAL: Duration = Duration::from_secs(10);
const CONTRACT_EXPIRY_INTERVAL: Duration = Duration::from_secs(30);

impl Owner {
    pub(crate) fn start_loot_bag(
        &mut self,
        character: CharacterId,
        action: LootBagAction,
    ) -> ResultCode {
        let Some(resident) = self.residents.get_mut(&character) else {
            return ResultCode::Busy;
        };
        if resident.lawless.pending_bag.is_some() {
            return ResultCode::Busy;
        }
        let Some(session) = resident.session.as_ref() else {
            return ResultCode::Busy;
        };
        let Some(entity) = self
            .world
            .region(resident.handle.region)
            .and_then(|r| r.entity_view(resident.handle).ok())
        else {
            return ResultCode::RuleRejected;
        };
        if entity.hp == 0 {
            return ResultCode::RuleRejected;
        }
        let Ok(who) = i64::try_from(character.get()) else {
            return ResultCode::InvalidIntent;
        };
        let Some(slot) = session.reserve_control() else {
            return ResultCode::Busy;
        };
        let req = BagRequest {
            epoch: session.epoch().get(),
            who,
            region_id: resident.handle.region.get() as i64,
            pos_x_cm: entity.pose.position.x_cm,
            pos_z_cm: entity.pose.position.z_cm,
            action,
        };
        let Ok(rx) = self.db.try_loot_bag(req) else {
            return ResultCode::Busy;
        };
        resident.lawless.pending_bag = Some(PendingOp { slot, rx });
        ResultCode::Accepted
    }

    pub(crate) fn start_caravan(
        &mut self,
        character: CharacterId,
        revision: u64,
        action: CaravanAction,
    ) -> ResultCode {
        let lawless_cfg = self.catalog.lawless_or_default().clone();
        let Some(resident) = self.residents.get_mut(&character) else {
            return ResultCode::Busy;
        };
        if resident.lawless.pending_caravan.is_some() {
            return ResultCode::Busy;
        }
        let Some(session) = resident.session.as_ref() else {
            return ResultCode::Busy;
        };
        let Some(region) = self.world.region(resident.handle.region) else {
            return ResultCode::RuleRejected;
        };
        let Ok(entity) = region.entity_view(resident.handle) else {
            return ResultCode::RuleRejected;
        };
        if entity.hp == 0 {
            return ResultCode::RuleRejected;
        }
        let Ok(who) = i64::try_from(character.get()) else {
            return ResultCode::InvalidIntent;
        };
        let Some(slot) = session.reserve_control() else {
            return ResultCode::Busy;
        };
        let mount = region.active_mount_info(resident.handle);
        let (mount_instance, mount_family) = match mount {
            Some((id, key)) => (Some(id), key),
            None => (None, String::new()),
        };
        let risk_label = match region.risk_tier_at(entity.pose.position) {
            RiskTier::Green => "green",
            RiskTier::Yellow => "yellow",
            RiskTier::Red => "red",
        }
        .to_owned();
        let near_service = region
            .definition()
            .settlement_at(entity.pose.position)
            .map(|s| s.id.clone());
        let delivers = matches!(action, CaravanAction::DeliverContract { .. });
        let req = CaravanRequest {
            epoch: session.epoch().get(),
            revision,
            who,
            region_id: resident.handle.region.get() as i64,
            risk_label,
            mount_instance,
            mount_family,
            in_combat: region.is_pvp_tagged(resident.handle),
            near_service,
            action,
            enabled: lawless_cfg.flags.caravans_enabled,
        };
        let Ok(rx) = self.db.try_caravan(lawless_cfg.caravans, req) else {
            return ResultCode::Busy;
        };
        resident.chronicles.caravan_delivery = delivers;
        resident.lawless.pending_caravan = Some(PendingOp { slot, rx });
        ResultCode::Accepted
    }

    pub(super) fn advance_bags_and_caravans(&mut self, now: Instant, running: bool) {
        // 1. Poll in-flight bag list sync.
        if let Some(rx) = &mut self.lawless.bag_sync_rx {
            match rx.try_recv() {
                Ok(Ok(bags)) => {
                    self.lawless.bag_sync_rx = None;
                    if bags != self.lawless.active_bags {
                        self.lawless.active_bags = bags;
                        self.lawless.bags_version = self.lawless.bags_version.saturating_add(1);
                    }
                }
                Ok(Err(_)) | Err(TryRecvError::Closed) => {
                    self.lawless.bag_sync_rx = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if running
            && self.lawless.bag_sync_rx.is_none()
            && (self.lawless.bags_dirty
                || (!self.lawless.active_bags.is_empty() && now >= self.lawless.next_bag_sync))
        {
            self.lawless.bags_dirty = false;
            self.lawless.next_bag_sync = now + BAG_SYNC_INTERVAL;
            if let Ok(rx) = self.db.try_list_loot_bags() {
                self.lawless.bag_sync_rx = Some(rx);
            }
        }

        // 2. Poll transport contract deadline sweep.
        if let Some(rx) = &mut self.lawless.contract_expiry_rx {
            match rx.try_recv() {
                Ok(_) | Err(TryRecvError::Closed) => {
                    self.lawless.contract_expiry_rx = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if running
            && self.lawless.contract_expiry_rx.is_none()
            && now >= self.lawless.next_contract_expiry
        {
            self.lawless.next_contract_expiry = now + CONTRACT_EXPIRY_INTERVAL;
            self.lawless.contract_expiry_rx = self.db.try_expire_contracts().ok();
        }

        // 3. Complete per-resident bag & caravan operations.
        let ids: Vec<CharacterId> = self.residents.keys().copied().collect();
        for cid in ids {
            let mut cargo_update: Option<(tbg_world_core::EntityHandle, u8)> = None;
            {
                let Some(resident) = self.residents.get_mut(&cid) else {
                    continue;
                };
                if let Some(pending) = &mut resident.lawless.pending_bag {
                    match pending.rx.try_recv() {
                        Ok(Ok(outcome)) => {
                            let pending = resident.lawless.pending_bag.take().unwrap();
                            if outcome.changed {
                                self.lawless.bags_dirty = true;
                            }
                            if let Some(session) = resident.session.as_ref() {
                                let _ = session.send(
                                    ServerMsg::LootBagDetail(outcome.detail),
                                    pending.slot,
                                    now,
                                );
                            }
                        }
                        Ok(Err(_)) | Err(TryRecvError::Closed) => {
                            resident.lawless.pending_bag = None;
                        }
                        Err(TryRecvError::Empty) => {}
                    }
                }
                if let Some(pending) = &mut resident.lawless.pending_caravan {
                    match pending.rx.try_recv() {
                        Ok(Ok(outcome)) => {
                            let pending = resident.lawless.pending_caravan.take().unwrap();
                            // ADR-0067: a committed contract delivery feeds `caravan_delivery`.
                            if std::mem::take(&mut resident.chronicles.caravan_delivery)
                                && outcome.view.result == tbg_world_protocol::CaravanResult::Applied
                            {
                                self.chronicles.emit_kind(
                                    cid,
                                    tbg_world_backend::content::QuestObjectiveKind::CaravanDelivery,
                                    tbg_world_backend::quests::ANY,
                                    1,
                                    Some(resident.handle.region),
                                );
                            }
                            if let Some((bal, rev)) = outcome.new_wallet {
                                resident.wallet.balance = bal;
                                resident.wallet.revision = rev;
                            }
                            cargo_update = Some((resident.handle, outcome.cargo_tier));
                            if let Some(session) = resident.session.as_ref() {
                                let _ = session.send(
                                    ServerMsg::Caravan(outcome.view),
                                    pending.slot,
                                    now,
                                );
                            }
                        }
                        Ok(Err(_)) | Err(TryRecvError::Closed) => {
                            resident.lawless.pending_caravan = None;
                        }
                        Err(TryRecvError::Empty) => {}
                    }
                }
            }
            if let Some((handle, tier)) = cargo_update {
                let _ = self.world.set_cargo_tier(handle, tier);
            }
        }

        // 4. Push regional LootBags ONLY to sessions whose bags_sent_version is behind.
        let ver = self.lawless.bags_version;
        for (&cid, resident) in &mut self.residents {
            if resident.lawless.bags_sent_version == ver {
                continue;
            }
            let Some(session) = resident.session.as_ref() else {
                continue;
            };
            let Some(slot) = session.reserve_control() else {
                continue;
            };
            let region_id = resident.handle.region.get() as i64;
            let viewer = cid.get() as i64;
            let bags = self
                .lawless
                .active_bags
                .get(&region_id)
                .map(|list| list.iter().map(|b| b.for_viewer(viewer)).collect())
                .unwrap_or_default();
            if session.send(
                ServerMsg::LootBags(LootBagsView {
                    epoch: session.epoch().get(),
                    bags,
                }),
                slot,
                now,
            ) {
                resident.lawless.bags_sent_version = ver;
            }
        }
    }
}
