//! Fenced character-level `DomainCommand` dispatch onto `BackendEngine` (`BE24` §2.3, `BE25` F5).

use crate::engine::BackendEngine;
use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, CharacterId, OperationId, TimestampMs};
use crate::protocol::DomainCommand;

pub(super) fn dispatch_engine_character_cmd(
    eng: &mut BackendEngine,
    account_id: AccountId,
    cid: CharacterId,
    op_id: OperationId,
    cmd: DomainCommand,
    now_ms: TimestampMs,
) -> BackendResult<serde_json::Value> {
    match cmd {
        DomainCommand::InventoryMove { from_slot, to_slot } => {
            eng.inventory_move(cid, from_slot, to_slot)?;
            Ok(serde_json::json!({ "moved": true }))
        }
        DomainCommand::InventorySplit {
            from_slot,
            to_slot,
            amount,
        } => {
            eng.inventory_split(cid, from_slot, to_slot, amount)?;
            Ok(serde_json::json!({ "split": true }))
        }
        DomainCommand::InventoryMerge { from_slot, to_slot } => {
            eng.inventory_merge(cid, from_slot, to_slot)?;
            Ok(serde_json::json!({ "merged": true }))
        }
        DomainCommand::InventoryDestroy { slot } => {
            eng.inventory_destroy(cid, slot, op_id, now_ms)?;
            Ok(serde_json::json!({ "destroyed": true }))
        }
        DomainCommand::StorageDepositStack { item_id, qty } => {
            eng.storage_deposit_stack(cid, &item_id, qty, op_id, now_ms)?;
            Ok(serde_json::json!({ "deposited": true }))
        }
        DomainCommand::StorageWithdrawStack { item_id, qty } => {
            eng.storage_withdraw_stack(cid, &item_id, qty, op_id, now_ms)?;
            Ok(serde_json::json!({ "withdrawn": true }))
        }
        DomainCommand::StorageDepositInstance { instance_id } => {
            let slot = eng.storage_deposit_instance(cid, instance_id, op_id, now_ms)?;
            Ok(serde_json::json!({ "storage_slot": slot }))
        }
        DomainCommand::StorageWithdrawInstance { instance_id } => {
            let slot = eng.storage_withdraw_instance(cid, instance_id, op_id, now_ms)?;
            Ok(serde_json::json!({ "inventory_slot": slot }))
        }
        DomainCommand::ClaimPendingReward { reward_id } => {
            eng.claim_pending_reward(cid, reward_id, op_id, now_ms)?;
            Ok(serde_json::json!({ "claimed": true }))
        }
        DomainCommand::EquipItem { instance_id, slot } => {
            let replaced = eng.equip_item(cid, instance_id, slot)?;
            Ok(serde_json::json!({ "replaced": replaced.map(|id| id.to_hyphenated()) }))
        }
        DomainCommand::UnequipItem { slot } => {
            let inst = eng.unequip_item(cid, slot)?;
            Ok(serde_json::json!({ "instance_id": inst.to_hyphenated() }))
        }
        DomainCommand::RepairItem { instance_id } => {
            let cost = eng.repair_item(cid, instance_id, op_id, now_ms)?;
            Ok(serde_json::json!({ "cost": cost }))
        }
        DomainCommand::NpcShopBuy {
            shop_id,
            item_id,
            qty,
            price_revision,
        } => {
            let spent = eng.npc_buy(cid, &shop_id, &item_id, qty, price_revision, op_id, now_ms)?;
            Ok(serde_json::json!({ "spent": spent }))
        }
        DomainCommand::NpcShopSell {
            shop_id,
            item_id,
            qty,
            price_revision,
        } => {
            let earned =
                eng.npc_sell_stack(cid, &shop_id, &item_id, qty, price_revision, op_id, now_ms)?;
            Ok(serde_json::json!({ "earned": earned }))
        }
        DomainCommand::TradeRequest {
            target_character_id,
        } => {
            let tid = eng.trade_request(cid, target_character_id, op_id, now_ms)?;
            Ok(serde_json::json!({ "trade_id": tid.to_hyphenated() }))
        }
        DomainCommand::TradeAccept { trade_id } => {
            eng.trade_accept(trade_id, cid, op_id, now_ms)?;
            Ok(serde_json::json!({ "accepted": true }))
        }
        DomainCommand::TradeSetTokens { trade_id, tokens } => {
            let rev = eng.trade_set_tokens(trade_id, cid, tokens, op_id, now_ms)?;
            Ok(serde_json::json!({ "offer_revision": rev }))
        }
        DomainCommand::TradeAddInstance {
            trade_id,
            instance_id,
        } => {
            let rev = eng.trade_add_instance(trade_id, cid, instance_id, op_id, now_ms)?;
            Ok(serde_json::json!({ "offer_revision": rev }))
        }
        DomainCommand::TradeAddStack {
            trade_id,
            item_id,
            qty,
        } => {
            let rev = eng.trade_add_stack(trade_id, cid, &item_id, qty, op_id, now_ms)?;
            Ok(serde_json::json!({ "offer_revision": rev }))
        }
        DomainCommand::TradeLock { trade_id } => {
            let state = eng.trade_lock(trade_id, cid, op_id, now_ms)?;
            Ok(serde_json::json!({ "state": format!("{state:?}") }))
        }
        DomainCommand::TradeConfirm {
            trade_id,
            expected_revision,
        } => {
            let done = eng.trade_confirm(trade_id, cid, expected_revision, op_id, now_ms)?;
            Ok(serde_json::json!({ "completed": done }))
        }
        DomainCommand::TradeCancel { trade_id } => {
            eng.trade_cancel(trade_id, cid, op_id, now_ms)?;
            Ok(serde_json::json!({ "cancelled": true }))
        }
        DomainCommand::MarketListStack {
            item_id,
            qty,
            total_price,
            ttl_ms,
        } => {
            let lid =
                eng.market_list_stack(cid, &item_id, qty, total_price, ttl_ms, op_id, now_ms)?;
            Ok(serde_json::json!({ "listing_id": lid.to_hyphenated() }))
        }
        DomainCommand::MarketListInstance {
            instance_id,
            total_price,
            ttl_ms,
        } => {
            let lid =
                eng.market_list_instance(cid, instance_id, total_price, ttl_ms, op_id, now_ms)?;
            Ok(serde_json::json!({ "listing_id": lid.to_hyphenated() }))
        }
        DomainCommand::MarketSearch(query) => {
            let page = eng
                .marketplace
                .search(eng.content.active(), &query, now_ms)?;
            Ok(serde_json::to_value(page).unwrap_or_default())
        }
        DomainCommand::MarketBuy { listing_id } => {
            let tx = eng.market_buy(cid, listing_id, op_id, now_ms)?;
            Ok(serde_json::to_value(tx).unwrap_or_default())
        }
        DomainCommand::MarketCancel { listing_id } => {
            eng.market_cancel_or_reclaim(cid, listing_id, op_id, now_ms)?;
            Ok(serde_json::json!({ "cancelled": true }))
        }
        DomainCommand::CraftRecipe {
            recipe_id,
            upgrade_instance_id,
        } => {
            let receipt = eng.craft_recipe(cid, &recipe_id, upgrade_instance_id, op_id, now_ms)?;
            Ok(serde_json::to_value(receipt).unwrap_or_default())
        }
        DomainCommand::UseAbility {
            ability_id,
            target_character_id,
        } => {
            let outcome =
                eng.activate_ability(cid, &ability_id, target_character_id, op_id, now_ms)?;
            Ok(serde_json::to_value(outcome).unwrap_or_default())
        }
        DomainCommand::SwitchMount { mount_id } => {
            eng.switch_mount(cid, &mount_id)?;
            Ok(serde_json::json!({ "active_mount_id": mount_id }))
        }
        DomainCommand::QuestAccept { quest_id } => {
            let progress = eng.quest_accept(cid, &quest_id, now_ms)?;
            Ok(serde_json::to_value(progress).unwrap_or_default())
        }
        DomainCommand::QuestClaim { quest_id } => {
            eng.claim_quest_reward(cid, &quest_id, op_id, now_ms)?;
            Ok(serde_json::json!({ "claimed": true }))
        }
        DomainCommand::ClaimWorldEvent {
            event_id,
            occurrence_id,
        } => {
            eng.claim_world_event_reward(cid, &event_id, occurrence_id, op_id, now_ms)?;
            Ok(serde_json::json!({ "claimed": true }))
        }
        DomainCommand::SendChat { channel, text } => {
            let msg = eng.send_chat(account_id, cid, channel, &text, now_ms)?;
            Ok(serde_json::to_value(msg).unwrap_or_default())
        }
        DomainCommand::PartyCreate => {
            let pid = eng.party_create(cid)?;
            Ok(serde_json::json!({ "party_id": pid.to_hyphenated() }))
        }
        DomainCommand::PartyInvite {
            party_id,
            invitee_id,
        } => {
            eng.party_invite(party_id, cid, invitee_id)?;
            Ok(serde_json::json!({ "invited": true }))
        }
        DomainCommand::PartyAcceptInvite { party_id } => {
            eng.party_accept_invite(party_id, cid)?;
            Ok(serde_json::json!({ "joined": true }))
        }
        DomainCommand::GuildCreate { name } => {
            let gid = eng.guild_create(cid, &name, op_id, now_ms)?;
            Ok(serde_json::json!({ "guild_id": gid.to_hyphenated() }))
        }
        DomainCommand::GuildAddMember {
            guild_id,
            target_id,
        } => {
            eng.guild_add_member(guild_id, cid, target_id)?;
            Ok(serde_json::json!({ "added": true }))
        }
        DomainCommand::GuildSetRole {
            guild_id,
            target_id,
            role,
        } => {
            eng.guild_set_role(guild_id, cid, target_id, role)?;
            Ok(serde_json::json!({ "updated": true }))
        }
        DomainCommand::GuildKickMember {
            guild_id,
            target_id,
        } => {
            eng.guild_kick_member(guild_id, cid, target_id)?;
            Ok(serde_json::json!({ "kicked": true }))
        }
        DomainCommand::SendMail {
            recipient_id,
            subject,
            body,
            attached_tokens,
            attached_instance_id,
        } => {
            let mid = eng.send_mail(
                cid,
                recipient_id,
                &subject,
                &body,
                attached_tokens,
                attached_instance_id,
                crate::social::MAX_MAIL_TTL_MS,
                op_id,
                now_ms,
            )?;
            Ok(serde_json::json!({ "mail_id": mid.to_hyphenated() }))
        }
        DomainCommand::ClaimMail { mail_id } => {
            eng.claim_mail_attachments(cid, mail_id, op_id, now_ms)?;
            Ok(serde_json::json!({ "claimed": true }))
        }
        DomainCommand::TerritoryContest { territory_id } => {
            let res = eng.territory_contest(cid, &territory_id, now_ms)?;
            Ok(serde_json::to_value(res).unwrap_or_default())
        }
        _ => Err(BackendError::InvalidState(
            "unexpected command variant".into(),
        )),
    }
}
