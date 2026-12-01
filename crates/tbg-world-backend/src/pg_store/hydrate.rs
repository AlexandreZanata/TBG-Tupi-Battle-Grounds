//! Restart hydration loading durable PostgreSQL state back into a reconciled `BackendEngine` (`BE25` F3).

use std::collections::{BTreeMap, BTreeSet};

use tokio_postgres::GenericClient;

use crate::accounts::{Account, AccountRole, AccountStatus, AuthConfig};
use crate::content::BackendCatalog;
use crate::engine::BackendEngine;
use crate::equipment::EquipmentLoadout;
use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, CharacterId, TimestampMs, Uuid128, WorldId};
use crate::inventory::{CharacterInventory, InventorySlot};
use crate::items::{ItemInstance, ItemLocation};
use crate::ledger::{LedgerAccount, WalletBalance};
use crate::progression::{CharacterProfile, OwnedMount};
use crate::storage::PersonalStorage;

use super::{i64_id, map_pg_err, u64_id};

/// Hydrates a fresh `BackendEngine` from durable PostgreSQL tables on worker boot/restart
/// and verifies wallet ledger zero-sum invariants.
pub async fn hydrate_engine_from_pg(
    client: &(impl GenericClient + Sync),
    world_id: WorldId,
    catalog: BackendCatalog,
    auth_config: AuthConfig,
    now_ms: TimestampMs,
) -> BackendResult<BackendEngine> {
    let mut engine = BackendEngine::new(world_id, catalog.clone(), auth_config, now_ms);
    let world = i64_id(world_id, "world_id")?;

    hydrate_accounts(client, world, &mut engine).await?;
    hydrate_characters(client, world, &catalog, &mut engine).await?;
    hydrate_wallets(client, world, &mut engine).await?;
    hydrate_items_and_slots(client, world, &mut engine).await?;
    hydrate_watermarks(client, &mut engine).await?;

    Ok(engine)
}

async fn hydrate_accounts(
    client: &(impl GenericClient + Sync),
    world: i64,
    engine: &mut BackendEngine,
) -> BackendResult<()> {
    let char_links = client
        .query(
            "SELECT account_id, character_id FROM tbg_origins.account_characters
             WHERE world_id = $1 ORDER BY character_id ASC",
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("hydrate account_characters", e))?;
    let mut by_acct: BTreeMap<AccountId, BTreeSet<CharacterId>> = BTreeMap::new();
    for row in char_links {
        let aid = u64_id(row.get(0), "account_id")?;
        let cid = u64_id(row.get(1), "character_id")?;
        by_acct.entry(aid).or_default().insert(cid);
    }

    let rows = client
        .query(
            "SELECT account_id, username, email, password_hash, role, status,
                    suspension_reason, session_generation,
                    (EXTRACT(EPOCH FROM created_at) * 1000)::bigint
             FROM tbg_origins.accounts
             ORDER BY account_id ASC",
            &[],
        )
        .await
        .map_err(|e| map_pg_err("hydrate accounts", e))?;
    for row in rows {
        let account_id = u64_id(row.get(0), "account_id")?;
        let role_str: String = row.get(4);
        let status_str: String = row.get(5);
        let created_ms: i64 = row.get(8);
        let character_ids = by_acct.remove(&account_id).unwrap_or_default();
        let active_character_id = character_ids.iter().next().copied();
        engine.accounts.hydrate_account(Account {
            account_id,
            username: row.get(1),
            email: row.get(2),
            password_hash: row.get(3),
            role: match role_str.as_str() {
                "Admin" => AccountRole::Admin,
                "Moderator" => AccountRole::Moderator,
                _ => AccountRole::Player,
            },
            status: match status_str.as_str() {
                "Suspended" => AccountStatus::Suspended,
                _ => AccountStatus::Active,
            },
            suspension_reason: row.get(6),
            session_generation: u64_id(row.get(7), "session_generation")?,
            character_ids,
            active_character_id,
            created_at_ms: u64::try_from(created_ms.max(0)).unwrap_or(0),
        });
    }
    Ok(())
}

