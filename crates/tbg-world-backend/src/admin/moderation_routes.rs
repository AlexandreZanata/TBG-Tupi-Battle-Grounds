//! Loopback Admin moderation and currency-grant HTTP handlers (`BE014`, `BE25` F6).

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::Deserialize;

use crate::accounts::AccountRole;
use crate::ids::{AccountId, CharacterId, OperationId};
use crate::ledger::WalletBalance;
use crate::pg_store::accounts::{set_account_suspension, upsert_account_mute};
use crate::pg_store::begin_guarded_tx;
use crate::pg_store::fencing::append_admin_audit;
use crate::pg_store::receipts::{
    DurableReceiptCheck, check_durable_receipt, enqueue_durable_outbox, record_durable_receipt,
};
use crate::pg_store::wallet::credit_from_mint_tx;
use crate::transactions::fingerprint_payload;

use super::AdminHttpState;
use super::health_routes::{json_error, now_ms, respond, validate_reason};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SuspendRequest {
    account_id: AccountId,
    suspended: bool,
    reason: String,
    operation_id: OperationId,
}

pub(crate) async fn admin_suspend(
    State(state): State<AdminHttpState>,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, String) {
    let Some(operator) = state.operator(&headers) else {
        return json_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let Ok(req) = serde_json::from_slice::<SuspendRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "invalid json");
    };
    let reason = match validate_reason(&req.reason) {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if let Some(store) = &state.pg_store {
        let res = async {
            let mut conn = store.acquire().await?;
            let tx = begin_guarded_tx(conn.client_mut()).await?;
            let fp =
                fingerprint_payload("admin_suspend", &(req.account_id, req.suspended, reason))?;
            if let DurableReceiptCheck::Replay(json) =
                check_durable_receipt(&tx, &operator.actor_id, req.operation_id, fp, now_ms())
                    .await?
            {
                let audit_id: u64 = serde_json::from_str(&json).unwrap_or(0);
                tx.commit()
                    .await
                    .map_err(|e| crate::pg_store::map_pg_err("commit replay", e))?;
                return Ok(serde_json::json!({ "audit_id": audit_id, "replayed": true }));
            }
            set_account_suspension(
                &tx,
                req.account_id,
                req.suspended,
                req.suspended.then_some(reason),
            )
            .await?;
            let audit_id = append_admin_audit(
                &tx,
                &operator.actor_id,
                operator.role,
                "set_account_suspension",
                &format!("account:{}", req.account_id),
                reason,
                req.operation_id,
                "{}",
                &serde_json::json!({ "suspended": req.suspended }).to_string(),
            )
            .await?;
            record_durable_receipt(
                &tx,
                req.operation_id,
                &operator.actor_id,
                "admin_suspend",
                fp,
                &audit_id,
            )
            .await?;
            enqueue_durable_outbox(
                &tx,
                req.operation_id,
                "admin_suspend",
                &serde_json::json!({ "account_id": req.account_id, "suspended": req.suspended }),
            )
            .await?;
            tx.commit()
                .await
                .map_err(|e| crate::pg_store::map_pg_err("commit admin_suspend", e))?;
            Ok(serde_json::json!({ "audit_id": audit_id, "suspended": req.suspended }))
        }
        .await;
        if res.is_ok()
            && let Ok(mut eng) = state.engine()
        {
            let _ = eng.accounts.set_suspension(
                req.account_id,
                req.suspended,
                req.suspended.then(|| reason.to_string()),
                now_ms(),
            );
        }
        return respond(res);
    }
    let mut guard = match state.engine() {
        Ok(guard) => guard,
        Err(resp) => return resp,
    };
    respond(guard.admin_set_account_suspension(
        &operator.actor_id,
        operator.role,
        req.account_id,
        req.suspended,
        reason,
        req.operation_id,
        now_ms(),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MuteRequest {
    account_id: AccountId,
    duration_ms: u64,
    reason: String,
    operation_id: OperationId,
}

pub(crate) async fn admin_mute(
    State(state): State<AdminHttpState>,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, String) {
    let Some(operator) = state.operator(&headers) else {
        return json_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let Ok(req) = serde_json::from_slice::<MuteRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "invalid json");
    };
    if req.duration_ms == 0 {
        return json_error(StatusCode::BAD_REQUEST, "duration_ms must be > 0");
    }
    let reason = match validate_reason(&req.reason) {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    let ts = now_ms();
    let muted_until = ts.saturating_add(req.duration_ms);
    if let Some(store) = &state.pg_store {
        let res = async {
            let mut conn = store.acquire().await?;
            let tx = begin_guarded_tx(conn.client_mut()).await?;
            let fp = fingerprint_payload("admin_mute", &(req.account_id, req.duration_ms, reason))?;
            if let DurableReceiptCheck::Replay(json) =
                check_durable_receipt(&tx, &operator.actor_id, req.operation_id, fp, ts).await?
            {
                let audit_id: u64 = serde_json::from_str(&json).unwrap_or(0);
                tx.commit()
                    .await
                    .map_err(|e| crate::pg_store::map_pg_err("commit replay", e))?;
                return Ok(serde_json::json!({ "audit_id": audit_id, "replayed": true }));
            }
            upsert_account_mute(&tx, req.account_id, req.duration_ms, reason).await?;
            let audit_id = append_admin_audit(
                &tx,
                &operator.actor_id,
                operator.role,
                "mute_account",
                &format!("account:{}", req.account_id),
                reason,
                req.operation_id,
                "{}",
                &serde_json::json!({ "duration_ms": req.duration_ms }).to_string(),
            )
            .await?;
            record_durable_receipt(
                &tx,
                req.operation_id,
                &operator.actor_id,
                "admin_mute",
                fp,
                &audit_id,
            )
            .await?;
            tx.commit()
                .await
                .map_err(|e| crate::pg_store::map_pg_err("commit admin_mute", e))?;
            Ok(serde_json::json!({ "audit_id": audit_id, "muted_until_ms": muted_until }))
        }
        .await;
        if res.is_ok()
            && let Ok(mut eng) = state.engine()
        {
            eng.social.mute_account(req.account_id, muted_until);
        }
        return respond(res);
    }
    let mut guard = match state.engine() {
        Ok(guard) => guard,
        Err(resp) => return resp,
    };
    respond(guard.admin_mute_account(
        &operator.actor_id,
        operator.role,
        req.account_id,
        muted_until,
        reason,
        req.operation_id,
        ts,
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GrantTokensRequest {
    character_id: CharacterId,
    amount: i64,
    reason: String,
    operation_id: OperationId,
}

pub(crate) async fn admin_grant_tokens(
    State(state): State<AdminHttpState>,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, String) {
    let Some(operator) = state.operator(&headers) else {
        return json_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if operator.role != AccountRole::Admin {
        return json_error(StatusCode::FORBIDDEN, "Admin role required");
    }
    let Ok(req) = serde_json::from_slice::<GrantTokensRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "invalid json");
    };
    let reason = match validate_reason(&req.reason) {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if let Some(store) = &state.pg_store {
        let res = async {
            let mut conn = store.acquire().await?;
            let tx = begin_guarded_tx(conn.client_mut()).await?;
            let new_bal = credit_from_mint_tx(
                &tx,
                store.world_id(),
                req.character_id,
                req.amount,
                "admin_grant",
                &operator.actor_id,
                req.operation_id,
                now_ms(),
            )
            .await?;
            let audit_id = append_admin_audit(
                &tx,
                &operator.actor_id,
                operator.role,
                "grant_tokens",
                &format!("char:{}", req.character_id),
                reason,
                req.operation_id,
                "{}",
                &serde_json::json!({ "amount": req.amount, "available": new_bal }).to_string(),
            )
            .await?;
            tx.commit()
                .await
                .map_err(|e| crate::pg_store::map_pg_err("commit admin_grant_tokens", e))?;
            Ok((audit_id, new_bal))
        }
        .await;
        if let Ok((_, new_bal)) = &res
            && let Ok(mut eng) = state.engine()
        {
            let cur = eng.ledger.balance(req.character_id);
            eng.ledger.hydrate_wallet(
                req.character_id,
                WalletBalance {
                    available: *new_bal,
                    reserved: cur.reserved,
                    economy_revision: cur.economy_revision + 1,
                },
            );
        }
        return respond(res.map(|(audit_id, available)| {
            serde_json::json!({ "audit_id": audit_id, "available": available })
        }));
    }
    let mut guard = match state.engine() {
        Ok(guard) => guard,
        Err(resp) => return resp,
    };
    respond(guard.admin_grant_tokens(
        &operator.actor_id,
        operator.role,
        req.character_id,
        req.amount,
        reason,
        req.operation_id,
        now_ms(),
    ))
}
