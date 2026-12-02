//! Public auth, session lifecycle, and character binding command handlers (`BE24` §2, `BE25` F5).

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest as _, Sha256};

use crate::accounts::{Account, AccountRole, AccountStatus};
use crate::engine::BackendEngine;
use crate::equipment::EquipmentLoadout;
use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, CharacterId, OperationId, OwnerGeneration, TimestampMs, sha256_bytes};
use crate::inventory::CharacterInventory;
use crate::ledger::WalletBalance;
use crate::pg_store::accounts::{
    claim_preview_character_tx, consume_recovery_token, create_character_tx,
    create_session_with_takeover, find_account_by_username, insert_account, insert_recovery_token,
    rotate_refresh_session,
};
use crate::pg_store::fencing::assert_region_owner;
use crate::pg_store::{begin_guarded_tx, map_pg_err};
use crate::progression::{CharacterProfile, OwnedMount};
use crate::protocol::Secret;
use crate::storage::PersonalStorage;

use super::{DispatchContext, DispatchOutcome, lock_engine, run_argon2_hash, run_argon2_verify};

pub(super) async fn handle_register(
    ctx: &DispatchContext,
    op_id: OperationId,
    username: String,
    email: Option<String>,
    password: Secret,
    client_ip: &str,
    now_ms: TimestampMs,
) -> BackendResult<DispatchOutcome> {
    let prepared = {
        let mut eng = lock_engine(&ctx.engine)?;
        eng.accounts.prepare_register(
            &username,
            email.as_deref(),
            password.expose(),
            AccountRole::Player,
            client_ip,
            now_ms,
        )?
    };
    let hash =
        run_argon2_hash(ctx, prepared.argon2_params(), password.expose().to_string()).await?;
    let mut conn = ctx.store.acquire().await?;
    let tx = begin_guarded_tx(conn.client_mut()).await?;
    let pg_account_id = insert_account(&tx, &username, email.as_deref(), &hash).await?;
    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit register", e))?;

    let mut eng = lock_engine(&ctx.engine)?;
    eng.accounts.hydrate_account(Account {
        account_id: pg_account_id,
        username,
        email,
        password_hash: hash,
        role: AccountRole::Player,
        status: AccountStatus::Active,
        suspension_reason: None,
        session_generation: 0,
        character_ids: BTreeSet::new(),
        active_character_id: None,
        created_at_ms: now_ms,
    });
    Ok(DispatchOutcome::ok(
        op_id,
        &serde_json::json!({ "account_id": pg_account_id }),
    ))
}

