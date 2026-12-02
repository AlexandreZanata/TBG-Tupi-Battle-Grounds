//! Character lifecycle, session authorization, equipment loadouts, derived stats, and item repair (`BE004`, `BE014`, `C010`).

use crate::accounts::{AccountRole, IssuedSession};
use crate::content::EquipSlot;
use crate::equipment::{DerivedStats, EquipmentLoadout, repair_cost_tokens};
use crate::error::{BackendError, BackendResult};
use crate::ids::{
    AccountId, CharacterId, ItemInstanceId, OperationId, SessionGeneration, TimestampMs,
};
use crate::inventory::CharacterInventory;
use crate::progression::CharacterProfile;
use crate::storage::PersonalStorage;
use crate::transactions::{ReceiptCheck, fingerprint_payload};

use super::BackendEngine;
use super::support::{char_actor, held_by};

impl BackendEngine {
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

    /// Single-use, audited claim linking an existing preview character (authenticated by a valid
    /// preview `dev_credential` digest) to a logged-in persistent account (`BE25` Decision 4).
    #[allow(clippy::too_many_arguments)]
    pub fn claim_preview_character(
        &mut self,
        account_id: AccountId,
        preview_character_id: CharacterId,
        dev_credential_digest: [u8; 32],
        display_name: &str,
        region_id: &str,
        operation_id: OperationId,
        now_ms: TimestampMs,
    ) -> BackendResult<CharacterId> {
        self.ensure_db_available()?;
        let actor = format!("acct:{account_id}");
        let fp = fingerprint_payload(
            "claim_preview_character",
            &(account_id, preview_character_id, dev_credential_digest),
        )?;
        if let ReceiptCheck::Replay(r) =
            self.receipts
                .check_for_actor(&actor, operation_id, fp, now_ms)?
        {
            return serde_json::from_str(&r.response_json)
                .map_err(|e| BackendError::InvalidState(format!("decode replay: {e}")));
        }
        if self
            .claimed_preview_credentials
            .contains(&dev_credential_digest)
        {
            return Err(BackendError::Expired(
                "preview dev credential already claimed".into(),
            ));
        }
        if let Some(existing_owner) = self.accounts.owner_of_character(preview_character_id) {
            return Err(BackendError::AlreadyExists(format!(
                "preview character {preview_character_id} already owned by account {existing_owner}"
            )));
        }
        let trimmed = display_name.trim();
        if !(3..=24).contains(&trimmed.len()) {
            return Err(BackendError::InvalidInput(
                "display_name must be 3..=24 chars".into(),
            ));
        }
        self.accounts
            .attach_character(account_id, preview_character_id)?;
        self.claimed_preview_credentials
            .insert(dev_credential_digest);
        if self.next_character_id <= preview_character_id {
            self.next_character_id = preview_character_id.saturating_add(1);
        }
        let catalog = self.content.active().clone();
        self.characters
            .entry(preview_character_id)
            .or_insert_with(|| {
                CharacterProfile::new(
                    self.world_id,
                    account_id,
                    preview_character_id,
                    trimmed.to_string(),
                    region_id.to_string(),
                    &catalog,
                )
            })
            .account_id = account_id;
        self.inventories
            .entry(preview_character_id)
            .or_insert_with(|| CharacterInventory::new(preview_character_id, &catalog));
        self.storages
            .entry(preview_character_id)
            .or_insert_with(|| PersonalStorage::new(preview_character_id, &catalog));
        self.equipment
            .entry(preview_character_id)
            .or_insert_with(|| EquipmentLoadout::new(preview_character_id));
        self.ledger.ensure_wallet(preview_character_id);

        self.append_audit(
            &actor,
            AccountRole::Moderator,
            "claim_preview_character",
            format!("char:{preview_character_id}"),
            "preview character claimed with valid single-use dev credential",
            operation_id,
            r#"{"owner_account_id":null}"#.to_string(),
            serde_json::json!({
                "owner_account_id": account_id,
                "character_id": preview_character_id
            })
            .to_string(),
            now_ms,
        );
        self.record_committed_receipt(
            operation_id,
            actor,
            "claim_preview_character",
            fp,
            &preview_character_id,
            now_ms,
        )?;
        Ok(preview_character_id)
    }

    /// Switches `character_id`'s active mount to an already-owned mount (`BE014`, `BE25` F2).
    pub fn switch_mount(&mut self, character_id: CharacterId, mount_id: &str) -> BackendResult<()> {
        self.ensure_db_available()?;
        let profile = self
            .characters
            .get_mut(&character_id)
            .ok_or_else(|| BackendError::NotFound(format!("character {character_id}")))?;
        profile.switch_mount(mount_id)
    }

    /// Authenticates and verifies `session_generation` + character ownership before executing player commands.
    pub fn authorize_character_command(
        &mut self,
        access_token: &str,
        command_generation: SessionGeneration,
        character_id: CharacterId,
        now_ms: TimestampMs,
    ) -> BackendResult<AccountId> {
        self.last_observed_ms = self.last_observed_ms.max(now_ms);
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

    /// Convenience helper for login/session tests.
    pub fn login(
        &mut self,
        username: &str,
        password: &str,
        client_key: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<IssuedSession> {
        self.last_observed_ms = self.last_observed_ms.max(now_ms);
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
