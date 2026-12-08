//! Outbound player intention builders, rate gating, and in-flight tracking.

use std::time::Duration;

use tbg_world_core::{Direction, Pace, content::Catalog};
use tbg_world_protocol::{
    ClientMsg, EntityLife, EntityRow, Intent, IntentKind, Resync, TransferPhase,
};

use super::budget::STEERING_RESERVE;
use super::types::{
    ACTION_DISMOUNTING, ACTION_MOUNTING, EntityKey, IN_FLIGHT_LIMIT, MOVEMENT_HISTORY_LIMIT,
    PendingMove, RESYNC_INTERVAL, STEERING_SLOTS, SyncError, VIEW_DEADLINE,
};
use super::{ClientStatus, ClientSync, huntable_life};

/// The pace a steering intention holds (ADR-0062).
fn sample_pace(kind: &IntentKind) -> Pace {
    if matches!(kind, IntentKind::Sprint { .. }) {
        Pace::Run
    } else {
        Pace::Walk
    }
}

impl ClientSync {
    /// A walking sample. Tests and scripted clients walk; play goes through
    /// [`Self::prepare_paced_movement`].
    #[cfg(test)]
    pub(in crate::game) fn prepare_movement(
        &self,
        x: i8,
        z: i8,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.prepare_paced_movement(x, z, Pace::Walk, now)
    }