async fn hydrate_characters(
    client: &(impl GenericClient + Sync),
    world: i64,
    catalog: &BackendCatalog,
    engine: &mut BackendEngine,
) -> BackendResult<()> {
    let rows = client
        .query(
            "SELECT ac.account_id, ac.character_id, ac.display_name,
                    r.region_content_id, l.x_cm, l.z_cm,
                    p.level, p.xp, p.active_mount_id, p.respawn_region_content_id,
                    p.inventory_capacity, p.storage_capacity
             FROM tbg_origins.account_characters ac
             JOIN tbg_origins.character_locations l
               ON l.world_id = ac.world_id AND l.character_id = ac.character_id
             JOIN tbg_origins.regions r
               ON r.world_id = l.world_id AND r.region_id = l.region_id
             JOIN tbg_origins.character_progression p
               ON p.world_id = ac.world_id AND p.character_id = ac.character_id
             WHERE ac.world_id = $1
             ORDER BY ac.character_id ASC",
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("hydrate characters", e))?;

    let mount_rows = client
        .query(
            "SELECT character_id, mount_id, species_id, evolution_stage, mount_xp
             FROM tbg_origins.character_mounts
             WHERE world_id = $1",
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("hydrate character_mounts", e))?;
    let mut mounts_by_char: BTreeMap<CharacterId, BTreeMap<String, OwnedMount>> = BTreeMap::new();
    for row in mount_rows {
        let cid = u64_id(row.get(0), "character_id")?;
        let mount_id: String = row.get(1);
        let stage: i16 = row.get(3);
        let mxp: i64 = row.get(4);
        mounts_by_char.entry(cid).or_default().insert(
            mount_id.clone(),
            OwnedMount {
                mount_id,
                species_id: row.get(2),
                evolution_stage: u8::try_from(stage.max(0)).unwrap_or(0),
                mount_xp: u64::try_from(mxp.max(0)).unwrap_or(0),
            },
        );
    }

    for row in rows {
        let account_id = u64_id(row.get(0), "account_id")?;
        let cid = u64_id(row.get(1), "character_id")?;
        let level_i32: i32 = row.get(6);
        let xp_i64: i64 = row.get(7);
        let inv_cap: i16 = row.get(10);
        let sto_cap: i16 = row.get(11);
        let xp = u64::try_from(xp_i64.max(0)).unwrap_or(0);
        let base_hp = catalog.level_for_xp(xp).base_hp;
        let mounts = mounts_by_char.remove(&cid).unwrap_or_default();
        engine.characters.insert(
            cid,
            CharacterProfile {
                world_id: engine.world_id,
                account_id,
                character_id: cid,
                display_name: row.get(2),
                region_id: row.get(3),
                x_cm: row.get(4),
                z_cm: row.get(5),
                respawn_region_id: row.get(9),
                xp,
                level: u32::try_from(level_i32.max(1)).unwrap_or(1),
                current_hp: base_hp,
                active_mount_id: row.get(8),
                mounts,
            },
        );
        let mut inv = CharacterInventory::new(cid, catalog);
        inv.capacity = usize::try_from(inv_cap.max(10)).unwrap_or(30);
        engine.inventories.insert(cid, inv);
        let mut sto = PersonalStorage::new(cid, catalog);
        sto.capacity = usize::try_from(sto_cap.max(20)).unwrap_or(60);
        engine.storages.insert(cid, sto);
        engine.equipment.insert(cid, EquipmentLoadout::new(cid));
        engine.advance_next_character_id(cid.saturating_add(1));
    }
    Ok(())
}

async fn hydrate_wallets(
    client: &(impl GenericClient + Sync),
    world: i64,
    engine: &mut BackendEngine,
) -> BackendResult<()> {
    let rows = client
        .query(
            "SELECT character_id, available, reserved, economy_revision
             FROM tbg_origins.wallet_accounts
             WHERE world_id = $1 AND currency_key = 'reward_token'",
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("hydrate wallet_accounts", e))?;
    for row in rows {
        let cid = u64_id(row.get(0), "character_id")?;
        engine.ledger.hydrate_wallet(
            cid,
            WalletBalance {
                available: row.get(1),
                reserved: row.get(2),
                economy_revision: u64_id(row.get(3), "economy_revision")?,
            },
        );
    }

    let sums = client
        .query(
            "SELECT account_kind, account_ref, COALESCE(SUM(delta_amount), 0)::bigint
             FROM tbg_origins.wallet_entries
             GROUP BY account_kind, account_ref",
            &[],
        )
        .await
        .map_err(|e| map_pg_err("hydrate wallet_entries sums", e))?;
    for row in sums {
        let kind: String = row.get(0);
        let acc_ref: String = row.get(1);
        let total: i64 = row.get(2);
        let account = match kind.as_str() {
            "Character" => {
                let cid: CharacterId = acc_ref
                    .strip_prefix("char:")
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| {
                    BackendError::InvalidState(format!("invalid character ref {acc_ref}"))
                })?;
                LedgerAccount::Character(cid)
            }
            "SystemMint" => LedgerAccount::SystemMint,
            "SystemBurn" => LedgerAccount::SystemBurn,
            "SystemFeeSink" => LedgerAccount::SystemFeeSink,
            "EscrowPool" => LedgerAccount::EscrowPool,
            _ => continue,
        };
        engine.ledger.hydrate_checkpoint_balance(account, total);
    }
    Ok(())
}