pub(super) async fn handle_login(
    ctx: &DispatchContext,
    op_id: OperationId,
    username: String,
    password: Secret,
) -> BackendResult<DispatchOutcome> {
    let params = { lock_engine(&ctx.engine)?.accounts.config().argon2_params() };
    let pg_row = {
        let conn = ctx.store.acquire().await?;
        find_account_by_username(conn.client(), &username).await?
    };
    if let Some(acc) = &pg_row
        && acc.status == AccountStatus::Suspended
    {
        return Err(BackendError::AccountSuspended("account suspended".into()));
    }
    let stored_hash = pg_row.as_ref().map(|a| a.password_hash.clone());
    let valid = run_argon2_verify(ctx, params, password.expose().to_string(), stored_hash).await?;
    let Some(account) = pg_row.filter(|_| valid) else {
        return Err(BackendError::Unauthorized("invalid credentials".into()));
    };

    let access_tok = crate::ids::random_token_hex()?;
    let refresh_tok = crate::ids::random_token_hex()?;
    let ttl_ms = { lock_engine(&ctx.engine)?.accounts.config().session_ttl_ms };

    let mut conn = ctx.store.acquire().await?;
    let tx = begin_guarded_tx(conn.client_mut()).await?;
    let (session_id, generation) = create_session_with_takeover(
        &tx,
        account.account_id,
        sha256_bytes(access_tok.as_bytes()),
        sha256_bytes(refresh_tok.as_bytes()),
        ttl_ms,
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit login", e))?;

    let mut out = DispatchOutcome::ok(
        op_id,
        &serde_json::json!({
            "account_id": account.account_id,
            "session_id": session_id.to_hyphenated(),
            "session_generation": generation,
            "access_token": access_tok,
            "refresh_token": refresh_tok
        }),
    );
    out.bound_account_id = Some(account.account_id);
    out.bound_session_generation = Some(generation);
    out.bound_access_token = Some(access_tok);
    Ok(out)
}

pub(super) async fn handle_refresh_session(
    ctx: &DispatchContext,
    op_id: OperationId,
    refresh_token: Secret,
) -> BackendResult<DispatchOutcome> {
    let (ttl_ms, max_chain_ms) = {
        let eng = lock_engine(&ctx.engine)?;
        (
            eng.accounts.config().session_ttl_ms,
            eng.accounts.config().refresh_ttl_ms,
        )
    };
    let new_access = crate::ids::random_token_hex()?;
    let new_refresh = crate::ids::random_token_hex()?;
    let mut conn = ctx.store.acquire().await?;
    let tx = begin_guarded_tx(conn.client_mut()).await?;
    let (account_id, sid, generation) = rotate_refresh_session(
        &tx,
        sha256_bytes(refresh_token.expose().as_bytes()),
        sha256_bytes(new_access.as_bytes()),
        sha256_bytes(new_refresh.as_bytes()),
        ttl_ms,
        max_chain_ms,
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit refresh", e))?;

    let mut out = DispatchOutcome::ok(
        op_id,
        &serde_json::json!({
            "account_id": account_id,
            "session_id": sid.to_hyphenated(),
            "session_generation": generation,
            "access_token": new_access,
            "refresh_token": new_refresh
        }),
    );
    out.bound_account_id = Some(account_id);
    out.bound_session_generation = Some(generation);
    out.bound_access_token = Some(new_access);
    Ok(out)
}

pub(super) async fn handle_start_recovery(
    ctx: &DispatchContext,
    op_id: OperationId,
    username: String,
) -> BackendResult<DispatchOutcome> {
    let ttl_ms = { lock_engine(&ctx.engine)?.accounts.config().recovery_ttl_ms };
    let mut conn = ctx.store.acquire().await?;
    if let Some(acc) = find_account_by_username(conn.client(), &username).await? {
        let raw_tok = crate::ids::random_token_hex()?;
        let tx = begin_guarded_tx(conn.client_mut()).await?;
        insert_recovery_token(
            &tx,
            acc.account_id,
            sha256_bytes(raw_tok.as_bytes()),
            ttl_ms,
        )
        .await?;
        tx.commit()
            .await
            .map_err(|e| map_pg_err("commit recovery start", e))?;
    }
    Ok(DispatchOutcome::ok(
        op_id,
        &serde_json::json!({ "accepted": true }),
    ))
}

pub(super) async fn handle_complete_recovery(
    ctx: &DispatchContext,
    op_id: OperationId,
    recovery_token: Secret,
    new_password: Secret,
) -> BackendResult<DispatchOutcome> {
    let params = { lock_engine(&ctx.engine)?.accounts.config().argon2_params() };
    let new_hash = run_argon2_hash(ctx, params, new_password.expose().to_string()).await?;
    let mut conn = ctx.store.acquire().await?;
    let tx = begin_guarded_tx(conn.client_mut()).await?;
    let account_id = consume_recovery_token(
        &tx,
        sha256_bytes(recovery_token.expose().as_bytes()),
        &new_hash,
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit recovery complete", e))?;
    Ok(DispatchOutcome::ok(
        op_id,
        &serde_json::json!({ "account_id": account_id, "recovered": true }),
    ))
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn handle_create_character(
    ctx: &DispatchContext,
    region_id: &str,
    owner_generation: OwnerGeneration,
    account_id: AccountId,
    display_name: String,
    op_id: OperationId,
    now_ms: TimestampMs,
) -> BackendResult<DispatchOutcome> {
    let starter_mount = {
        let eng = lock_engine(&ctx.engine)?;
        eng.catalog()
            .progression
            .mounts
            .first()
            .map_or_else(|| "raptor_forest".to_string(), |m| m.species_id.clone())
    };
    let mut conn = ctx.store.acquire().await?;
    let tx = begin_guarded_tx(conn.client_mut()).await?;
    assert_region_owner(
        &tx,
        ctx.store.world_id(),
        region_id,
        ctx.slot.worker_id(),
        owner_generation,
    )
    .await?;
    let cid = create_character_tx(
        &tx,
        ctx.store.world_id(),
        account_id,
        &display_name,
        region_id,
        "starter-mount",
        &starter_mount,
        op_id,
        now_ms,
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit create_char", e))?;

    {
        let mut eng = lock_engine(&ctx.engine)?;
        mirror_character_into_engine(
            &mut eng,
            account_id,
            cid,
            display_name,
            region_id,
            &starter_mount,
            0,
            0,
        );
    }

    let mut out = DispatchOutcome::ok(op_id, &serde_json::json!({ "character_id": cid }));
    out.bound_character_id = Some(cid);
    out.bound_region_id = Some(region_id.to_string());
    Ok(out)
}

pub(super) async fn handle_select_character(
    ctx: &DispatchContext,
    account_id: AccountId,
    character_id: CharacterId,
    op_id: OperationId,
) -> BackendResult<DispatchOutcome> {
    let conn = ctx.store.acquire().await?;
    let row = conn
        .client()
        .query_opt(
            "SELECT r.region_content_id
             FROM tbg_origins.account_characters ac
             JOIN tbg_origins.character_locations l
               ON l.world_id = ac.world_id AND l.character_id = ac.character_id
             JOIN tbg_origins.regions r
               ON r.world_id = l.world_id AND r.region_id = l.region_id
             WHERE ac.world_id = $1 AND ac.account_id = $2 AND ac.character_id = $3",
            &[
                &(ctx.store.world_id() as i64),
                &(account_id as i64),
                &(character_id as i64),
            ],
        )
        .await
        .map_err(|e| map_pg_err("select character", e))?
        .ok_or_else(|| BackendError::PermissionDenied("character not owned by account".into()))?;
    let char_region: String = row.get(0);
    let mut out = DispatchOutcome::ok(
        op_id,
        &serde_json::json!({ "character_id": character_id, "region_id": char_region }),
    );
    out.bound_character_id = Some(character_id);
    out.bound_region_id = Some(char_region);
    Ok(out)
}

pub(super) async fn handle_claim_preview(
    ctx: &DispatchContext,
    account_id: AccountId,
    dev_credential: Secret,
    op_id: OperationId,
    now_ms: TimestampMs,
) -> BackendResult<DispatchOutcome> {
    let raw_bytes = crate::ids::hex_decode(dev_credential.expose().trim())?;
    if raw_bytes.len() != 32 {
        return Err(BackendError::InvalidInput(
            "dev credential must be 64 hex chars".into(),
        ));
    }
    let mut h = Sha256::new();
    h.update(b"TBG-ORIGINS-DEV-CREDENTIAL\0\x01");
    h.update(&raw_bytes);
    let digest: [u8; 32] = h.finalize().into();

    let mut conn = ctx.store.acquire().await?;
    let tx = begin_guarded_tx(conn.client_mut()).await?;
    let cid = claim_preview_character_tx(
        &tx,
        ctx.store.world_id(),
        account_id,
        digest,
        "PreviewHero",
        "raptor_forest",
        op_id,
        now_ms,
    )
    .await?;
    let loc_row = tx
        .query_one(
            "SELECT r.region_content_id, p.xp, COALESCE(w.available, 0)
             FROM tbg_origins.character_locations l
             JOIN tbg_origins.regions r ON r.world_id = l.world_id AND r.region_id = l.region_id
             JOIN tbg_origins.character_progression p
               ON p.world_id = l.world_id AND p.character_id = l.character_id
             LEFT JOIN tbg_origins.wallet_accounts w
               ON w.world_id = l.world_id AND w.character_id = l.character_id AND w.currency_key = 'reward_token'
             WHERE l.world_id = $1 AND l.character_id = $2",
            &[&(ctx.store.world_id() as i64), &(cid as i64)],
        )
        .await
        .map_err(|e| map_pg_err("load claimed preview char", e))?;
    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit claim_preview", e))?;

    let region_id: String = loc_row.get(0);
    let xp_i64: i64 = loc_row.get(1);
    let available: i64 = loc_row.get(2);
    {
        let mut eng = lock_engine(&ctx.engine)?;
        mirror_character_into_engine(
            &mut eng,
            account_id,
            cid,
            "PreviewHero".to_string(),
            &region_id,
            "raptor_forest",
            u64::try_from(xp_i64.max(0)).unwrap_or(0),
            available,
        );
    }

    let mut out = DispatchOutcome::ok(op_id, &serde_json::json!({ "character_id": cid }));
    out.bound_character_id = Some(cid);
    out.bound_region_id = Some(region_id);
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn mirror_character_into_engine(
    eng: &mut BackendEngine,
    account_id: AccountId,
    cid: CharacterId,
    display_name: String,
    region_id: &str,
    starter_mount: &str,
    xp: u64,
    available_tokens: i64,
) {
    let catalog = eng.catalog().clone();
    let lvl = catalog.level_for_xp(xp);
    let mut mounts = BTreeMap::new();
    mounts.insert(
        "starter-mount".to_string(),
        OwnedMount {
            mount_id: "starter-mount".to_string(),
            species_id: starter_mount.to_string(),
            evolution_stage: 0,
            mount_xp: 0,
        },
    );
    eng.characters.insert(
        cid,
        CharacterProfile {
            world_id: eng.world_id,
            account_id,
            character_id: cid,
            display_name,
            region_id: region_id.to_string(),
            x_cm: 0,
            z_cm: 0,
            respawn_region_id: "capital".to_string(),
            xp,
            level: lvl.level,
            current_hp: lvl.base_hp,
            active_mount_id: "starter-mount".to_string(),
            mounts,
        },
    );
    eng.inventories
        .entry(cid)
        .or_insert_with(|| CharacterInventory::new(cid, &catalog));
    eng.storages
        .entry(cid)
        .or_insert_with(|| PersonalStorage::new(cid, &catalog));
    eng.equipment
        .entry(cid)
        .or_insert_with(|| EquipmentLoadout::new(cid));
    eng.ledger.hydrate_wallet(
        cid,
        WalletBalance {
            available: available_tokens,
            reserved: 0,
            economy_revision: 1,
        },
    );
    eng.advance_next_character_id(cid.saturating_add(1));
}
