//! Loopback Admin live content publish and rollback HTTP handlers (`BE021`, `BE25` F6).

use std::path::PathBuf;

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::Deserialize;

use crate::accounts::AccountRole;
use crate::content::BackendCatalog;
use crate::ids::OperationId;
use crate::pg_store::begin_guarded_tx;
use crate::pg_store::fencing::append_admin_audit;

use super::AdminHttpState;
use super::health_routes::{json_error, now_ms, respond, validate_reason};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContentPublishRequest {
    content_dir: String,
    assets_registry: String,
    reason: String,
    operation_id: OperationId,
}

pub(crate) async fn admin_content_publish(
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
    let Ok(req) = serde_json::from_slice::<ContentPublishRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "invalid json");
    };
    let reason = match validate_reason(&req.reason) {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    let catalog = match BackendCatalog::load_from_dir(&PathBuf::from(&req.content_dir)) {
        Ok(c) => c,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let assets_raw = match std::fs::read_to_string(&req.assets_registry) {
        Ok(s) => s,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &format!("read assets: {e}")),
    };
    if let Err(e) = catalog.validate_against_asset_registry(&assets_raw) {
        return json_error(StatusCode::BAD_REQUEST, &e.to_string());
    }
    let (prev_rev, new_rev) = {
        let mut guard = match state.engine() {
            Ok(g) => g,
            Err(resp) => return resp,
        };
        let prev = guard.catalog().revision;
        let rev = match guard.admin_publish_content(
            &operator.actor_id,
            operator.role,
            catalog,
            reason,
            req.operation_id,
            now_ms(),
        ) {
            Ok(rev) => rev,
            Err(e) => return respond::<()>(Err(e)),
        };
        (prev, rev)
    };
    if let Some(store) = &state.pg_store {
        let res = async {
            let mut conn = store.acquire().await?;
            let tx = begin_guarded_tx(conn.client_mut()).await?;
            let audit_id = append_admin_audit(
                &tx,
                &operator.actor_id,
                operator.role,
                "content_publish",
                &format!("revision:{new_rev}"),
                reason,
                req.operation_id,
                &serde_json::json!({ "revision": prev_rev }).to_string(),
                &serde_json::json!({ "revision": new_rev }).to_string(),
            )
            .await?;
            tx.commit()
                .await
                .map_err(|e| crate::pg_store::map_pg_err("commit content_publish audit", e))?;
            Ok(serde_json::json!({ "audit_id": audit_id, "active_revision": new_rev }))
        }
        .await;
        return respond(res);
    }
    respond(Ok(serde_json::json!({ "active_revision": new_rev })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContentRollbackRequest {
    target_revision: u32,
    reason: String,
    operation_id: OperationId,
}

pub(crate) async fn admin_content_rollback(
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
    let Ok(req) = serde_json::from_slice::<ContentRollbackRequest>(&body) else {
        return json_error(StatusCode::BAD_REQUEST, "invalid json");
    };
    let reason = match validate_reason(&req.reason) {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    let prev_rev = {
        let mut guard = match state.engine() {
            Ok(g) => g,
            Err(resp) => return resp,
        };
        let prev = guard.catalog().revision;
        if let Err(e) = guard.admin_rollback_content(
            &operator.actor_id,
            operator.role,
            req.target_revision,
            reason,
            req.operation_id,
            now_ms(),
        ) {
            return respond::<()>(Err(e));
        }
        prev
    };
    if let Some(store) = &state.pg_store {
        let res = async {
            let mut conn = store.acquire().await?;
            let tx = begin_guarded_tx(conn.client_mut()).await?;
            let audit_id = append_admin_audit(
                &tx,
                &operator.actor_id,
                operator.role,
                "content_rollback",
                &format!("revision:{}", req.target_revision),
                reason,
                req.operation_id,
                &serde_json::json!({ "revision": prev_rev }).to_string(),
                &serde_json::json!({ "revision": req.target_revision }).to_string(),
            )
            .await?;
            tx.commit()
                .await
                .map_err(|e| crate::pg_store::map_pg_err("commit content_rollback audit", e))?;
            Ok(serde_json::json!({ "audit_id": audit_id, "active_revision": req.target_revision }))
        }
        .await;
        return respond(res);
    }
    respond(Ok(
        serde_json::json!({ "active_revision": req.target_revision }),
    ))
}
