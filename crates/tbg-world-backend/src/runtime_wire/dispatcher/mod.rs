//! Authoritative command dispatcher: `DomainEnvelope` -> `Argon2Pool` / `authorize_character_command` -> PostgreSQL + `BackendEngine` (`BE24` §2, `BE25` F5).

mod auth_handlers;
mod character_cmds;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use crate::accounts::Argon2Params;
use crate::auth_pool::Argon2Pool;
use crate::engine::BackendEngine;
use crate::error::{BackendError, BackendResult};
use crate::ids::{
    AccountId, CharacterId, OperationId, OwnerGeneration, SessionGeneration, TimestampMs,
    sha256_bytes,
};
use crate::pg_store::accounts::authenticate_session;
use crate::pg_store::fencing::assert_region_owner;
use crate::pg_store::{PgBackendStore, begin_guarded_tx};
use crate::protocol::{DomainCommand, DomainEnvelope, DomainReply, decode_envelope};
use crate::rolling_deploy::WorkerSlot;

use super::{WorkerDomainReply, WorkerRuntimeMetrics, now_unix_ms};

/// Context shared by every concurrent command handler on one worker process.
#[derive(Clone)]
pub struct DispatchContext {
    pub slot: WorkerSlot,
    pub store: PgBackendStore,
    pub engine: Arc<Mutex<BackendEngine>>,
    pub argon2: Argon2Pool,
    pub runtime_metrics: Arc<WorkerRuntimeMetrics>,
}

/// Dispatches one raw `DomainEnvelope` payload received over UDS from Gateway.
///
/// Guarantees:
/// - Argon2id runs strictly off-lock via `Argon2Pool` (never holding engine mutex or SQL tx).
/// - SQL commits before updating engine memory and before returning `DomainReply`.
/// - Region-fenced commands verify `region_ownership` (`FOR SHARE`) in PostgreSQL.
/// - All errors are sanitized via `DomainReply::from_error` (zero secret/SQL leakage).
#[allow(clippy::too_many_arguments)]
pub async fn dispatch_uds_domain(
    ctx: &DispatchContext,
    region_id: &str,
    owner_generation: OwnerGeneration,
    access_token: Option<&str>,
    active_character_id: Option<CharacterId>,
    client_ip: &str,
    payload: &[u8],
) -> WorkerDomainReply {
    let now_ms = now_unix_ms();
    let envelope = match decode_envelope(payload) {
        Ok(env) => env,
        Err(err) => {
            return make_error_reply(
                region_id,
                ctx.slot,
                owner_generation,
                OperationId::default(),
                &err,
            );
        }
    };
    let op_id = envelope.operation_id;

    match dispatch_inner(
        ctx,
        region_id,
        owner_generation,
        access_token,
        active_character_id,
        client_ip,
        envelope,
        now_ms,
    )
    .await
    {
        Ok(outcome) => WorkerDomainReply {
            region_id: region_id.to_string(),
            worker_slot: ctx.slot,
            owner_generation,
            reply: outcome.reply,
            bound_account_id: outcome.bound_account_id,
            bound_session_generation: outcome.bound_session_generation,
            bound_access_token: outcome.bound_access_token,
            bound_character_id: outcome.bound_character_id,
            bound_region_id: outcome.bound_region_id,
            supersede_disconnect: false,
        },
        Err(err) => {
            if matches!(err, BackendError::DatabaseUnavailable(_)) {
                tracing::error!(error = %err, "durable command failed on PostgreSQL");
            }
            make_error_reply(region_id, ctx.slot, owner_generation, op_id, &err)
        }
    }
}

pub(super) struct DispatchOutcome {
    pub(super) reply: DomainReply,
    pub(super) bound_account_id: Option<AccountId>,
    pub(super) bound_session_generation: Option<SessionGeneration>,
    pub(super) bound_access_token: Option<String>,
    pub(super) bound_character_id: Option<CharacterId>,
    pub(super) bound_region_id: Option<String>,
}

impl DispatchOutcome {
    pub(super) fn ok<T: serde::Serialize>(op_id: OperationId, payload: &T) -> Self {
        Self {
            reply: DomainReply::ok(op_id, payload),
            bound_account_id: None,
            bound_session_generation: None,
            bound_access_token: None,
            bound_character_id: None,
            bound_region_id: None,
        }
    }
}

fn make_error_reply(
    region_id: &str,
    slot: WorkerSlot,
    owner_generation: OwnerGeneration,
    op_id: OperationId,
    err: &BackendError,
) -> WorkerDomainReply {
    WorkerDomainReply {
        region_id: region_id.to_string(),
        worker_slot: slot,
        owner_generation,
        reply: DomainReply::from_error(op_id, err),
        bound_account_id: None,
        bound_session_generation: None,
        bound_access_token: None,
        bound_character_id: None,
        bound_region_id: None,
        supersede_disconnect: matches!(err, BackendError::SessionSuperseded { .. }),
    }
}

