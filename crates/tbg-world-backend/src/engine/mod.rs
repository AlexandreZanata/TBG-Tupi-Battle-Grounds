//! Authoritative modular-monolith `BackendEngine` façade coordinating domain slices (`BE005`, `BE012`, `BE013`).

mod admin;
mod characters;
mod combat_loot;
mod crafting;
mod inventory_storage;
mod mail_social;
mod marketplace;
mod metrics;
mod npc_shop;
mod party_guild_territory;
mod quests_events;
mod support;
mod trade;
mod trade_settlement;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use serde::Serialize;

use crate::accounts::{AccountRole, AccountService, AuthConfig};
use crate::admin::AdminAuditLogEntry;
use crate::combat_rules::CombatCooldowns;
use crate::content::BackendCatalog;
use crate::crafting::CraftingReceipt;
use crate::equipment::EquipmentLoadout;
use crate::error::{BackendError, BackendResult};
use crate::gateway::GatewayRouter;
use crate::ids::{CharacterId, OperationId, TimestampMs, TradeId, WorldId};
use crate::inventory::CharacterInventory;
use crate::items::ItemStore;
use crate::ledger::WalletLedger;
use crate::live_content::LiveContentManager;
use crate::loot::KillRewardLedger;
use crate::marketplace::MarketplaceStore;
use crate::npc_shop::NpcShopState;
use crate::observability::{BackendMetrics, LatencyWindow};
use crate::progression::CharacterProfile;
use crate::quests::QuestStore;
use crate::rolling_deploy::{RollingDeployController, WorkerSlot};
use crate::social::SocialStore;
use crate::storage::PersonalStorage;
use crate::territories::TerritoryStore;
use crate::trade::TradeSession;
use crate::transactions::{
    DomainEvent, OperationReceipt, OperationStatus, OutboxQueue, ReceiptStore,
};
use crate::world_events::WorldEventStore;

pub use crate::reconciliation::EconomyReconciliation;
pub use party_guild_territory::{
    TERRITORY_CONTEST_COOLDOWN_MS, TERRITORY_CONTEST_POINTS, TerritoryContestResult,
};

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
    economic_tx_latencies: LatencyWindow,
    tx_started: Option<Instant>,
    /// Latest domain timestamp observed by the engine, used by `metrics_snapshot()`.
    pub(crate) last_observed_ms: TimestampMs,
    /// When `maintenance::run_maintenance` last swept.
    pub(crate) last_maintenance_ms: TimestampMs,
    /// Single-use preview `dev_credential` digests already consumed by `claim_preview_character`.
    pub(crate) claimed_preview_credentials: BTreeSet<[u8; 32]>,
    /// Per-character cooldown timestamps for server-scored `territory_contest`.
    pub(crate) territory_contest_cooldowns: BTreeMap<CharacterId, TimestampMs>,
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
        let regions = catalog.known_regions();
        for rid in &regions {
            deploy.register_region(rid, WorkerSlot::A, now_ms);
            let _ = gateway.update_route(rid, WorkerSlot::A, 1, false);
        }
        let metrics = BackendMetrics {
            db_available: true,
            content_active_revision: active_rev,
            active_regions: regions.len() as u64,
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
            economic_tx_latencies: LatencyWindow::default(),
            tx_started: None,
            last_observed_ms: now_ms,
            last_maintenance_ms: now_ms,
            claimed_preview_credentials: BTreeSet::new(),
            territory_contest_cooldowns: BTreeMap::new(),
            metrics,
        }
    }

    pub fn catalog(&self) -> &BackendCatalog {
        self.content.active()
    }

    /// Advances the internal character ID allocator above hydrated PostgreSQL IDs.
    pub fn advance_next_character_id(&mut self, next: CharacterId) {
        if self.next_character_id < next {
            self.next_character_id = next;
        }
    }

    pub fn set_db_available(&mut self, available: bool) {
        self.db_available = available;
        self.metrics.db_available = available;
    }

    pub(super) fn ensure_db_available(&mut self) -> BackendResult<()> {
        if !self.db_available {
            self.tx_started = None;
            self.metrics.economic_tx_failures_total += 1;
            return Err(BackendError::DatabaseUnavailable(
                "authoritative PostgreSQL unavailable; economic mutation failed closed".into(),
            ));
        }
        self.tx_started = Some(Instant::now());
        Ok(())
    }

    /// Runs complete end-to-end economic & single-occupancy reconciliation across ALL domains (`BE005`, `BE002`, `BE003`).
    pub fn reconcile_economy(&self) -> BackendResult<EconomyReconciliation> {
        crate::reconciliation::reconcile_engine(self)
    }

    pub(super) fn record_committed_receipt<T: Serialize>(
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
        self.last_observed_ms = self.last_observed_ms.max(now_ms);
        if let Some(started) = self.tx_started.take() {
            self.economic_tx_latencies
                .record_us(started.elapsed().as_micros() as u64);
        }
        self.metrics.economic_tx_total += 1;
        Ok(receipt)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn append_audit(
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
}
