//! Unified modular-monolith `BackendEngine` coordinating all transactional domains and economy reconciliation.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::accounts::{AccountRole, AccountService, AuthConfig, IssuedSession};
use crate::admin::AdminAuditLogEntry;
use crate::combat_rules::{AbilityActivationOutcome, CombatCooldowns};
use crate::content::{BackendCatalog, EquipSlot};
use crate::crafting::CraftingReceipt;
use crate::equipment::{DerivedStats, EquipmentLoadout, repair_cost_tokens};
use crate::error::{BackendError, BackendResult};
use crate::gateway::GatewayRouter;
use crate::ids::{
    AccountId, CharacterId, ItemInstanceId, ListingId, MailId, OperationId, SeededRng,
    SessionGeneration, TimestampMs, TradeId, Uuid128, WorldId,
};
use crate::inventory::CharacterInventory;
use crate::items::{ItemLocation, ItemStore};
use crate::ledger::{LedgerAuditReport, WalletLedger};
use crate::live_content::LiveContentManager;
use crate::loot::{
    KillPosition, KillRewardKey, KillRewardLedger, KillRewardOutcome, MAX_KILL_REWARD_DISTANCE_CM,
    roll_loot_table,
};
use crate::marketplace::{
    ListingStatus, MarketListing, MarketSearchPage, MarketSearchQuery, MarketTransaction,
    MarketplaceStore,
};
use crate::npc_shop::{NpcCommerceReceipt, NpcShopState};
use crate::observability::BackendMetrics;
use crate::progression::CharacterProfile;
use crate::quests::QuestStore;
use crate::rolling_deploy::{RollingDeployController, WorkerSlot};
use crate::social::{
    MAX_INBOX_MAILS, MAX_MAIL_BODY_BYTES, MAX_MAIL_SUBJECT_BYTES, MAX_MAIL_TTL_MS, MailMessage,
    SocialStore,
};
use crate::storage::PersonalStorage;
use crate::territories::TerritoryStore;
use crate::trade::{TradeSession, TradeState};
use crate::transactions::{
    DomainEvent, OperationReceipt, OperationStatus, OutboxQueue, ReceiptCheck, ReceiptStore,
    fingerprint_payload,
};
use crate::world_events::WorldEventStore;

/// Full reconciliation report asserting zero ledger drift, zero negative balances, and zero duplicate items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EconomyReconciliation {
    pub ledger: LedgerAuditReport,
    pub unique_instances_checked: usize,
    pub total_trade_reserved_tokens: i64,
}

/// Complete authoritative backend engine coordinating every domain across a single transaction boundary.
#[derive(Debug, Clone)]
pub struct BackendEngine {
    pub world_id: WorldId,
    /// Persistence availability switch (when `false`, economic writes fail closed cleanly).
    pub db_available: bool,
    pub content: LiveContentManager,
    pub accounts: AccountService,
    next_character_id: CharacterId,
    pub characters: BTreeMap<CharacterId, CharacterProfile>,
    pub inventories: BTreeMap<CharacterId, CharacterInventory>,
    pub storages: BTreeMap<CharacterId, PersonalStorage>,
    pub equipment: BTreeMap<CharacterId, EquipmentLoadout>,
    pub items: ItemStore,
    pub ledger: WalletLedger,
    pub receipts: ReceiptStore,
    pub outbox: OutboxQueue,
    pub kill_rewards: KillRewardLedger,
    pub combat: CombatCooldowns,
    pub npc_shops: NpcShopState,
    pub trades: BTreeMap<TradeId, TradeSession>,
    pub marketplace: MarketplaceStore,
    pub crafting_receipts: Vec<CraftingReceipt>,
    pub quests: QuestStore,
    pub world_events: WorldEventStore,
    pub social: SocialStore,
    pub territories: TerritoryStore,
    pub deploy: RollingDeployController,
    pub gateway: GatewayRouter,
    pub(crate) admin_audit: Vec<AdminAuditLogEntry>,
    /// Audit ids come from a counter, not the log length: the in-memory log
    /// is trimmed, and an id must never be reused.
    next_audit_id: u64,
    pub metrics: BackendMetrics,
    /// When `maintenance::run_maintenance` last swept.
    pub(crate) last_maintenance_ms: TimestampMs,
}

impl BackendEngine {
    pub fn new(
        world_id: WorldId,
        catalog: BackendCatalog,
        auth_config: AuthConfig,
        now_ms: TimestampMs,
    ) -> Self {
        let npc_shops = NpcShopState::from_catalog(&catalog);
        let territories = TerritoryStore::from_catalog(&catalog);
        let active_rev = catalog.revision;
        let mut deploy = RollingDeployController::default();
        let mut gateway = GatewayRouter::new();
        for rid in ["capital", "outer_forest"] {
            deploy.register_region(rid, WorkerSlot::A, now_ms);
            let _ = gateway.update_route(rid, WorkerSlot::A, 1, false);
        }
        let metrics = BackendMetrics {
            db_available: true,
            content_active_revision: active_rev,
            active_regions: 2,
            ..BackendMetrics::default()
        };

        Self {
            world_id,
            db_available: true,
            content: LiveContentManager::new(catalog, now_ms),
            accounts: AccountService::new(auth_config),
            next_character_id: 1,
            characters: BTreeMap::new(),
            inventories: BTreeMap::new(),
            storages: BTreeMap::new(),
            equipment: BTreeMap::new(),
            items: ItemStore::default(),
            ledger: WalletLedger::default(),
            receipts: ReceiptStore::default(),
            outbox: OutboxQueue::default(),
            kill_rewards: KillRewardLedger::default(),
            combat: CombatCooldowns::default(),
            npc_shops,
            trades: BTreeMap::new(),
            marketplace: MarketplaceStore::default(),
            crafting_receipts: Vec::new(),
            quests: QuestStore::default(),
            world_events: WorldEventStore::default(),
            social: SocialStore::default(),
            territories,
            deploy,
            gateway,
            admin_audit: Vec::new(),
            next_audit_id: 1,
            last_maintenance_ms: now_ms,
            metrics,
        }
    }

    pub fn catalog(&self) -> &BackendCatalog {
        self.content.active()
    }

    pub fn set_db_available(&mut self, available: bool) {
        self.db_available = available;
        self.metrics.db_available = available;
    }

    fn ensure_db_available(&mut self) -> BackendResult<()> {
        if !self.db_available {
            self.metrics.economic_tx_failures_total += 1;
            return Err(BackendError::DatabaseUnavailable(
                "authoritative PostgreSQL unavailable; economic mutation failed closed".into(),
            ));
        }
        Ok(())
    }

    /// Creates a persistent character owned by `account_id` with starter inventory, storage, equipment, and wallet.
    pub fn create_character(
        &mut self,
        account_id: AccountId,
        display_name: &str,
        region_id: &str,
    ) -> BackendResult<CharacterId> {
        self.ensure_db_available()?;
        let trimmed = display_name.trim();
        if !(3..=24).contains(&trimmed.len()) {
            return Err(BackendError::InvalidInput(
                "display_name must be 3..=24 chars".into(),
            ));
        }
        let character_id = self.next_character_id;
        self.accounts.attach_character(account_id, character_id)?;
        self.next_character_id += 1;
        let catalog = self.content.active().clone();
        let profile = CharacterProfile::new(
            self.world_id,
            account_id,
            character_id,
            trimmed.to_string(),
            region_id.to_string(),
            &catalog,
        );
        self.characters.insert(character_id, profile);
        self.inventories.insert(
            character_id,
            CharacterInventory::new(character_id, &catalog),
        );
        self.storages
            .insert(character_id, PersonalStorage::new(character_id, &catalog));
        self.equipment
            .insert(character_id, EquipmentLoadout::new(character_id));
        self.ledger.ensure_wallet(character_id);
        Ok(character_id)
    }

    /// Authenticates and verifies `session_generation` + character ownership before executing player commands.
    pub fn authorize_character_command(
        &mut self,
        access_token: &str,
        command_generation: SessionGeneration,
        character_id: CharacterId,
        now_ms: TimestampMs,
    ) -> BackendResult<AccountId> {
        let auth = match self
            .accounts
            .authenticate(access_token, Some(command_generation), now_ms)
        {
            Ok(a) => a,
            Err(e) => {
                self.metrics.auth_failures_total += 1;
                return Err(e);
            }
        };
        self.accounts.verify_character_owner(
            auth.account_id,
            auth.session_generation,
            character_id,
        )?;
        Ok(auth.account_id)
    }