    /// One steering sample at a pace (ADR-0062). A run with no direction is a halt, so it
    /// goes out as the walking intention.
    pub(in crate::game) fn prepare_paced_movement(
        &self,
        x: i8,
        z: i8,
        pace: Pace,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_move(now).then_some(())?;
        let direction = Direction::steer(x, z)?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: if pace == Pace::Run && !direction.is_neutral() {
                IntentKind::Sprint { dir_x: x, dir_z: z }
            } else {
                IntentKind::Steer { dir_x: x, dir_z: z }
            },
        }))
    }

    pub(in crate::game) fn prepare_aim(&self, now: Duration) -> Option<ClientMsg> {
        (self.can_intend(now) && self.target != self.sent_aim).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Aim {
                target: self.target,
            },
        }))
    }

    pub(in crate::game) fn prepare_ride(&self, mount: bool, now: Duration) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: if mount {
                IntentKind::Mount
            } else {
                IntentKind::Dismount
            },
        }))
    }

    pub(in crate::game) fn local_climbing(&self) -> bool {
        self.local_row()
            .is_some_and(|row| row.action == ACTION_MOUNTING || row.action == ACTION_DISMOUNTING)
    }

    pub(in crate::game) fn prepare_attack(
        &self,
        catalog: &Catalog,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        let (entity_id, entity_generation) = self.target?;
        let target = self.combat_row((entity_id, entity_generation))?;
        huntable_life(catalog, target.content_ref, target.life).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::AttackTarget {
                entity_id,
                entity_generation,
            },
        }))
    }

    pub(in crate::game) fn prepare_shoot(
        &self,
        catalog: &Catalog,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        let (entity_id, entity_generation) = self.target?;
        let target = self.combat_row((entity_id, entity_generation))?;
        huntable_life(catalog, target.content_ref, target.life).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::ShootTarget {
                entity_id,
                entity_generation,
            },
        }))
    }

    pub(in crate::game) fn prepare_select_weapon(
        &self,
        weapon_id: u8,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::SelectWeapon { weapon_id },
        }))
    }

    /// ECO04: arm the carried weapon instance at belt position `slot`.
    pub(in crate::game) fn prepare_arm_weapon(&self, slot: u8, now: Duration) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::ArmWeapon { slot },
        }))
    }

    pub(in crate::game) fn prepare_appearance(
        &self,
        ordinal: u8,
        now: Duration,
    ) -> Option<ClientMsg> {
        if !self.can_intend(now) || ordinal > 2 {
            return None;
        }
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::SelectAppearance { ordinal },
        }))
    }

    pub(in crate::game) fn prepare_vault(
        &self,
        revision: u64,
        action: tbg_world_protocol::VaultAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Vault { revision, action },
        }))
    }

    pub(in crate::game) fn prepare_market(
        &self,
        revision: u64,
        prices: u32,
        action: tbg_world_protocol::MarketAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Market {
                revision,
                prices,
                action,
            },
        }))
    }

    pub(in crate::game) fn prepare_craft(
        &self,
        revision: u64,
        catalog: u32,
        action: tbg_world_protocol::CraftAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Craft {
                revision,
                catalog,
                action,
            },
        }))
    }

    /// ECO05: inspect, equip or unequip mount gear at Casa da Montaria.
    pub(in crate::game) fn prepare_mount_gear(
        &self,
        revision: u64,
        action: tbg_world_protocol::GearAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::MountGear { revision, action },
        }))
    }

    /// ADR-0055: inspect, unlock or apply per-individual cosmetic mount skins at Casa da Montaria.
    pub(in crate::game) fn prepare_mount_customization(
        &self,
        intent: tbg_world_protocol::MountIntent,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::MountCustomize(intent),
        }))
    }

    /// ADR-0052: inspect the ranch or buy one listed individual at its quoted terms.
    pub(in crate::game) fn prepare_ranch(
        &self,
        revision: u64,
        action: tbg_world_protocol::RanchAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Ranch { revision, action },
        }))
    }

    /// ADR-0052: ride one owned individual, chosen by its MountInstanceId.
    pub(in crate::game) fn prepare_select_individual(
        &self,
        instance_id: u64,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::SelectIndividual { instance_id },
        }))
    }

    /// ADR-0056: inspect, wear, remove or dye at the view's outfit revision.
    pub(in crate::game) fn prepare_outfit(
        &self,
        revision: u64,
        action: tbg_world_protocol::OutfitAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Outfit { revision, action },
        }))
    }

    pub(in crate::game) fn prepare_world_event(
        &self,
        action: tbg_world_protocol::WorldEventAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::WorldEvent { action },
        }))
    }

    pub(in crate::game) fn prepare_caravan(
        &self,
        revision: u64,
        action: tbg_world_protocol::CaravanAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Caravan { revision, action },
        }))
    }

    pub(in crate::game) fn prepare_clan(
        &self,
        revision: u64,
        action: tbg_world_protocol::ClanAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Clan { revision, action },
        }))
    }

    pub(in crate::game) fn prepare_chat(
        &self,
        action: tbg_world_protocol::ChatAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Chat { action },
        }))
    }

    pub(in crate::game) fn prepare_loot_bag(
        &self,
        action: tbg_world_protocol::LootBagAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::LootBag { action },
        }))
    }

    pub(in crate::game) fn prepare_party(
        &self,
        revision: u64,
        action: tbg_world_protocol::PartyAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Party { revision, action },
        }))
    }

    pub(in crate::game) fn prepare_discovery(
        &self,
        revision: u64,
        action: tbg_world_protocol::DiscoveryAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Discovery { revision, action },
        }))
    }

    /// ADR-0070: an Ancestral Arena request; the authority answers with a fresh view.
    pub(in crate::game) fn prepare_arena(
        &self,
        action: tbg_world_protocol::ArenaAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Arena { action },
        }))
    }

    /// ADR-0067: a Chronicles intention; the server alone decides progress and rewards.
    pub(in crate::game) fn prepare_chronicles(
        &self,
        revision: u64,
        action: tbg_world_protocol::ChronicleAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Chronicles { revision, action },
        }))
    }

    pub(in crate::game) fn prepare_farm(
        &self,
        farmer: u8,
        operation: u8,
        revision: u64,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Farm {
                farmer,
                operation,
                revision,
            },
        }))
    }

    pub(in crate::game) fn prepare_select_mount(
        &self,
        mount_ordinal: u16,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::SelectMount { mount_ordinal },
        }))
    }

    pub(in crate::game) fn prepare_resync(&self, now: Duration) -> Option<ClientMsg> {
        self.can_resync(now).then_some(())?;
        Some(ClientMsg::Resync(Resync {
            client_seq: self.sequence.next_expected(),
            known_region_epoch: self.view.region().map_or(0, |begin| begin.region_epoch),
            known_view_seq: self.view.last_view_seq(),
        }))
    }

    pub(in crate::game) fn record_sent(
        &mut self,
        catalog: &Catalog,
        message: &ClientMsg,
        now: Duration,
    ) -> Result<(), SyncError> {
        let seq = self.sequence.next_expected();
        match message {
            ClientMsg::Intent(Intent {
                kind:
                    kind @ (IntentKind::Steer { dir_x, dir_z } | IntentKind::Sprint { dir_x, dir_z }),
                ..
            }) if self
                .prepare_paced_movement(*dir_x, *dir_z, sample_pace(kind), now)
                .as_ref()
                == Some(message) =>
            {
                let direction =
                    Direction::steer(*dir_x, *dir_z).ok_or(SyncError::InvalidPrediction)?;
                self.movement_context(catalog)
                    .ok_or(SyncError::UnsupportedRegion)?;
                let baseline = self
                    .motion
                    .as_ref()
                    .map(|motion| motion.baseline)
                    .ok_or(SyncError::InvalidPrediction)?;
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.pending_moves.push_back(PendingMove {
                    seq,
                    direction,
                    pace: sample_pace(kind),
                    step: self.step,
                });
                self.last_sample_step = Some(self.step);
                // The sample is expected to apply on this step's tick: it replaces the
                // direction the step opened with.
                let pose = self.replayed(catalog, baseline);
                if let Some(motion) = &mut self.motion {
                    motion.advance(pose);
                }
                self.stats.moves_sent += 1;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::AttackTarget { .. },
                ..
            }) if self.prepare_attack(catalog, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.last_attack = Some(seq);
                self.attack_result = None;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::ShootTarget { .. },
                ..
            }) if self.prepare_shoot(catalog, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.last_attack = Some(seq);
                self.attack_result = None;
            }
            ClientMsg::Intent(Intent {
                kind: kind @ (IntentKind::Dismount | IntentKind::Mount),
                ..
            }) if self.prepare_ride(*kind == IntentKind::Mount, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::SelectWeapon { weapon_id },
                ..
            }) if self.prepare_select_weapon(*weapon_id, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::ArmWeapon { slot },
                ..
            }) if self.prepare_arm_weapon(*slot, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::Vault { revision, action },
                ..
            }) if self.prepare_vault(*revision, *action, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind:
                    IntentKind::Market {
                        revision,
                        prices,
                        action,
                    },
                ..
            }) if self
                .prepare_market(*revision, *prices, *action, now)
                .as_ref()
                == Some(message) =>
            {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.last_market = Some(seq);
                self.market_result = None;
            }
            ClientMsg::Intent(Intent {
                kind:
                    IntentKind::Craft {
                        revision,
                        catalog,
                        action,
                    },
                ..
            }) if self
                .prepare_craft(*revision, *catalog, *action, now)
                .as_ref()
                == Some(message) =>
            {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.last_craft = Some(seq);
                self.craft_result = None;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::MountGear { revision, action },
                ..
            }) if self.prepare_mount_gear(*revision, *action, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.last_gear = Some(seq);
                self.gear_result = None;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::MountCustomize(intent),
                ..
            }) if self.prepare_mount_customization(*intent, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.last_customization = Some(seq);
                self.customization_result = None;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::Ranch { revision, action },
                ..
            }) if self.prepare_ranch(*revision, *action, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.last_ranch = Some(seq);
                self.ranch_result = None;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::SelectIndividual { instance_id },
                ..
            }) if self.prepare_select_individual(*instance_id, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::Outfit { revision, action },
                ..
            }) if self.prepare_outfit(*revision, *action, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.last_outfit = Some(seq);
                self.outfit_result = None;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::WorldEvent { action },
                ..
            }) if self.prepare_world_event(*action, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::Caravan { revision, action },
                ..
            }) if self
                .prepare_caravan(*revision, action.clone(), now)
                .as_ref()
                == Some(message) =>
            {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::Clan { revision, action },
                ..
            }) if self.prepare_clan(*revision, action.clone(), now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::Chat { action },
                ..
            }) if self.prepare_chat(action.clone(), now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::LootBag { action },
                ..
            }) if self.prepare_loot_bag(action.clone(), now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::Party { revision, action },
                ..
            }) if self.prepare_party(*revision, action.clone(), now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::Discovery { revision, action },
                ..
            }) if self.prepare_discovery(*revision, *action, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::Chronicles { revision, action },
                ..
            }) if self
                .prepare_chronicles(*revision, action.clone(), now)
                .as_ref()
                == Some(message) =>
            {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::Life { revision, action },
                ..
            }) if self.prepare_life(*revision, *action, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.last_life = Some(seq);
                self.life_result = None;
            }
            ClientMsg::Intent(Intent {
                kind:
                    IntentKind::Farm {
                        farmer,
                        operation,
                        revision,
                    },
                ..
            }) if self
                .prepare_farm(*farmer, *operation, *revision, now)
                .as_ref()
                == Some(message) =>
            {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::SelectAppearance { ordinal },
                ..
            }) if self.prepare_appearance(*ordinal, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::SelectMount { mount_ordinal },
                ..
            }) if self.prepare_select_mount(*mount_ordinal, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::Aim { target },
                ..
            }) if self.prepare_aim(now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.sent_aim = *target;
            }
            ClientMsg::Resync(_) if self.prepare_resync(now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.outstanding_resync = Some(seq);
                self.last_resync_at = Some(now);
            }
            _ => return Err(SyncError::InvalidSequence),
        }
        self.outstanding.push_back(seq);
        self.budget.spend(now);
        Ok(())
    }

    pub(super) fn combat_row(&self, key: EntityKey) -> Option<EntityRow> {
        self.tracks
            .get(&key)?
            .samples
            .back()
            .map(|sample| sample.row)
    }

    pub(super) fn can_act(&self, now: Duration) -> bool {
        matches!(self.status, ClientStatus::Active)
            && self
                .passage
                .is_none_or(|notice| notice.phase != TransferPhase::Pending)
            && !self.view_stalled(now)
            && self.outstanding.len() < IN_FLIGHT_LIMIT
            && self.sequence.next_expected() < u64::MAX
            && self.view.region().is_some_and(|region| {
                self.combat_row((region.self_entity_id, region.self_entity_generation))
                    .is_some_and(|row| row.life == EntityLife::Live)
            })
    }

    /// An intent other than steering may be sent now without eating steering's reserve:
    /// its message credits and the in-flight slot its one sample per fixed step needs.
    pub(super) fn can_intend(&self, now: Duration) -> bool {
        self.can_act(now)
            && self.outstanding.len() + STEERING_SLOTS < IN_FLIGHT_LIMIT
            && self.budget.allows(now, STEERING_RESERVE)
    }

    pub(in crate::game) fn can_act_now(&self, now: Duration) -> bool {
        self.can_act(now)
    }

    pub(in crate::game) fn movement_due(&self, now: Duration) -> bool {
        self.can_move(now)
    }

    fn can_move(&self, now: Duration) -> bool {
        self.can_act(now)
            && self.budget.allows(now, 0)
            && self.pending_moves.len() < MOVEMENT_HISTORY_LIMIT
            && self.last_sample_step.is_none_or(|step| self.step > step)
    }

    pub(super) fn can_resync(&self, now: Duration) -> bool {
        matches!(self.status, ClientStatus::ResyncPending)
            && self.budget.allows(now, 0)
            && self.outstanding_resync.is_none()
            && self.outstanding.len() < IN_FLIGHT_LIMIT
            && self
                .last_resync_at
                .is_none_or(|at| now.saturating_sub(at) >= RESYNC_INTERVAL)
            && self
                .not_ready_since
                .is_some_and(|since| now.saturating_sub(since) < VIEW_DEADLINE)
            && self.sequence.next_expected() < u64::MAX
    }
}