#[allow(clippy::too_many_arguments)]
async fn dispatch_inner(
    ctx: &DispatchContext,
    region_id: &str,
    owner_generation: OwnerGeneration,
    access_token: Option<&str>,
    active_character_id: Option<CharacterId>,
    client_ip: &str,
    envelope: DomainEnvelope,
    now_ms: TimestampMs,
) -> BackendResult<DispatchOutcome> {
    let op_id = envelope.operation_id;
    match envelope.command {
        DomainCommand::RegisterAccount {
            username,
            email,
            password,
        } => {
            auth_handlers::handle_register(ctx, op_id, username, email, password, client_ip, now_ms)
                .await
        }
        DomainCommand::Login { username, password } => {
            auth_handlers::handle_login(ctx, op_id, username, password).await
        }
        DomainCommand::RefreshSession { refresh_token } => {
            auth_handlers::handle_refresh_session(ctx, op_id, refresh_token).await
        }
        DomainCommand::StartPasswordRecovery { username } => {
            auth_handlers::handle_start_recovery(ctx, op_id, username).await
        }
        DomainCommand::CompletePasswordRecovery {
            recovery_token,
            new_password,
        } => {
            auth_handlers::handle_complete_recovery(ctx, op_id, recovery_token, new_password).await
        }
        other => {
            let raw_tok = access_token
                .ok_or_else(|| BackendError::Unauthorized("missing session token".into()))?;
            let tok_hash = sha256_bytes(raw_tok.as_bytes());
            let auth = {
                let conn = ctx.store.acquire().await?;
                authenticate_session(conn.client(), tok_hash, Some(envelope.session_generation))
                    .await?
            };
            dispatch_authenticated(
                ctx,
                region_id,
                owner_generation,
                auth.account_id,
                active_character_id.or(auth.active_character_id),
                op_id,
                other,
                now_ms,
            )
            .await
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn dispatch_authenticated(
    ctx: &DispatchContext,
    region_id: &str,
    owner_generation: OwnerGeneration,
    account_id: AccountId,
    active_character_id: Option<CharacterId>,
    op_id: OperationId,
    command: DomainCommand,
    now_ms: TimestampMs,
) -> BackendResult<DispatchOutcome> {
    match command {
        DomainCommand::Logout => Ok(DispatchOutcome::ok(
            op_id,
            &serde_json::json!({ "logged_out": true }),
        )),
        DomainCommand::CreateCharacter { display_name } => {
            auth_handlers::handle_create_character(
                ctx,
                region_id,
                owner_generation,
                account_id,
                display_name,
                op_id,
                now_ms,
            )
            .await
        }
        DomainCommand::SelectCharacter { character_id } => {
            auth_handlers::handle_select_character(ctx, account_id, character_id, op_id).await
        }
        DomainCommand::ClaimPreviewCharacter { dev_credential } => {
            auth_handlers::handle_claim_preview(ctx, account_id, dev_credential, op_id, now_ms)
                .await
        }
        cmd => {
            let cid = active_character_id
                .ok_or_else(|| BackendError::InvalidState("no active character selected".into()))?;
            let worker_id = ctx.slot.worker_id();
            {
                let mut conn = ctx.store.acquire().await?;
                let tx = begin_guarded_tx(conn.client_mut()).await?;
                assert_region_owner(
                    &tx,
                    ctx.store.world_id(),
                    region_id,
                    worker_id,
                    owner_generation,
                )
                .await?;
                tx.commit()
                    .await
                    .map_err(|e| crate::pg_store::map_pg_err("commit fence check", e))?;
            }
            let mut eng = lock_engine(&ctx.engine)?;
            let payload = character_cmds::dispatch_engine_character_cmd(
                &mut eng, account_id, cid, op_id, cmd, now_ms,
            )?;
            Ok(DispatchOutcome::ok(op_id, &payload))
        }
    }
}

pub(super) fn lock_engine(
    engine: &Arc<Mutex<BackendEngine>>,
) -> BackendResult<MutexGuard<'_, BackendEngine>> {
    engine
        .lock()
        .map_err(|_| BackendError::DatabaseUnavailable("engine lock poisoned".into()))
}

pub(super) async fn run_argon2_hash(
    ctx: &DispatchContext,
    params: Argon2Params,
    password: String,
) -> BackendResult<String> {
    let t0 = Instant::now();
    ctx.runtime_metrics
        .argon2_active_jobs
        .fetch_add(1, Ordering::Relaxed);
    let res = ctx.argon2.hash_password(params, password).await;
    ctx.runtime_metrics
        .argon2_active_jobs
        .fetch_sub(1, Ordering::Relaxed);
    ctx.runtime_metrics
        .record_argon2_wait(t0.elapsed().as_micros() as u64)
        .await;
    res
}

pub(super) async fn run_argon2_verify(
    ctx: &DispatchContext,
    params: Argon2Params,
    password: String,
    stored_hash: Option<String>,
) -> BackendResult<bool> {
    let t0 = Instant::now();
    ctx.runtime_metrics
        .argon2_active_jobs
        .fetch_add(1, Ordering::Relaxed);
    let res = ctx
        .argon2
        .verify_password(params, password, stored_hash)
        .await;
    ctx.runtime_metrics
        .argon2_active_jobs
        .fetch_sub(1, Ordering::Relaxed);
    ctx.runtime_metrics
        .record_argon2_wait(t0.elapsed().as_micros() as u64)
        .await;
    res
}