    /// Computes canonical derived stats for `character_id`.
    pub fn derived_stats(&self, character_id: CharacterId) -> BackendResult<DerivedStats> {
        let profile = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?;
        let equip = self
            .equipment
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("equipment {character_id}")))?;
        Ok(equip.compute_derived_stats(self.catalog(), profile, &self.items))
    }

    /// Equips an item instance from character inventory into `slot`.
    pub fn equip_item(
        &mut self,
        character_id: CharacterId,
        instance_id: ItemInstanceId,
        slot: EquipSlot,
    ) -> BackendResult<Option<ItemInstanceId>> {
        self.ensure_db_available()?;
        let catalog = self.content.active().clone();
        let profile = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?
            .clone();
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        let equip = self
            .equipment
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("equipment".into()))?;
        equip.equip(&catalog, &profile, &mut self.items, inv, instance_id, slot)
    }

    /// Unequips an item instance from `slot` back into character inventory.
    pub fn unequip_item(
        &mut self,
        character_id: CharacterId,
        slot: EquipSlot,
    ) -> BackendResult<ItemInstanceId> {
        self.ensure_db_available()?;
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        let equip = self
            .equipment
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("equipment".into()))?;
        equip.unequip(&mut self.items, inv, slot)
    }

    /// Repairs a damaged unique item instance atomically by burning `reward_token`.
    pub fn repair_item(
        &mut self,
        character_id: CharacterId,
        instance_id: ItemInstanceId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<i64> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("repair_item", &(character_id, instance_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let inst = self
            .items
            .get(instance_id)
            .ok_or_else(|| BackendError::NotFound("item instance not found".into()))?;
        if inst.owner_character_id != Some(character_id) {
            return Err(BackendError::PermissionDenied("not item owner".into()));
        }
        if !held_by(&inst.location, character_id) {
            return Err(BackendError::ItemUnavailable("item is in escrow".into()));
        }
        let cost = repair_cost_tokens(inst.durability, inst.max_durability);
        if cost > 0 {
            self.ledger
                .debit_to_burn(character_id, cost, operation_id, "item_repair", now_ms)?;
        }
        if let Some(inst_mut) = self.items.get_mut(instance_id) {
            inst_mut.durability = inst_mut.max_durability;
        }
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "repair_item",
            fp,
            &cost,
            now_ms,
        )?;
        Ok(cost)
    }

    /// Settles a creature defeat idempotently under `(world_id, region_run_id, spawn_ordinal)` (`BE006`),
    /// requiring the defeating character to share the creature's region and stand within
    /// `MAX_KILL_REWARD_DISTANCE_CM` of the defeat position.
    #[allow(clippy::too_many_arguments)]
    pub fn settle_creature_kill_reward(
        &mut self,
        character_id: CharacterId,
        creature_id: &str,
        kill_pos: &KillPosition,
        key: KillRewardKey,
        rng: &mut SeededRng,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<KillRewardOutcome> {
        self.ensure_db_available()?;
        // The receipt is checked first so a reused operation id with another
        // payload is a conflict, never someone else's settled outcome.
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("kill_reward", &(character_id, creature_id, kill_pos, key))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        if let Some(existing) = self.kill_rewards.get(&key) {
            return Ok(existing.clone());
        }

        let catalog = self.content.active().clone();
        let creature = catalog
            .creatures
            .get(creature_id)
            .ok_or_else(|| BackendError::NotFound(format!("creature {creature_id}")))?;
        let profile = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?;
        if kill_pos.region_id != creature.region_id {
            return Err(BackendError::OutOfRange(format!(
                "creature {creature_id} belongs to region {}, got {}",
                creature.region_id, kill_pos.region_id
            )));
        }
        if profile.region_id != kill_pos.region_id {
            return Err(BackendError::OutOfRange(format!(
                "character in region {}, creature {} defeated in {}",
                profile.region_id, creature_id, kill_pos.region_id
            )));
        }
        if !profile.within_radius_cm(kill_pos.x_cm, kill_pos.z_cm, MAX_KILL_REWARD_DISTANCE_CM) {
            return Err(BackendError::OutOfRange(format!(
                "character outside max kill reward range ({MAX_KILL_REWARD_DISTANCE_CM} cm) of {creature_id}"
            )));
        }
        let drops = roll_loot_table(&catalog, &creature.loot_table_id, rng)?;

        // Every drop together is rehearsed before any state changes, so a
        // later drop cannot fail after an earlier one landed.
        let rewards: Vec<(String, u32)> = drops
            .iter()
            .map(|drop| (drop.item_id.clone(), drop.qty))
            .collect();
        self.rehearse_rewards(character_id, &catalog, &rewards)?;

        // All preconditions verified -> commit XP, tokens, drops, quest events, and receipt.
        let mut spilled_any = false;
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        for drop in &drops {
            if inv.deliver_reward_item(
                &catalog,
                &mut self.items,
                &drop.item_id,
                drop.qty,
                operation_id,
                "kill_loot",
                now_ms,
            )? {
                spilled_any = true;
            }
        }
        if creature.token_reward > 0 {
            self.ledger.credit_from_mint(
                character_id,
                creature.token_reward,
                operation_id,
                "kill_reward",
                now_ms,
            )?;
        }
        if let Some(profile) = self.characters.get_mut(&character_id) {
            profile.grant_xp(creature.xp_reward, &catalog);
        }

        self.emit_domain_event(
            operation_id,
            "combat",
            DomainEvent::CreatureKilled {
                character_id,
                creature_id: creature_id.to_string(),
            },
            now_ms,
        );
        for drop in &drops {
            self.emit_domain_event(
                operation_id,
                "inventory",
                DomainEvent::ItemCollected {
                    character_id,
                    item_id: drop.item_id.clone(),
                    qty: drop.qty,
                },
                now_ms,
            );
        }

        let outcome = KillRewardOutcome {
            xp_granted: creature.xp_reward,
            tokens_granted: creature.token_reward,
            dropped_items: drops,
            spilled_to_pending: spilled_any,
        };
        self.kill_rewards.record(key, outcome.clone());
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "kill_reward",
            fp,
            &outcome,
            now_ms,
        )?;
        Ok(outcome)
    }

    /// Executes a data-driven ability with an explicit two-phase consumable settlement boundary (`BE009`).
    pub fn activate_ability(
        &mut self,
        character_id: CharacterId,
        ability_id: &str,
        target_character: Option<CharacterId>,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<AbilityActivationOutcome> {
        let catalog = self.content.active().clone();
        // Aiming at another existing character is PvP; the server decides.
        let pvp_target = match target_character {
            Some(target) if target != character_id => {
                if !self.characters.contains_key(&target) {
                    return Err(BackendError::NotFound(format!("character {target}")));
                }
                true
            }
            _ => false,
        };
        let def = catalog
            .abilities
            .get(ability_id)
            .ok_or_else(|| BackendError::NotFound(format!("ability {ability_id}")))?;
        let region_id = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?
            .region_id
            .clone();
        // Content default, or a contest window's PvP while that window is open.
        let pvp_enabled = self.territories.is_pvp_active_in_region(&region_id, now_ms);

        self.combat.validate_ready(
            &catalog,
            character_id,
            ability_id,
            pvp_target,
            pvp_enabled,
            now_ms,
        )?;

        // Explicit two-phase settlement if the ability requires a persistent consumable!
        let mut consumed_item = None;
        if let Some(ref item_id) = def.consumable_item_id {
            self.ensure_db_available()?;
            let actor = char_actor(character_id);
            let fp = fingerprint_payload("ability_consume", &(character_id, ability_id, item_id))?;
            if let ReceiptCheck::Replay(r) =
                self.receipts
                    .check_for_actor(&actor, operation_id, fp, now_ms)?
            {
                return serde_json::from_str(&r.response_json)
                    .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
            }
            let inv = self
                .inventories
                .get_mut(&character_id)
                .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
            // Phase 1: reserve + durably consume BEFORE applying gameplay effect or cooldown!
            inv.reserve_stack(item_id, 1)?;
            inv.consume_reserved_stack(item_id, 1)?;
            self.items.record_tx(
                operation_id,
                Some(character_id),
                item_id.clone(),
                None,
                -1,
                "combat_consumable",
                now_ms,
            );
            consumed_item = Some(item_id.clone());
        }

        // Phase 2: apply combat effect and start cooldown only after durable confirmation.
        let stats = self.derived_stats(character_id)?;
        let damage_dealt = if def.damage_multiplier_bps > 0 {
            (i64::from(stats.attack) * i64::from(def.damage_multiplier_bps) / 10_000) as i32
        } else {
            0
        };
        let mut healed_hp = 0;
        if def.heal_amount > 0
            && let Some(profile) = self.characters.get_mut(&character_id)
        {
            let before = profile.current_hp;
            profile.current_hp = (profile.current_hp + def.heal_amount as i32).min(stats.max_hp);
            healed_hp = profile.current_hp - before;
        }
        let cooldown_until_ms =
            self.combat
                .record_activation(character_id, ability_id, def.cooldown_ms, now_ms);
        let outcome = AbilityActivationOutcome {
            ability_id: ability_id.to_string(),
            damage_dealt,
            healed_hp,
            consumed_item: consumed_item.clone(),
            cooldown_until_ms,
        };
        if let Some(item_id) = consumed_item {
            let fp = fingerprint_payload("ability_consume", &(character_id, ability_id, item_id))?;
            self.record_committed_receipt(
                operation_id,
                format!("char:{character_id}"),
                "ability_consume",
                fp,
                &outcome,
                now_ms,
            )?;
        }
        Ok(outcome)
    }

    /// Buys `qty` units from an NPC merchant after verifying region, proximity, `price_revision`, stock, balance, and space (`BE010`).
    pub fn npc_buy(
        &mut self,
        character_id: CharacterId,
        shop_id: &str,
        item_id: &str,
        qty: u32,
        expected_price_revision: u32,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<NpcCommerceReceipt> {
        self.ensure_db_available()?;
        if qty == 0 {
            return Err(BackendError::InvalidInput("qty must be > 0".into()));
        }
        let actor = char_actor(character_id);
        let fp = fingerprint_payload(
            "npc_buy",
            &(character_id, shop_id, item_id, qty, expected_price_revision),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }

        let catalog = self.content.active().clone();
        let profile = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?
            .clone();
        let shop =
            self.npc_shops
                .validate_access(&catalog, &profile, shop_id, expected_price_revision)?;
        let offer = shop
            .offers
            .iter()
            .find(|o| o.item_id == item_id)
            .ok_or_else(|| {
                BackendError::NotFound(format!("shop {shop_id} has no offer {item_id}"))
            })?;
        let total_cost = offer
            .buy_price
            .checked_mul(i64::from(qty))
            .ok_or_else(|| BackendError::InvalidInput("cost overflow".into()))?;

        // Check wallet & inventory space BEFORE mutating stock or ledger.
        let avail = self.ledger.balance(character_id).available;
        if avail < total_cost {
            return Err(BackendError::InsufficientFunds {
                available: avail,
                required: total_cost,
            });
        }
        let inv = self
            .inventories
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        if !inv.can_fit_stack(&catalog, item_id, qty)? {
            return Err(BackendError::InventoryFull);
        }

        // All preconditions hold -> execute stock, wallet burn, and item grant atomically.
        self.npc_shops.reserve_stock(shop_id, item_id, qty)?;
        self.ledger
            .debit_to_burn(character_id, total_cost, operation_id, "npc_buy", now_ms)?;
        let inv_mut = self.inventories.get_mut(&character_id).unwrap();
        let def = &catalog.items[item_id];
        if def.stackable {
            inv_mut.add_stack(&catalog, item_id, qty)?;
            self.items.record_tx(
                operation_id,
                Some(character_id),
                item_id,
                None,
                qty as i32,
                "npc_buy",
                now_ms,
            );
        } else {
            for _ in 0..qty {
                let slot_idx = inv_mut
                    .free_slot_index()
                    .ok_or(BackendError::InventoryFull)?;
                let inst_id = self.items.mint_instance(
                    &catalog,
                    item_id,
                    character_id,
                    ItemLocation::Inventory {
                        character_id,
                        slot: slot_idx,
                    },
                    operation_id,
                    "npc_buy",
                    now_ms,
                )?;
                inv_mut.slots.insert(
                    slot_idx,
                    crate::inventory::InventorySlot {
                        item_id: item_id.to_string(),
                        quantity: 1,
                        reserved_qty: 0,
                        instance_id: Some(inst_id),
                    },
                );
            }
        }

        self.emit_domain_event(
            operation_id,
            "commerce",
            DomainEvent::NpcInteracted {
                character_id,
                npc_id: shop_id.to_string(),
            },
            now_ms,
        );
        let receipt = NpcCommerceReceipt {
            shop_id: shop_id.to_string(),
            item_id: item_id.to_string(),
            quantity: qty,
            total_tokens: total_cost,
            price_revision: expected_price_revision,
        };
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "npc_buy",
            fp,
            &receipt,
            now_ms,
        )?;
        Ok(receipt)
    }

    /// Sells stackable items to an NPC merchant atomically.
    pub fn npc_sell_stack(
        &mut self,
        character_id: CharacterId,
        shop_id: &str,
        item_id: &str,
        qty: u32,
        expected_price_revision: u32,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<NpcCommerceReceipt> {
        self.ensure_db_available()?;
        if qty == 0 {
            return Err(BackendError::InvalidInput("qty must be > 0".into()));
        }
        let actor = char_actor(character_id);
        let fp = fingerprint_payload(
            "npc_sell",
            &(character_id, shop_id, item_id, qty, expected_price_revision),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }

        let catalog = self.content.active().clone();
        let profile = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?
            .clone();
        let shop =
            self.npc_shops
                .validate_access(&catalog, &profile, shop_id, expected_price_revision)?;
        let item = stackable_item(&catalog, item_id)?;
        if item.category == crate::content::ItemCategory::QuestItem {
            return Err(BackendError::InvalidInput(
                "quest items cannot be sold".into(),
            ));
        }
        let overflow = || BackendError::InvalidInput("sale value overflows".into());
        let unit_sell = (item
            .base_value
            .checked_mul(i64::from(shop.sell_multiplier_bps))
            .ok_or_else(overflow)?
            / 10_000)
            .max(1);
        let payout = unit_sell.checked_mul(i64::from(qty)).ok_or_else(overflow)?;

        self.inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?
            .remove_stack(item_id, qty)?;
        self.items.record_tx(
            operation_id,
            Some(character_id),
            item_id,
            None,
            -(qty as i32),
            "npc_sell",
            now_ms,
        );
        self.ledger
            .credit_from_mint(character_id, payout, operation_id, "npc_sell", now_ms)?;
        let receipt = NpcCommerceReceipt {
            shop_id: shop_id.to_string(),
            item_id: item_id.to_string(),
            quantity: qty,
            total_tokens: payout,
            price_revision: expected_price_revision,
        };
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "npc_sell",
            fp,
            &receipt,
            now_ms,
        )?;
        Ok(receipt)
    }

    // ---- Direct Player Trading (9-State Machine with Escrow, BE008) ----

    pub fn trade_request(
        &mut self,
        char_a: CharacterId,
        char_b: CharacterId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<TradeId> {
        self.ensure_db_available()?;
        let actor = char_actor(char_a);
        let fp = fingerprint_payload("trade_request", &(char_a, char_b))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        self.maybe_maintain(now_ms);
        self.ensure_trade_room(char_a)?;
        self.ensure_trade_room(char_b)?;
        if char_a == char_b {
            return Err(BackendError::SelfActionForbidden(
                "cannot trade with self".into(),
            ));
        }
        let prof_a = self
            .characters
            .get(&char_a)
            .ok_or_else(|| BackendError::NotFound("char_a".into()))?;
        let prof_b = self
            .characters
            .get(&char_b)
            .ok_or_else(|| BackendError::NotFound("char_b".into()))?;
        if prof_a.region_id != prof_b.region_id
            || !prof_a.within_radius_cm(prof_b.x_cm, prof_b.z_cm, TradeSession::TRADE_RADIUS_CM)
        {
            return Err(BackendError::OutOfRange(
                "trade participants must be in same region and within trade radius".into(),
            ));
        }
        let trade_id = Uuid128::random_v4()?;
        self.trades.insert(
            trade_id,
            TradeSession {
                trade_id,
                region_id: prof_a.region_id.clone(),
                char_a,
                char_b,
                state: TradeState::Requested,
                offer_revision: 1,
                offer_a: Default::default(),
                offer_b: Default::default(),
                created_at_ms: now_ms,
                expires_at_ms: now_ms.saturating_add(TradeSession::TRADE_TTL_MS),
            },
        );
        self.record_committed_receipt(operation_id, actor, "trade_request", fp, &trade_id, now_ms)?;
        Ok(trade_id)
    }

    pub fn trade_accept(
        &mut self,
        trade_id: TradeId,
        acceptor: CharacterId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let actor = char_actor(acceptor);
        let fp = fingerprint_payload("trade_accept", &(trade_id, acceptor))?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let expired = now_ms
            >= self
                .trades
                .get(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade not found".into()))?
                .expires_at_ms;
        if expired {
            // Expiry always runs the rollback, so nothing stays reserved.
            self.cancel_trade_internal(trade_id, true, now_ms)?;
            return Err(BackendError::Expired("trade expired".into()));
        }
        let trade = self
            .trades
            .get_mut(&trade_id)
            .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
        if trade.char_b != acceptor || trade.state != TradeState::Requested {
            return Err(BackendError::InvalidState("cannot accept trade".into()));
        }
        trade.state = TradeState::Active;
        self.record_committed_receipt(operation_id, actor, "trade_accept", fp, &true, now_ms)?;
        Ok(())
    }

    /// Sets escrowed `reward_token` offer for one participant, bumping `offer_revision` and resetting locks.
    pub fn trade_set_tokens(
        &mut self,
        trade_id: TradeId,
        character_id: CharacterId,
        new_tokens: i64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<u64> {
        self.ensure_db_available()?;
        if new_tokens < 0 {
            return Err(BackendError::InvalidInput("negative trade tokens".into()));
        }
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("trade_set_tokens", &(trade_id, character_id, new_tokens))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let prev_tokens = {
            let trade = self
                .trades
                .get(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
            if now_ms >= trade.expires_at_ms {
                return Err(BackendError::Expired("trade expired".into()));
            }
            if !matches!(
                trade.state,
                TradeState::Active
                    | TradeState::LockedA
                    | TradeState::LockedB
                    | TradeState::BothLocked
            ) {
                return Err(BackendError::InvalidState("trade not editable".into()));
            }
            if character_id == trade.char_a {
                trade.offer_a.tokens
            } else if character_id == trade.char_b {
                trade.offer_b.tokens
            } else {
                return Err(BackendError::PermissionDenied("not participant".into()));
            }
        };

        if new_tokens > prev_tokens {
            self.ledger
                .reserve(character_id, new_tokens - prev_tokens)?;
        } else if prev_tokens > new_tokens {
            self.ledger
                .release_reserved(character_id, prev_tokens - new_tokens)?;
        }
        let rev = {
            let trade = self.trades.get_mut(&trade_id).unwrap();
            trade.side_mut(character_id)?.tokens = new_tokens;
            trade.bump_revision_and_unlock();
            trade.offer_revision
        };
        self.record_committed_receipt(operation_id, actor, "trade_set_tokens", fp, &rev, now_ms)?;
        Ok(rev)
    }

    /// Escrows a unique item instance into a direct trade (single-occupancy prevents offering in two trades!).
    pub fn trade_add_instance(
        &mut self,
        trade_id: TradeId,
        character_id: CharacterId,
        instance_id: ItemInstanceId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<u64> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("trade_add_instance", &(trade_id, character_id, instance_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        {
            let trade = self
                .trades
                .get(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
            if now_ms >= trade.expires_at_ms {
                return Err(BackendError::Expired("trade expired".into()));
            }
            if !trade.is_participant(character_id) {
                return Err(BackendError::PermissionDenied("not participant".into()));
            }
            if !matches!(
                trade.state,
                TradeState::Active
                    | TradeState::LockedA
                    | TradeState::LockedB
                    | TradeState::BothLocked
            ) {
                return Err(BackendError::InvalidState("trade not editable".into()));
            }
        }
        let inst = self
            .items
            .get(instance_id)
            .ok_or_else(|| BackendError::NotFound("instance not found".into()))?;
        if inst.bound {
            return Err(BackendError::ItemUnavailable(
                "bound item cannot be traded".into(),
            ));
        }
        // Removing from character inventory + moving into TradeEscrow guarantees it CANNOT be offered twice!
        self.inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?
            .remove_instance(instance_id)?;
        self.items.move_instance(
            instance_id,
            Some(character_id),
            ItemLocation::TradeEscrow {
                trade_id,
                owner_id: character_id,
            },
        )?;
        let rev = {
            let trade = self.trades.get_mut(&trade_id).unwrap();
            trade
                .side_mut(character_id)?
                .unique_instances
                .push(instance_id);
            trade.bump_revision_and_unlock();
            trade.offer_revision
        };
        self.record_committed_receipt(operation_id, actor, "trade_add_instance", fp, &rev, now_ms)?;
        Ok(rev)
    }

    pub fn trade_add_stack(
        &mut self,
        trade_id: TradeId,
        character_id: CharacterId,
        item_id: &str,
        qty: u32,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<u64> {
        self.ensure_db_available()?;
        if qty == 0 {
            return Err(BackendError::InvalidInput("qty must be > 0".into()));
        }
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("trade_add_stack", &(trade_id, character_id, item_id, qty))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        {
            let trade = self
                .trades
                .get(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
            if now_ms >= trade.expires_at_ms || !trade.is_participant(character_id) {
                return Err(BackendError::InvalidState(
                    "trade invalid or expired".into(),
                ));
            }
            // The same editable states as instances: a closed trade never reserves.
            if !matches!(
                trade.state,
                TradeState::Active
                    | TradeState::LockedA
                    | TradeState::LockedB
                    | TradeState::BothLocked
            ) {
                return Err(BackendError::InvalidState("trade not editable".into()));
            }
        }
        stackable_item(self.content.active(), item_id)?;
        self.inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?
            .reserve_stack(item_id, qty)?;
        let rev = {
            let trade = self.trades.get_mut(&trade_id).unwrap();
            *trade
                .side_mut(character_id)?
                .stack_items
                .entry(item_id.to_string())
                .or_insert(0) += qty;
            trade.bump_revision_and_unlock();
            trade.offer_revision
        };
        self.record_committed_receipt(operation_id, actor, "trade_add_stack", fp, &rev, now_ms)?;
        Ok(rev)
    }

    pub fn trade_lock(
        &mut self,
        trade_id: TradeId,
        character_id: CharacterId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<TradeState> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("trade_lock", &(trade_id, character_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let state = {
            let trade = self
                .trades
                .get_mut(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
            if now_ms >= trade.expires_at_ms {
                return Err(BackendError::Expired("trade expired".into()));
            }
            trade.lock_side(character_id)?
        };
        self.record_committed_receipt(operation_id, actor, "trade_lock", fp, &state, now_ms)?;
        Ok(state)
    }

    /// Confirms a locked trade at `expected_revision`; once both confirm, settles atomically in canonical lock order.
    pub fn trade_confirm(
        &mut self,
        trade_id: TradeId,
        character_id: CharacterId,
        expected_revision: u64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<TradeState> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload(
            "trade_confirm",
            &(trade_id, character_id, expected_revision),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }

        let both_confirmed = {
            let trade = self
                .trades
                .get_mut(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
            if now_ms >= trade.expires_at_ms {
                return Err(BackendError::Expired("trade expired".into()));
            }
            if trade.state != TradeState::BothLocked {
                return Err(BackendError::InvalidState(format!(
                    "trade must be BothLocked to confirm, got {:?}",
                    trade.state
                )));
            }
            if trade.offer_revision != expected_revision {
                return Err(BackendError::InvalidState("offer revision changed".into()));
            }
            let rev = trade.offer_revision;
            trade.side_mut(character_id)?.confirmed_revision = Some(rev);
            trade.offer_a.confirmed_revision == Some(rev)
                && trade.offer_b.confirmed_revision == Some(rev)
        };

        if !both_confirmed {
            // The first confirmation is applied too: a retry replays it.
            self.record_committed_receipt(
                operation_id,
                format!("char:{character_id}"),
                "trade_confirm",
                fp,
                &TradeState::BothLocked,
                now_ms,
            )?;
            return Ok(TradeState::BothLocked);
        }

        // Settlement is rehearsed on copies first, so no step below can fail
        // halfway; a trade that cannot settle is cancelled untouched.
        let catalog = self.content.active().clone();
        let candidate = self
            .trades
            .get(&trade_id)
            .ok_or_else(|| BackendError::NotFound("trade missing".into()))?
            .clone();
        if let Err(e) = self.rehearse_trade_settlement(&catalog, &candidate) {
            self.rollback_trade_escrow(trade_id, TradeState::Cancelled, now_ms)?;
            return Err(e);
        }
        // Transition explicitly through Committing -> Completed (serialized against cancel/disconnect!).
        let trade_snapshot = {
            let trade = self
                .trades
                .get_mut(&trade_id)
                .ok_or_else(|| BackendError::NotFound("trade missing".into()))?;
            trade.state = TradeState::Committing;
            trade.clone()
        };

        // Settle reserved tokens atomically in ledger.
        if trade_snapshot.offer_a.tokens > 0 {
            self.ledger.settle_reserved_transfer(
                trade_snapshot.char_a,
                trade_snapshot.char_b,
                trade_snapshot.offer_a.tokens,
                operation_id,
                "trade_commit_a_to_b",
                now_ms,
            )?;
        }
        if trade_snapshot.offer_b.tokens > 0 {
            self.ledger.settle_reserved_transfer(
                trade_snapshot.char_b,
                trade_snapshot.char_a,
                trade_snapshot.offer_b.tokens,
                operation_id,
                "trade_commit_b_to_a",
                now_ms,
            )?;
        }

        // Transfer stackable items.
        for (item_id, &qty) in &trade_snapshot.offer_a.stack_items {
            self.inventories
                .get_mut(&trade_snapshot.char_a)
                .unwrap()
                .consume_reserved_stack(item_id, qty)?;
            self.inventories
                .get_mut(&trade_snapshot.char_b)
                .unwrap()
                .add_stack(&catalog, item_id, qty)?;
        }
        for (item_id, &qty) in &trade_snapshot.offer_b.stack_items {
            self.inventories
                .get_mut(&trade_snapshot.char_b)
                .unwrap()
                .consume_reserved_stack(item_id, qty)?;
            self.inventories
                .get_mut(&trade_snapshot.char_a)
                .unwrap()
                .add_stack(&catalog, item_id, qty)?;
        }

        // Transfer unique item instances from TradeEscrow into recipient inventories.
        for &inst_id in &trade_snapshot.offer_a.unique_instances {
            self.inventories
                .get_mut(&trade_snapshot.char_b)
                .unwrap()
                .add_instance(&mut self.items, inst_id)?;
        }
        for &inst_id in &trade_snapshot.offer_b.unique_instances {
            self.inventories
                .get_mut(&trade_snapshot.char_a)
                .unwrap()
                .add_instance(&mut self.items, inst_id)?;
        }

        if let Some(trade) = self.trades.get_mut(&trade_id) {
            trade.state = TradeState::Completed;
        }
        self.metrics.trades_completed_total += 1;
        self.emit_domain_event(
            operation_id,
            "commerce",
            DomainEvent::TradeCompleted {
                char_a: trade_snapshot.char_a,
                char_b: trade_snapshot.char_b,
            },
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "trade_confirm",
            fp,
            &TradeState::Completed,
            now_ms,
        )?;
        Ok(TradeState::Completed)
    }

    /// Cancels a trade on behalf of one of its participants idempotently (`BE008`, `BE012`).
    pub fn trade_cancel(
        &mut self,
        trade_id: TradeId,
        character_id: CharacterId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<TradeState> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("trade_cancel", &(trade_id, character_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let trade = self
            .trades
            .get(&trade_id)
            .ok_or_else(|| BackendError::NotFound("trade not found".into()))?;
        if !trade.is_participant(character_id) {
            return Err(BackendError::PermissionDenied("not participant".into()));
        }
        let state = self.cancel_trade_internal(trade_id, false, now_ms)?;
        self.record_committed_receipt(operation_id, actor, "trade_cancel", fp, &state, now_ms)?;
        Ok(state)
    }

    /// Cancels or expires a trade (also invoked on participant disconnect); refuses to tear a `Committing`/`Completed` trade!
    pub fn trade_cancel_or_disconnect(
        &mut self,
        trade_id: TradeId,
        expired: bool,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<TradeState> {
        self.ensure_db_available()?;
        let fp = fingerprint_payload("trade_cancel_or_disconnect", &(trade_id, expired))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(TRADE_CANCEL_ACTOR, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let state = self.cancel_trade_internal(trade_id, expired, now_ms)?;
        self.record_committed_receipt(
            operation_id,
            TRADE_CANCEL_ACTOR.to_string(),
            "trade_cancel_or_disconnect",
            fp,
            &state,
            now_ms,
        )?;
        Ok(state)
    }

    /// Internal trade expiry/cancellation used by receipted handlers and periodic maintenance sweep.
    pub(crate) fn cancel_trade_internal(
        &mut self,
        trade_id: TradeId,
        expired: bool,
        now_ms: TimestampMs,
    ) -> BackendResult<TradeState> {
        let state = self
            .trades
            .get(&trade_id)
            .ok_or_else(|| BackendError::NotFound("trade not found".into()))?
            .state;
        if state == TradeState::Committing || state == TradeState::Completed {
            return Err(BackendError::InvalidState(format!(
                "cannot cancel trade in state {state:?}"
            )));
        }
        if state == TradeState::Cancelled || state == TradeState::Expired {
            return Ok(state);
        }
        let target = if expired {
            TradeState::Expired
        } else {
            TradeState::Cancelled
        };
        self.rollback_trade_escrow(trade_id, target, now_ms)?;
        self.metrics.trades_cancelled_total += 1;
        Ok(target)
    }

    /// Deliver `rewards` to a copy of the character's inventory (with a
    /// scratch item store): the real delivery then cannot fail halfway.
    fn rehearse_rewards(
        &self,
        character_id: CharacterId,
        catalog: &BackendCatalog,
        rewards: &[(String, u32)],
    ) -> BackendResult<()> {
        let mut inventory = self
            .inventories
            .get(&character_id)
            .cloned()
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        let mut scratch = ItemStore::default();
        for (item_id, qty) in rewards {
            inventory.deliver_reward_item(
                catalog,
                &mut scratch,
                item_id,
                *qty,
                Uuid128::from_u128(0),
                "rehearsal",
                0,
            )?;
        }
        Ok(())
    }

    /// Run the whole settlement on copies of both inventories and the item
    /// store: the real settlement then cannot fail on space (BE010-I03).
    fn rehearse_trade_settlement(
        &self,
        catalog: &BackendCatalog,
        trade: &TradeSession,
    ) -> BackendResult<()> {
        let inventory = |id: CharacterId| {
            self.inventories
                .get(&id)
                .cloned()
                .ok_or_else(|| BackendError::NotFound(format!("inventory {id}")))
        };
        let mut inv_a = inventory(trade.char_a)?;
        let mut inv_b = inventory(trade.char_b)?;
        let mut items = self.items.clone();
        for (item_id, &qty) in &trade.offer_a.stack_items {
            inv_a.consume_reserved_stack(item_id, qty)?;
        }
        for (item_id, &qty) in &trade.offer_b.stack_items {
            inv_b.consume_reserved_stack(item_id, qty)?;
        }
        let full = |_| BackendError::InventoryFull;
        for (item_id, &qty) in &trade.offer_a.stack_items {
            inv_b.add_stack(catalog, item_id, qty).map_err(full)?;
        }
        for (item_id, &qty) in &trade.offer_b.stack_items {
            inv_a.add_stack(catalog, item_id, qty).map_err(full)?;
        }
        for &inst_id in &trade.offer_a.unique_instances {
            inv_b.add_instance(&mut items, inst_id).map_err(full)?;
        }
        for &inst_id in &trade.offer_b.unique_instances {
            inv_a.add_instance(&mut items, inst_id).map_err(full)?;
        }
        Ok(())
    }

    /// Return every escrowed token, stack and instance and set the terminal
    /// state. Room for the returning instances is checked before anything
    /// moves; an instance whose slot was taken meanwhile goes to the pending box.
    fn rollback_trade_escrow(
        &mut self,
        trade_id: TradeId,
        terminal_state: TradeState,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        let snap = self
            .trades
            .get(&trade_id)
            .ok_or_else(|| BackendError::NotFound("trade missing".into()))?
            .clone();
        for (owner, offer) in [(snap.char_a, &snap.offer_a), (snap.char_b, &snap.offer_b)] {
            let room = self
                .inventories
                .get(&owner)
                .ok_or_else(|| BackendError::NotFound(format!("inventory {owner}")))?
                .instance_room();
            if room < offer.unique_instances.len() {
                return Err(BackendError::PendingRewardsFull);
            }
        }
        self.ledger
            .release_reserved(snap.char_a, snap.offer_a.tokens)?;
        self.ledger
            .release_reserved(snap.char_b, snap.offer_b.tokens)?;
        for (item_id, &qty) in &snap.offer_a.stack_items {
            self.inventories
                .get_mut(&snap.char_a)
                .unwrap()
                .release_stack(item_id, qty);
        }
        for (item_id, &qty) in &snap.offer_b.stack_items {
            self.inventories
                .get_mut(&snap.char_b)
                .unwrap()
                .release_stack(item_id, qty);
        }
        for (owner, offer) in [(snap.char_a, &snap.offer_a), (snap.char_b, &snap.offer_b)] {
            for &inst_id in &offer.unique_instances {
                self.inventories
                    .get_mut(&owner)
                    .ok_or_else(|| BackendError::NotFound(format!("inventory {owner}")))?
                    .return_instance(&mut self.items, inst_id, trade_id, now_ms)?;
            }
        }
        if let Some(trade) = self.trades.get_mut(&trade_id) {
            trade.state = terminal_state;
        }
        Ok(())
    }

    // ---- Global Fixed-Price Marketplace (Escrow + Fee Sink, BE012) ----

    pub fn market_list_stack(
        &mut self,
        seller_id: CharacterId,
        item_id: &str,
        qty: u32,
        total_price: i64,
        ttl_ms: u64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<ListingId> {
        self.ensure_db_available()?;
        if qty == 0 || total_price <= 0 || ttl_ms == 0 {
            return Err(BackendError::InvalidInput("invalid listing params".into()));
        }
        self.maybe_maintain(now_ms);
        self.ensure_listing_room(seller_id, ttl_ms)?;
        let actor = char_actor(seller_id);
        let fp = fingerprint_payload(
            "market_list_stack",
            &(seller_id, item_id, qty, total_price, ttl_ms),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        stackable_item(self.content.active(), item_id)?;
        self.inventories
            .get_mut(&seller_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?
            .remove_stack(item_id, qty)?;
        let listing_id = Uuid128::random_v4()?;
        self.marketplace.listings.insert(
            listing_id,
            MarketListing {
                listing_id,
                seller_id,
                item_id: item_id.to_string(),
                quantity: qty,
                instance_id: None,
                total_price,
                status: ListingStatus::Active,
                created_at_ms: now_ms,
                expires_at_ms: now_ms.saturating_add(ttl_ms),
            },
        );
        self.record_committed_receipt(
            operation_id,
            format!("char:{seller_id}"),
            "market_list_stack",
            fp,
            &listing_id,
            now_ms,
        )?;
        Ok(listing_id)
    }

    pub fn market_list_instance(
        &mut self,
        seller_id: CharacterId,
        instance_id: ItemInstanceId,
        total_price: i64,
        ttl_ms: u64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<ListingId> {
        self.ensure_db_available()?;
        if total_price <= 0 || ttl_ms == 0 {
            return Err(BackendError::InvalidInput(
                "invalid listing price or ttl".into(),
            ));
        }
        self.maybe_maintain(now_ms);
        self.ensure_listing_room(seller_id, ttl_ms)?;
        let actor = char_actor(seller_id);
        let fp = fingerprint_payload(
            "market_list_instance",
            &(seller_id, instance_id, total_price, ttl_ms),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let inst = self
            .items
            .get(instance_id)
            .ok_or_else(|| BackendError::NotFound("instance not found".into()))?;
        if inst.bound {
            return Err(BackendError::ItemUnavailable(
                "bound item cannot be listed".into(),
            ));
        }
        let item_id = inst.item_id.clone();
        self.inventories
            .get_mut(&seller_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?
            .remove_instance(instance_id)?;
        let listing_id = Uuid128::random_v4()?;
        self.items.move_instance(
            instance_id,
            Some(seller_id),
            ItemLocation::MarketEscrow {
                listing_id,
                seller_id,
            },
        )?;
        self.marketplace.listings.insert(
            listing_id,
            MarketListing {
                listing_id,
                seller_id,
                item_id,
                quantity: 1,
                instance_id: Some(instance_id),
                total_price,
                status: ListingStatus::Active,
                created_at_ms: now_ms,
                expires_at_ms: now_ms.saturating_add(ttl_ms),
            },
        );
        self.record_committed_receipt(
            operation_id,
            format!("char:{seller_id}"),
            "market_list_instance",
            fp,
            &listing_id,
            now_ms,
        )?;
        Ok(listing_id)
    }

    pub fn market_search(
        &self,
        query: &MarketSearchQuery,
        now_ms: TimestampMs,
    ) -> BackendResult<MarketSearchPage> {
        self.marketplace.search(self.catalog(), query, now_ms)
    }

    /// Atomically purchases a fixed-price listing; second concurrent buyer receives `InvalidState`/`Expired`.
    pub fn market_buy(
        &mut self,
        buyer_id: CharacterId,
        listing_id: ListingId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<MarketTransaction> {
        self.ensure_db_available()?;
        let actor = char_actor(buyer_id);
        let fp = fingerprint_payload("market_buy", &(buyer_id, listing_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }

        let listing = self
            .marketplace
            .listings
            .get(&listing_id)
            .ok_or_else(|| BackendError::NotFound("listing not found".into()))?
            .clone();
        if listing.status != ListingStatus::Active {
            return Err(BackendError::InvalidState(format!(
                "listing not active ({:?})",
                listing.status
            )));
        }
        if now_ms >= listing.expires_at_ms {
            if let Some(l) = self.marketplace.listings.get_mut(&listing_id) {
                l.status = ListingStatus::Expired;
            }
            return Err(BackendError::Expired("listing expired".into()));
        }
        if listing.seller_id == buyer_id {
            return Err(BackendError::SelfActionForbidden(
                "cannot buy own listing".into(),
            ));
        }

        // Pre-validate buyer space & funds before mutating listing or ledger.
        let catalog = self.content.active().clone();
        let buyer_inv = self
            .inventories
            .get(&buyer_id)
            .ok_or_else(|| BackendError::NotFound("buyer inventory".into()))?;
        if listing.instance_id.is_some() {
            if buyer_inv.free_slot_index().is_none() {
                return Err(BackendError::InventoryFull);
            }
        } else if !buyer_inv.can_fit_stack(&catalog, &listing.item_id, listing.quantity)? {
            return Err(BackendError::InventoryFull);
        }
        let avail = self.ledger.balance(buyer_id).available;
        if avail < listing.total_price {
            return Err(BackendError::InsufficientFunds {
                available: avail,
                required: listing.total_price,
            });
        }

        // Commit atomically: mark Sold -> settle buyer/seller/fee sink -> deliver item.
        let fee = catalog.market_fee(listing.total_price);
        let net_seller = self.ledger.settle_market_purchase(
            buyer_id,
            listing.seller_id,
            listing.total_price,
            fee,
            operation_id,
            now_ms,
        )?;
        self.marketplace
            .listings
            .get_mut(&listing_id)
            .unwrap()
            .status = ListingStatus::Sold;
        if let Some(inst_id) = listing.instance_id {
            self.inventories
                .get_mut(&buyer_id)
                .unwrap()
                .add_instance(&mut self.items, inst_id)?;
        } else {
            self.inventories.get_mut(&buyer_id).unwrap().add_stack(
                &catalog,
                &listing.item_id,
                listing.quantity,
            )?;
        }

        let tx = MarketTransaction {
            market_tx_id: Uuid128::random_v4()?,
            listing_id,
            buyer_id,
            seller_id: listing.seller_id,
            gross_price: listing.total_price,
            fee_amount: fee,
            net_seller_amount: net_seller,
            operation_id,
            created_at_ms: now_ms,
        };
        self.marketplace.transactions.push(tx.clone());
        self.metrics.market_sales_total += 1;
        self.emit_domain_event(
            operation_id,
            "commerce",
            DomainEvent::MarketSold {
                seller_id: listing.seller_id,
                buyer_id,
                item_id: listing.item_id,
                net_tokens: net_seller,
            },
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            format!("char:{buyer_id}"),
            "market_buy",
            fp,
            &tx,
            now_ms,
        )?;
        Ok(tx)
    }

    /// Cancels or reclaims an expired listing idempotently, returning escrowed items cleanly to seller (`BE009`, `BE012`).
    pub fn market_cancel_or_reclaim(
        &mut self,
        seller_id: CharacterId,
        listing_id: ListingId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<ListingStatus> {
        self.ensure_db_available()?;
        let actor = char_actor(seller_id);
        let fp = fingerprint_payload("market_cancel", &(seller_id, listing_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let listing = self
            .marketplace
            .listings
            .get(&listing_id)
            .ok_or_else(|| BackendError::NotFound("listing not found".into()))?
            .clone();
        if listing.seller_id != seller_id {
            return Err(BackendError::PermissionDenied("not listing seller".into()));
        }
        if !matches!(
            listing.status,
            ListingStatus::Active | ListingStatus::Expired
        ) {
            return Err(BackendError::InvalidState(
                "listing already finalized".into(),
            ));
        }
        let catalog = self.content.active().clone();
        let inventory = self
            .inventories
            .get_mut(&seller_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        if let Some(inst_id) = listing.instance_id {
            inventory.return_instance(&mut self.items, inst_id, listing_id, now_ms)?;
        } else {
            inventory.add_stack(&catalog, &listing.item_id, listing.quantity)?;
        }
        // Both outcomes are terminal: a listing gives its goods back once.
        let final_status = if now_ms >= listing.expires_at_ms {
            ListingStatus::Reclaimed
        } else {
            ListingStatus::Cancelled
        };
        if let Some(listing) = self.marketplace.listings.get_mut(&listing_id) {
            listing.status = final_status;
        }
        self.record_committed_receipt(
            operation_id,
            actor,
            "market_cancel",
            fp,
            &final_status,
            now_ms,
        )?;
        Ok(final_status)
    }

    // ---- Atomic Crafting & Upgrades (BE011) ----

    /// Derives every crafting station in the character's region whose interaction radius contains
    /// the character's authoritative position (clients never assert a station id).
    pub fn nearby_crafting_stations(&self, character_id: CharacterId) -> BackendResult<Vec<&str>> {
        let profile = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?;
        let stations = self
            .catalog()
            .stations
            .values()
            .filter(|station| {
                profile.region_id == station.region_id
                    && profile.within_radius_cm(
                        station.x_cm,
                        station.z_cm,
                        station.interaction_radius_cm,
                    )
            })
            .map(|station| station.id.as_str())
            .collect();
        Ok(stations)
    }

    pub fn craft_recipe(
        &mut self,
        character_id: CharacterId,
        recipe_id: &str,
        upgrade_instance_id: Option<ItemInstanceId>,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<CraftingReceipt> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("craft", &(character_id, recipe_id, upgrade_instance_id))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }

        let catalog = self.content.active().clone();
        let recipe = catalog
            .recipes
            .get(recipe_id)
            .ok_or_else(|| BackendError::NotFound(format!("recipe {recipe_id}")))?;
        let profile = self
            .characters
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound("character".into()))?;
        if profile.level < recipe.required_level {
            return Err(BackendError::LevelTooLow {
                required: recipe.required_level,
                actual: profile.level,
            });
        }
        if let Some(ref req_station) = recipe.station_id {
            let station = catalog.stations.get(req_station).ok_or_else(|| {
                BackendError::ContentValidation(format!(
                    "recipe {recipe_id} references unknown station {req_station}"
                ))
            })?;
            if profile.region_id != station.region_id
                || !profile.within_radius_cm(
                    station.x_cm,
                    station.z_cm,
                    station.interaction_radius_cm,
                )
            {
                return Err(BackendError::OutOfRange(format!(
                    "recipe {recipe_id} requires proximity to station {req_station}"
                )));
            }
        }

        // Verify ALL inputs, coins, upgrade target, and output space BEFORE ANY mutation!
        let avail_tokens = self.ledger.balance(character_id).available;
        if avail_tokens < recipe.cost_tokens {
            return Err(BackendError::InsufficientFunds {
                available: avail_tokens,
                required: recipe.cost_tokens,
            });
        }
        let inv = self
            .inventories
            .get(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        // Inputs are summed per item, so a recipe listing one item twice is
        // checked against what the removal loop will actually take.
        let mut required: BTreeMap<&str, u32> = BTreeMap::new();
        for input in &recipe.inputs {
            let total = required.entry(input.item_id.as_str()).or_insert(0);
            *total = total
                .checked_add(input.qty)
                .ok_or_else(|| BackendError::InvalidInput("recipe input overflows".into()))?;
        }
        for (item_id, qty) in required {
            stackable_item(&catalog, item_id)?;
            let have = inv.count_available(item_id);
            if have < qty {
                return Err(BackendError::InsufficientItems {
                    item_id: item_id.to_owned(),
                    available: have,
                    required: qty,
                });
            }
        }
        if let Some(ref target_item) = recipe.upgrade_target_item_id {
            let inst_id = upgrade_instance_id.ok_or_else(|| {
                BackendError::InvalidInput("upgrade recipe requires upgrade_instance_id".into())
            })?;
            let inst = self
                .items
                .get(inst_id)
                .ok_or_else(|| BackendError::NotFound("upgrade target instance".into()))?;
            if inst.owner_character_id != Some(character_id) || &inst.item_id != target_item {
                return Err(BackendError::InvalidInput(
                    "invalid upgrade target instance".into(),
                ));
            }
            // Only an item the character holds (not one in escrow) can change,
            // and a capped item would burn its inputs for nothing.
            if !held_by(&inst.location, character_id) {
                return Err(BackendError::ItemUnavailable(
                    "upgrade target is in escrow".into(),
                ));
            }
            if inst.upgrade_level >= MAX_UPGRADE_LEVEL {
                return Err(BackendError::InvalidState(
                    "item is already at the upgrade cap".into(),
                ));
            }
        } else if !inv.can_fit_stack(&catalog, &recipe.output_item_id, recipe.output_qty)? {
            return Err(BackendError::InventoryFull);
        }

        // All preconditions verified -> consume inputs + fee + mint/upgrade output atomically.
        if recipe.cost_tokens > 0 {
            self.ledger.debit_to_burn(
                character_id,
                recipe.cost_tokens,
                operation_id,
                "crafting_fee",
                now_ms,
            )?;
        }
        let inv_mut = self.inventories.get_mut(&character_id).unwrap();
        for input in &recipe.inputs {
            inv_mut.remove_stack(&input.item_id, input.qty)?;
            self.items.record_tx(
                operation_id,
                Some(character_id),
                input.item_id.clone(),
                None,
                -(input.qty as i32),
                "craft_input",
                now_ms,
            );
        }

        let (output_instance_id, upgraded_level) = if recipe.upgrade_target_item_id.is_some() {
            let inst_id = upgrade_instance_id.unwrap();
            let inst_mut = self.items.get_mut(inst_id).unwrap();
            inst_mut.upgrade_level = inst_mut
                .upgrade_level
                .saturating_add(1)
                .min(MAX_UPGRADE_LEVEL);
            (Some(inst_id), Some(inst_mut.upgrade_level))
        } else {
            let out_def = &catalog.items[&recipe.output_item_id];
            if out_def.stackable {
                inv_mut.add_stack(&catalog, &recipe.output_item_id, recipe.output_qty)?;
                self.items.record_tx(
                    operation_id,
                    Some(character_id),
                    recipe.output_item_id.clone(),
                    None,
                    recipe.output_qty as i32,
                    "craft_output",
                    now_ms,
                );
                (None, None)
            } else {
                let slot_idx = inv_mut
                    .free_slot_index()
                    .ok_or(BackendError::InventoryFull)?;
                let inst_id = self.items.mint_instance(
                    &catalog,
                    &recipe.output_item_id,
                    character_id,
                    ItemLocation::Inventory {
                        character_id,
                        slot: slot_idx,
                    },
                    operation_id,
                    "craft_output",
                    now_ms,
                )?;
                inv_mut.slots.insert(
                    slot_idx,
                    crate::inventory::InventorySlot {
                        item_id: recipe.output_item_id.clone(),
                        quantity: 1,
                        reserved_qty: 0,
                        instance_id: Some(inst_id),
                    },
                );
                (Some(inst_id), None)
            }
        };

        let receipt = CraftingReceipt {
            receipt_id: Uuid128::random_v4()?,
            operation_id,
            character_id,
            recipe_id: recipe_id.to_string(),
            output_item_id: recipe.output_item_id.clone(),
            output_qty: recipe.output_qty,
            output_instance_id,
            upgraded_level,
            fee_paid: recipe.cost_tokens,
            created_at_ms: now_ms,
        };
        self.crafting_receipts.push(receipt.clone());
        self.metrics.crafts_completed_total += 1;
        self.emit_domain_event(
            operation_id,
            "crafting",
            DomainEvent::ItemCrafted {
                character_id,
                item_id: recipe.output_item_id.clone(),
                qty: recipe.output_qty,
            },
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "craft",
            fp,
            &receipt,
            now_ms,
        )?;
        Ok(receipt)
    }

    // ---- Quests & Scheduled World Events (BE015) ----

    pub fn claim_quest_reward(
        &mut self,
        character_id: CharacterId,
        quest_id: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload("quest_claim", &(character_id, quest_id))?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let catalog = self.content.active().clone();
        let def = catalog
            .quests
            .get(quest_id)
            .ok_or_else(|| BackendError::NotFound(format!("quest {quest_id}")))?;
        let rewards: Vec<(String, u32)> = def
            .reward_items
            .iter()
            .map(|reward| (reward.item_id.clone(), reward.qty))
            .collect();
        self.rehearse_rewards(character_id, &catalog, &rewards)?;
        self.quests.mark_claimed(character_id, quest_id, now_ms)?;
        if def.reward_tokens > 0 {
            self.ledger.credit_from_mint(
                character_id,
                def.reward_tokens,
                operation_id,
                "quest_reward",
                now_ms,
            )?;
        }
        if let Some(profile) = self.characters.get_mut(&character_id) {
            profile.grant_xp(def.reward_xp, &catalog);
        }
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        for reward in &def.reward_items {
            inv.deliver_reward_item(
                &catalog,
                &mut self.items,
                &reward.item_id,
                reward.qty,
                operation_id,
                "quest_reward",
                now_ms,
            )?;
        }
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "quest_claim",
            fp,
            &true,
            now_ms,
        )?;
        Ok(())
    }

    pub fn claim_world_event_reward(
        &mut self,
        character_id: CharacterId,
        event_id: &str,
        occurrence_id: u64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let actor = char_actor(character_id);
        let fp = fingerprint_payload(
            "world_event_claim",
            &(character_id, event_id, occurrence_id),
        )?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let catalog = self.content.active().clone();
        let def = catalog
            .events
            .get(event_id)
            .ok_or_else(|| BackendError::NotFound(format!("world event {event_id}")))?;
        let rewards: Vec<(String, u32)> = def
            .reward_items
            .iter()
            .map(|reward| (reward.item_id.clone(), reward.qty))
            .collect();
        self.rehearse_rewards(character_id, &catalog, &rewards)?;
        self.world_events.validate_and_mark_claim(
            &catalog,
            event_id,
            occurrence_id,
            character_id,
            now_ms,
        )?;
        if def.reward_tokens > 0 {
            self.ledger.credit_from_mint(
                character_id,
                def.reward_tokens,
                operation_id,
                "world_event_reward",
                now_ms,
            )?;
        }
        if let Some(profile) = self.characters.get_mut(&character_id) {
            profile.grant_xp(def.reward_xp, &catalog);
        }
        let inv = self
            .inventories
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound("inventory".into()))?;
        for reward in &def.reward_items {
            inv.deliver_reward_item(
                &catalog,
                &mut self.items,
                &reward.item_id,
                reward.qty,
                operation_id,
                "world_event_reward",
                now_ms,
            )?;
        }
        self.record_committed_receipt(
            operation_id,
            format!("char:{character_id}"),
            "world_event_claim",
            fp,
            &true,
            now_ms,
        )?;
        Ok(())
    }

    // ---- Persistent Escrow-Backed Mail (BE016) ----

    pub fn send_mail(
        &mut self,
        sender_id: CharacterId,
        recipient_id: CharacterId,
        subject: &str,
        body: &str,
        attached_tokens: i64,
        attached_instance_id: Option<ItemInstanceId>,
        ttl_ms: u64,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<MailId> {
        self.ensure_db_available()?;
        if sender_id == recipient_id
            || subject.len() > MAX_MAIL_SUBJECT_BYTES
            || body.len() > MAX_MAIL_BODY_BYTES
            || attached_tokens < 0
            || ttl_ms == 0
        {
            return Err(BackendError::InvalidInput("invalid mail parameters".into()));
        }
        if ttl_ms > MAX_MAIL_TTL_MS {
            return Err(BackendError::InvalidInput("mail lifetime too long".into()));
        }
        // The whole request is fingerprinted and replayed before any check
        // that could change between attempts (a later block, a full inbox).
        let actor = char_actor(sender_id);
        let fp = fingerprint_payload(
            "send_mail",
            &(
                sender_id,
                recipient_id,
                subject,
                body,
                attached_tokens,
                attached_instance_id,
                ttl_ms,
            ),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let account_of = |id: CharacterId| {
            self.characters
                .get(&id)
                .map(|profile| profile.account_id)
                .ok_or_else(|| BackendError::NotFound(format!("character {id}")))
        };
        let sender_acc = account_of(sender_id)?;
        let recipient_acc = account_of(recipient_id)?;
        if self.social.is_blocked(recipient_acc, sender_acc) {
            return Err(BackendError::PermissionDenied(
                "blocked by recipient".into(),
            ));
        }
        let unsettled = self
            .social
            .mails
            .values()
            .filter(|mail| {
                mail.recipient_id == recipient_id
                    && mail.claimed_at_ms.is_none()
                    && mail.refunded_at_ms.is_none()
            })
            .count();
        if unsettled >= MAX_INBOX_MAILS {
            return Err(BackendError::InvalidState("recipient inbox is full".into()));
        }
        // Everything that could fail is checked before tokens or the item move.
        if let Some(inst_id) = attached_instance_id {
            let held = self
                .inventories
                .get(&sender_id)
                .ok_or_else(|| BackendError::NotFound("inventory".into()))?
                .slots
                .values()
                .any(|slot| slot.instance_id == Some(inst_id) && slot.reserved_qty == 0);
            if !held {
                return Err(BackendError::ItemUnavailable(
                    "attachment is not a free item in the sender's inventory".into(),
                ));
            }
            if self.items.get(inst_id).is_some_and(|inst| inst.bound) {
                return Err(BackendError::ItemUnavailable(
                    "bound item cannot be mailed".into(),
                ));
            }
        }
        if attached_tokens > self.ledger.balance(sender_id).available {
            return Err(BackendError::InsufficientFunds {
                required: attached_tokens,
                available: self.ledger.balance(sender_id).available,
            });
        }

        let mail_id = Uuid128::random_v4()?;
        let mut attached_item_id = None;
        let mut attached_qty = 0;
        if let Some(inst_id) = attached_instance_id {
            let slot = self
                .inventories
                .get_mut(&sender_id)
                .ok_or_else(|| BackendError::NotFound("inventory".into()))?
                .remove_instance(inst_id)?;
            self.items.move_instance(
                inst_id,
                Some(sender_id),
                ItemLocation::MailEscrow { mail_id, sender_id },
            )?;
            attached_item_id = Some(slot.item_id);
            attached_qty = 1;
        }
        if attached_tokens > 0 {
            self.ledger.deposit_to_escrow_pool(
                sender_id,
                attached_tokens,
                operation_id,
                "mail_escrow_deposit",
                now_ms,
            )?;
        }

        self.social.mails.insert(
            mail_id,
            MailMessage {
                mail_id,
                sender_id,
                recipient_id,
                subject: subject.to_string(),
                body: body.to_string(),
                attached_tokens,
                attached_item_id,
                attached_qty,
                attached_instance_id,
                claimed_at_ms: None,
                refunded_at_ms: None,
                created_at_ms: now_ms,
                expires_at_ms: now_ms.saturating_add(ttl_ms),
            },
        );
        self.record_committed_receipt(
            operation_id,
            format!("char:{sender_id}"),
            "send_mail",
            fp,
            &mail_id,
            now_ms,
        )?;
        Ok(mail_id)
    }

    pub fn claim_mail_attachments(
        &mut self,
        recipient_id: CharacterId,
        mail_id: MailId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let actor = char_actor(recipient_id);
        let fp = fingerprint_payload("claim_mail", &(recipient_id, mail_id))?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let mail = self
            .social
            .mails
            .get(&mail_id)
            .ok_or_else(|| BackendError::NotFound("mail not found".into()))?
            .clone();
        if mail.recipient_id != recipient_id {
            return Err(BackendError::PermissionDenied("not mail recipient".into()));
        }
        if mail.claimed_at_ms.is_some() || mail.refunded_at_ms.is_some() {
            return Err(BackendError::InvalidState(
                "mail attachments already settled".into(),
            ));
        }
        if now_ms >= mail.expires_at_ms {
            return Err(BackendError::Expired("mail expired".into()));
        }
        if let Some(inst_id) = mail.attached_instance_id {
            self.inventories
                .get_mut(&recipient_id)
                .unwrap()
                .add_instance(&mut self.items, inst_id)?;
        }
        if mail.attached_tokens > 0 {
            self.ledger.release_from_escrow_pool(
                recipient_id,
                mail.attached_tokens,
                operation_id,
                "mail_claim_tokens",
                now_ms,
            )?;
        }
        self.social.mails.get_mut(&mail_id).unwrap().claimed_at_ms = Some(now_ms);
        self.record_committed_receipt(
            operation_id,
            format!("char:{recipient_id}"),
            "claim_mail",
            fp,
            &true,
            now_ms,
        )?;
        Ok(())
    }

    /// Mail past its expiry whose attachments were never claimed: what a
    /// sweeper passes to `refund_expired_mail`.
    pub fn expired_unsettled_mail(&self, now_ms: TimestampMs) -> Vec<MailId> {
        self.social
            .mails
            .values()
            .filter(|mail| {
                now_ms >= mail.expires_at_ms
                    && mail.claimed_at_ms.is_none()
                    && mail.refunded_at_ms.is_none()
                    && (mail.attached_tokens > 0 || mail.attached_instance_id.is_some())
            })
            .map(|mail| mail.mail_id)
            .collect()
    }

    /// Return an expired mail's escrowed tokens and item to its sender (the
    /// item goes to the pending box when the inventory is full). Idempotent.
    pub fn refund_expired_mail(
        &mut self,
        mail_id: MailId,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        self.ensure_db_available()?;
        let fp = fingerprint_payload("refund_mail", &mail_id)?;
        if let ReceiptCheck::Replay(_) =
            self.receipts
                .check_for_actor(MAIL_REFUND_ACTOR, operation_id, fp, now_ms)?
        {
            return Ok(());
        }
        let mail = self
            .social
            .mails
            .get(&mail_id)
            .ok_or_else(|| BackendError::NotFound("mail not found".into()))?
            .clone();
        if mail.claimed_at_ms.is_some() || mail.refunded_at_ms.is_some() {
            return Err(BackendError::InvalidState(
                "mail attachments already settled".into(),
            ));
        }
        if now_ms < mail.expires_at_ms {
            return Err(BackendError::InvalidState("mail has not expired".into()));
        }
        let inventory = self
            .inventories
            .get(&mail.sender_id)
            .ok_or_else(|| BackendError::NotFound("sender inventory".into()))?;
        if mail.attached_instance_id.is_some() && inventory.instance_room() == 0 {
            return Err(BackendError::PendingRewardsFull);
        }
        if let Some(inst_id) = mail.attached_instance_id {
            self.inventories
                .get_mut(&mail.sender_id)
                .ok_or_else(|| BackendError::NotFound("sender inventory".into()))?
                .return_instance(&mut self.items, inst_id, operation_id, now_ms)?;
        }
        if mail.attached_tokens > 0 {
            self.ledger.release_from_escrow_pool(
                mail.sender_id,
                mail.attached_tokens,
                operation_id,
                "mail_refund_tokens",
                now_ms,
            )?;
        }
        if let Some(mail) = self.social.mails.get_mut(&mail_id) {
            mail.refunded_at_ms = Some(now_ms);
        }
        self.record_committed_receipt(
            operation_id,
            MAIL_REFUND_ACTOR.to_string(),
            "refund_mail",
            fp,
            &true,
            now_ms,
        )?;
        Ok(())
    }

    // ---- Audited Administrative Operations (BE019) ----

    pub fn admin_set_account_suspension(
        &mut self,
        actor_id: &str,
        actor_role: AccountRole,
        account_id: AccountId,
        suspended: bool,
        reason: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<AdminAuditLogEntry> {
        self.ensure_db_available()?;
        ensure_admin_role_and_reason(actor_role, reason)?;
        // Replaying the same request returns its audit entry instead of
        // bumping the session generation and logging it twice.
        let fp = fingerprint_payload(
            "admin_suspension",
            &(actor_id, account_id, suspended, reason),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(actor_id, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let before = self
            .accounts
            .get_account(account_id)
            .ok_or_else(|| BackendError::NotFound(format!("account {account_id}")))?
            .status;
        self.accounts
            .set_suspension(account_id, suspended, Some(reason.to_string()), now_ms)?;
        let after = self
            .accounts
            .get_account(account_id)
            .ok_or_else(|| BackendError::NotFound(format!("account {account_id}")))?
            .status;
        let entry = self.append_audit(
            actor_id,
            actor_role,
            if suspended {
                "suspend_account"
            } else {
                "unsuspend_account"
            },
            format!("account:{account_id}"),
            reason,
            operation_id,
            format!("{{\"status\":\"{before:?}\"}}"),
            format!("{{\"status\":\"{after:?}\"}}"),
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            actor_id.to_owned(),
            "admin_suspension",
            fp,
            &entry,
            now_ms,
        )?;
        Ok(entry)
    }

    /// Chat as an owned character: the account must own the speaker.
    pub fn send_chat(
        &mut self,
        account_id: AccountId,
        character_id: CharacterId,
        channel: crate::social::ChatChannel,
        text: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<crate::social::ChatMessage> {
        let owned = self
            .characters
            .get(&character_id)
            .is_some_and(|profile| profile.account_id == account_id);
        if !owned {
            return Err(BackendError::PermissionDenied(
                "character does not belong to the account".into(),
            ));
        }
        self.social
            .send_chat(account_id, character_id, channel, text, now_ms)
    }

    /// Audited, idempotent mute (BE014): Moderator or Admin with a reason.
    #[allow(clippy::too_many_arguments)]
    pub fn admin_mute_account(
        &mut self,
        actor_id: &str,
        actor_role: AccountRole,
        account_id: AccountId,
        until_ms: TimestampMs,
        reason: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<AdminAuditLogEntry> {
        self.ensure_db_available()?;
        ensure_admin_role_and_reason(actor_role, reason)?;
        let fp = fingerprint_payload("admin_mute", &(actor_id, account_id, until_ms, reason))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(actor_id, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        if self.accounts.get_account(account_id).is_none() {
            return Err(BackendError::NotFound(format!("account {account_id}")));
        }
        self.social.mute_account(account_id, until_ms);
        let entry = self.append_audit(
            actor_id,
            actor_role,
            "mute_account",
            format!("account:{account_id}"),
            reason,
            operation_id,
            "{}".into(),
            format!("{{\"muted_until_ms\":{until_ms}}}"),
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            actor_id.to_owned(),
            "admin_mute",
            fp,
            &entry,
            now_ms,
        )?;
        Ok(entry)
    }

    pub fn admin_grant_tokens(
        &mut self,
        actor_id: &str,
        actor_role: AccountRole,
        character_id: CharacterId,
        amount: i64,
        reason: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<OperationReceipt> {
        self.ensure_db_available()?;
        ensure_admin_role_and_reason(actor_role, reason)?;
        if actor_role != AccountRole::Admin {
            return Err(BackendError::PermissionDenied(
                "only Admin may grant currency".into(),
            ));
        }
        let fp = fingerprint_payload(
            "admin_grant_tokens",
            &(actor_id, character_id, amount, reason),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(actor_id, operation_id, fp, now_ms)?
        {
            return Ok(r);
        }
        if !self.characters.contains_key(&character_id) {
            return Err(BackendError::NotFound(format!("character {character_id}")));
        }
        let before = self.ledger.balance(character_id).available;
        self.ledger
            .credit_from_mint(character_id, amount, operation_id, "admin_grant", now_ms)?;
        let after = self.ledger.balance(character_id).available;
        self.append_audit(
            actor_id,
            actor_role,
            "grant_tokens",
            format!("character:{character_id}"),
            reason,
            operation_id,
            format!("{{\"available\":{before}}}"),
            format!("{{\"available\":{after}}}"),
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            actor_id.to_string(),
            "admin_grant_tokens",
            fp,
            &after,
            now_ms,
        )
    }

    /// Collects every `item_id` currently held in inventories, equipment, storage, pending rewards, market, or mail.
    pub fn referenced_item_ids(&self) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        for inv in self.inventories.values() {
            for slot in inv.slots.values() {
                ids.insert(slot.item_id.clone());
            }
            for pr in &inv.pending_rewards {
                ids.insert(pr.item_id.clone());
            }
        }
        for st in self.storages.values() {
            for slot in st.slots.values() {
                ids.insert(slot.item_id.clone());
            }
        }
        for inst in self.items.all_instances() {
            if inst.location != ItemLocation::Destroyed {
                ids.insert(inst.item_id.clone());
            }
        }
        // Expired listings still hold goods until reclaimed: keep their items.
        for l in self.marketplace.listings.values() {
            if matches!(l.status, ListingStatus::Active | ListingStatus::Expired) {
                ids.insert(l.item_id.clone());
            }
        }
        ids
    }

    /// Stages, validates, activates, and audits a live content revision (`BE021`).
    pub fn admin_publish_content(
        &mut self,
        actor_id: &str,
        actor_role: AccountRole,
        candidate: BackendCatalog,
        reason: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<u32> {
        self.ensure_db_available()?;
        ensure_content_admin(actor_role, reason)?;
        // The server's own digest of the candidate, not the one it claims.
        let digest = crate::live_content::catalog_content_digest(&candidate)?;
        let fp = fingerprint_payload("admin_publish_content", &(actor_id, digest, reason))?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(actor_id, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let prev_rev = self.content.active_revision();
        let referenced = self.referenced_item_ids();
        let rev = self
            .content
            .stage_candidate(candidate, &referenced, actor_id)?;
        let active = self.content.activate_staged(rev, actor_id, now_ms)?.clone();
        self.npc_shops.sync_with_catalog(&active);
        self.territories.sync_with_catalog(&active, now_ms);
        self.metrics.content_active_revision = rev;
        self.append_audit(
            actor_id,
            actor_role,
            "publish_content",
            format!("content_revision:{rev}"),
            reason,
            operation_id,
            format!("{{\"revision\":{prev_rev}}}"),
            format!("{{\"revision\":{rev}}}"),
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            actor_id.to_owned(),
            "admin_publish_content",
            fp,
            &rev,
            now_ms,
        )?;
        Ok(rev)
    }

    pub fn admin_rollback_content(
        &mut self,
        actor_id: &str,
        actor_role: AccountRole,
        target_revision: u32,
        reason: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<u32> {
        self.ensure_db_available()?;
        ensure_content_admin(actor_role, reason)?;
        let fp = fingerprint_payload(
            "admin_rollback_content",
            &(actor_id, target_revision, reason),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(actor_id, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        let prev_rev = self.content.active_revision();
        let referenced = self.referenced_item_ids();
        let active = self
            .content
            .rollback_to_revision(target_revision, &referenced, actor_id, now_ms)?
            .clone();
        self.npc_shops.sync_with_catalog(&active);
        self.territories.sync_with_catalog(&active, now_ms);
        self.metrics.content_active_revision = target_revision;
        self.append_audit(
            actor_id,
            actor_role,
            "rollback_content",
            format!("content_revision:{target_revision}"),
            reason,
            operation_id,
            format!("{{\"revision\":{prev_rev}}}"),
            format!("{{\"revision\":{target_revision}}}"),
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            actor_id.to_owned(),
            "admin_rollback_content",
            fp,
            &target_revision,
            now_ms,
        )?;
        Ok(target_revision)
    }

    /// Emits a transactional outbox event AND synchronously feeds the quest tracker.
    pub fn emit_domain_event(
        &mut self,
        operation_id: OperationId,
        topic: &str,
        event: DomainEvent,
        now_ms: TimestampMs,
    ) {
        let catalog = self.content.active().clone();
        self.quests.apply_event(&catalog, &event, now_ms);
        self.outbox.enqueue(operation_id, topic, event, now_ms);
    }

    pub fn admin_audit_logs(&self) -> &[AdminAuditLogEntry] {
        &self.admin_audit
    }

    pub fn metrics_snapshot(&self) -> BackendMetrics {
        let mut m = self.metrics.clone();
        m.db_available = self.db_available;
        m.content_active_revision = self.content.active_revision();
        m.outbox_pending = self.outbox.pending_count() as u64;
        m.market_active_listings = self
            .marketplace
            .listings
            .values()
            .filter(|l| l.status == ListingStatus::Active)
            .count() as u64;
        m.active_players = self.characters.len() as u64;
        m
    }

    /// Runs complete end-to-end economic & single-occupancy reconciliation across ALL domains (`BE007`, `BE008`).
    pub fn reconcile_economy(&self) -> BackendResult<EconomyReconciliation> {
        let mail_escrow = self.social.total_unclaimed_mail_tokens();
        let ledger = self.ledger.reconcile(mail_escrow)?;

        // Verify per-character trade reserved tokens match wallet.reserved exactly.
        let mut expected_reserved: BTreeMap<CharacterId, i64> = BTreeMap::new();
        for trade in self.trades.values() {
            if !trade.is_terminal() {
                *expected_reserved.entry(trade.char_a).or_insert(0) += trade.offer_a.tokens;
                *expected_reserved.entry(trade.char_b).or_insert(0) += trade.offer_b.tokens;
            }
        }
        let mut total_trade_reserved = 0i64;
        for &cid in self.characters.keys() {
            let expected = expected_reserved.get(&cid).copied().unwrap_or(0);
            let actual = self.ledger.balance(cid).reserved;
            if actual != expected {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "character {cid} reserved mismatch: wallet={actual}, active_trades={expected}"
                )));
            }
            total_trade_reserved += actual;
        }

        // Verify stack bounds AND count exact physical occurrences of every unique ItemInstanceId!
        let mut seen_instances: BTreeMap<ItemInstanceId, usize> = BTreeMap::new();
        let catalog = self.catalog();
        for inv in self.inventories.values() {
            for slot in inv.slots.values() {
                let def = catalog.items.get(&slot.item_id).ok_or_else(|| {
                    BackendError::EconomyInvariantViolation(format!("orphan item {}", slot.item_id))
                })?;
                if slot.quantity == 0
                    || slot.quantity > def.max_stack
                    || slot.reserved_qty > slot.quantity
                {
                    return Err(BackendError::EconomyInvariantViolation(format!(
                        "invalid stack slot on char {}: {:?}",
                        inv.character_id, slot
                    )));
                }
                if let Some(id) = slot.instance_id {
                    *seen_instances.entry(id).or_insert(0) += 1;
                }
            }
            for pr in &inv.pending_rewards {
                if let Some(id) = pr.instance_id {
                    *seen_instances.entry(id).or_insert(0) += 1;
                }
            }
        }
        for equip in self.equipment.values() {
            for &id in equip.slots.values() {
                *seen_instances.entry(id).or_insert(0) += 1;
            }
        }
        for st in self.storages.values() {
            for slot in st.slots.values() {
                if let Some(id) = slot.instance_id {
                    *seen_instances.entry(id).or_insert(0) += 1;
                }
            }
        }
        for trade in self.trades.values() {
            if !trade.is_terminal() {
                for &id in trade
                    .offer_a
                    .unique_instances
                    .iter()
                    .chain(trade.offer_b.unique_instances.iter())
                {
                    *seen_instances.entry(id).or_insert(0) += 1;
                }
            }
        }
        // An expired listing keeps its instance in escrow until reclaimed.
        for listing in self.marketplace.listings.values() {
            if matches!(
                listing.status,
                ListingStatus::Active | ListingStatus::Expired
            ) && let Some(id) = listing.instance_id
            {
                *seen_instances.entry(id).or_insert(0) += 1;
            }
        }
        for mail in self.social.mails.values() {
            if mail.claimed_at_ms.is_none()
                && mail.refunded_at_ms.is_none()
                && let Some(id) = mail.attached_instance_id
            {
                *seen_instances.entry(id).or_insert(0) += 1;
            }
        }

        let mut checked = 0usize;
        for inst in self.items.all_instances() {
            checked += 1;
            let count = seen_instances.get(&inst.instance_id).copied().unwrap_or(0);
            let expected_count = usize::from(inst.location != ItemLocation::Destroyed);
            if count != expected_count {
                return Err(BackendError::EconomyInvariantViolation(format!(
                    "unique instance {} location={:?} expected occurrences={expected_count}, found={count}",
                    inst.instance_id.to_hyphenated(),
                    inst.location
                )));
            }
        }

        Ok(EconomyReconciliation {
            ledger,
            unique_instances_checked: checked,
            total_trade_reserved_tokens: total_trade_reserved,
        })
    }

    fn record_committed_receipt<T: Serialize>(
        &mut self,
        operation_id: OperationId,
        actor_id: String,
        kind: &str,
        payload_sha256: [u8; 32],
        response: &T,
        now_ms: TimestampMs,
    ) -> BackendResult<OperationReceipt> {
        let response_json = serde_json::to_string(response)
            .map_err(|e| BackendError::InvalidState(format!("serialize receipt: {e}")))?;
        let receipt = OperationReceipt {
            operation_id,
            actor_id,
            operation_kind: kind.to_string(),
            payload_sha256,
            status: OperationStatus::Committed,
            response_json,
            created_at_ms: now_ms,
        };
        self.receipts.record(receipt.clone());
        self.metrics.economic_tx_total += 1;
        Ok(receipt)
    }

    #[allow(clippy::too_many_arguments)]
    fn append_audit(
        &mut self,
        actor_id: &str,
        actor_role: AccountRole,
        action: &str,
        target_ref: String,
        reason: &str,
        operation_id: OperationId,
        before_json: String,
        after_json: String,
        now_ms: TimestampMs,
    ) -> AdminAuditLogEntry {
        let audit_id = self.next_audit_id;
        self.next_audit_id += 1;
        let entry = AdminAuditLogEntry {
            audit_id,
            actor_id: actor_id.to_string(),
            actor_role,
            action: action.to_string(),
            target_ref: target_ref.clone(),
            reason: reason.to_string(),
            operation_id,
            before_json,
            after_json,
            created_at_ms: now_ms,
        };
        tracing::info!(
            audit_id = entry.audit_id,
            actor_id = %entry.actor_id,
            action = %entry.action,
            target_ref = %entry.target_ref,
            "audited administrative operation"
        );
        self.admin_audit.push(entry.clone());
        self.outbox.enqueue(
            operation_id,
            "admin_audit",
            DomainEvent::AdminActionAudited {
                actor_id: actor_id.to_string(),
                action: action.to_string(),
                target_ref,
            },
            now_ms,
        );
        entry
    }

    /// Convenience helper for login/session tests.
    pub fn login(
        &mut self,
        username: &str,
        password: &str,
        client_key: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<IssuedSession> {
        match self.accounts.login(username, password, client_key, now_ms) {
            Ok(s) => Ok(s),
            Err(e) => {
                if matches!(e, BackendError::RateLimited(_)) {
                    self.metrics.rate_limited_total += 1;
                } else {
                    self.metrics.auth_failures_total += 1;
                }
                Err(e)
            }
        }
    }
}

fn ensure_admin_role_and_reason(role: AccountRole, reason: &str) -> BackendResult<()> {
    if !matches!(role, AccountRole::Moderator | AccountRole::Admin) {
        return Err(BackendError::PermissionDenied(
            "requires Moderator or Admin role".into(),
        ));
    }
    let reason = reason.trim();
    if reason.len() < 3 || reason.len() > MAX_ADMIN_REASON_BYTES {
        return Err(BackendError::InvalidInput(
            "administrative action requires a reason of 3..=500 bytes".into(),
        ));
    }
    Ok(())
}

/// BE014-I03: live content changes are Admin-only, never Moderator.
fn ensure_content_admin(role: AccountRole, reason: &str) -> BackendResult<()> {
    ensure_admin_role_and_reason(role, reason)?;
    if role != AccountRole::Admin {
        return Err(BackendError::PermissionDenied(
            "only Admin may publish or roll back content".into(),
        ));
    }
    Ok(())
}

const MAX_ADMIN_REASON_BYTES: usize = 500;
const MAIL_REFUND_ACTOR: &str = "system:mail_refund";
const TRADE_CANCEL_ACTOR: &str = "system:trade_cancel";

fn char_actor(character_id: CharacterId) -> String {
    format!("char:{character_id}")
}

/// Stack paths (sell, list, trade a quantity) take only stackable items;
/// unique instances move by instance id (audit: stack paths minted value).
fn stackable_item<'a>(
    catalog: &'a BackendCatalog,
    item_id: &str,
) -> BackendResult<&'a crate::content::ItemDef> {
    let item = catalog
        .items
        .get(item_id)
        .ok_or_else(|| BackendError::NotFound(format!("item {item_id}")))?;
    if !item.stackable {
        return Err(BackendError::InvalidInput(format!(
            "item {item_id} is unique; use its instance"
        )));
    }
    Ok(item)
}

/// The highest item upgrade level (BE013).
const MAX_UPGRADE_LEVEL: u8 = 15;

/// Whether an instance sits in its owner's inventory or equipment, not in
/// trade, market or mail escrow.
fn held_by(location: &ItemLocation, character_id: CharacterId) -> bool {
    matches!(
        location,
        ItemLocation::Inventory { character_id: owner, .. }
            | ItemLocation::Equipment { character_id: owner, .. } if *owner == character_id
    )
}