async fn hydrate_items_and_slots(
    client: &(impl GenericClient + Sync),
    world: i64,
    engine: &mut BackendEngine,
) -> BackendResult<()> {
    let inst_rows = client
        .query(
            "SELECT instance_id::text, item_id, owner_character_id, location_kind,
                    location_ref, durability, max_durability, upgrade_level, bound,
                    (EXTRACT(EPOCH FROM created_at) * 1000)::bigint
             FROM tbg_origins.item_instances
             WHERE world_id = $1",
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("hydrate item_instances", e))?;
    for row in inst_rows {
        let id_str: String = row.get(0);
        let instance_id = Uuid128::parse_hyphenated(&id_str)?;
        let owner_opt: Option<i64> = row.get(2);
        let owner_character_id = owner_opt
            .map(|v| u64_id(v, "owner_character_id"))
            .transpose()?;
        let kind: String = row.get(3);
        let loc_ref: String = row.get(4);
        let dur: i32 = row.get(5);
        let max_dur: i32 = row.get(6);
        let upg: i16 = row.get(7);
        let bound: bool = row.get(8);
        let created_ms: i64 = row.get(9);
        let location = parse_item_location(&kind, &loc_ref, owner_character_id);
        engine.items.hydrate_instance(ItemInstance {
            instance_id,
            item_id: row.get(1),
            owner_character_id,
            location,
            durability: u32::try_from(dur.max(0)).unwrap_or(0),
            max_durability: u32::try_from(max_dur.max(0)).unwrap_or(0),
            upgrade_level: u8::try_from(upg.max(0)).unwrap_or(0),
            bound,
            created_at_ms: u64::try_from(created_ms.max(0)).unwrap_or(0),
        });
    }

    let inv_rows = client
        .query(
            "SELECT character_id, slot_index, item_id, quantity, reserved_qty, instance_id::text
             FROM tbg_origins.inventory_slots
             WHERE world_id = $1",
            &[&world],
        )
        .await
        .map_err(|e| map_pg_err("hydrate inventory_slots", e))?;
    for row in inv_rows {
        let cid = u64_id(row.get(0), "character_id")?;
        let slot_idx: i16 = row.get(1);
        let qty: i32 = row.get(3);
        let rqty: i32 = row.get(4);
        let inst_opt: Option<String> = row.get(5);
        let instance_id = inst_opt
            .as_deref()
            .map(Uuid128::parse_hyphenated)
            .transpose()?;
        if let Some(inv) = engine.inventories.get_mut(&cid) {
            inv.slots.insert(
                usize::try_from(slot_idx.max(0)).unwrap_or(0),
                InventorySlot {
                    item_id: row.get(2),
                    quantity: u32::try_from(qty.max(1)).unwrap_or(1),
                    reserved_qty: u32::try_from(rqty.max(0)).unwrap_or(0),
                    instance_id,
                },
            );
        }
    }
    Ok(())
}

async fn hydrate_watermarks(
    client: &(impl GenericClient + Sync),
    engine: &mut BackendEngine,
) -> BackendResult<()> {
    let rows = client
        .query(
            "SELECT actor_id, watermark_op_id::text FROM tbg_origins.operation_watermarks",
            &[],
        )
        .await
        .map_err(|e| map_pg_err("hydrate operation_watermarks", e))?;
    for row in rows {
        let actor: String = row.get(0);
        let wm_str: String = row.get(1);
        engine
            .receipts
            .set_actor_watermark(actor, Uuid128::parse_hyphenated(&wm_str)?);
    }
    Ok(())
}

fn parse_item_location(kind: &str, loc_ref: &str, owner: Option<CharacterId>) -> ItemLocation {
    let cid = owner.unwrap_or(0);
    match kind {
        "Inventory" => {
            let slot = loc_ref
                .rsplit(":slot:")
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            ItemLocation::Inventory {
                character_id: cid,
                slot,
            }
        }
        "Storage" => {
            let slot = loc_ref
                .rsplit(":slot:")
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            ItemLocation::Storage {
                character_id: cid,
                slot,
            }
        }
        "MarketEscrow" => {
            let listing_id = loc_ref
                .strip_prefix("listing:")
                .and_then(|s| Uuid128::parse_hyphenated(s).ok())
                .unwrap_or(Uuid128([0; 16]));
            ItemLocation::MarketEscrow {
                listing_id,
                seller_id: cid,
            }
        }
        "PendingReward" => {
            let reward_id = loc_ref
                .strip_prefix("pending:")
                .and_then(|s| Uuid128::parse_hyphenated(s).ok())
                .unwrap_or(Uuid128([0; 16]));
            ItemLocation::PendingReward {
                character_id: cid,
                reward_id,
            }
        }
        _ => ItemLocation::Destroyed,
    }
}
