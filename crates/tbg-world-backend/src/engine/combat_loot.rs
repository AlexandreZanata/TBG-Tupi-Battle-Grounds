//! Authoritative creature kill rewards, range validation, combat abilities, and reward rehearsal (`BE006`, `BE013`).

use crate::combat_rules::AbilityActivationOutcome;
use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, OperationId, SeededRng, TimestampMs, Uuid128};
use crate::items::ItemStore;
use crate::loot::{
    KillPosition, KillRewardKey, KillRewardOutcome, MAX_KILL_REWARD_DISTANCE_CM, roll_loot_table,
};
use crate::transactions::{DomainEvent, ReceiptCheck, fingerprint_payload};

use super::BackendEngine;
use super::support::char_actor;

impl BackendEngine {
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

    /// Deliver `rewards` to a copy of the character's inventory (with a
    /// scratch item store): the real delivery then cannot fail halfway.
    pub(super) fn rehearse_rewards(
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
}
