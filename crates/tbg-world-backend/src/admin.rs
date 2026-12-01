//! Restricted loopback Admin HTTP API, mandatory audit logging, and operational controls (`BE019`).

use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use crate::accounts::AccountRole;
use crate::engine::BackendEngine;
use crate::ids::{AccountId, CharacterId, OperationId, TimestampMs, sha256_bytes};

/// Immutable audit log entry (`tbg_origins.admin_audit_logs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminAuditLogEntry {
    pub audit_id: u64,
    pub actor_id: String,
    pub actor_role: AccountRole,
    pub action: String,
    pub target_ref: String,
    pub reason: String,
    pub operation_id: OperationId,
    pub before_json: String,
    pub after_json: String,
    pub created_at_ms: TimestampMs,
}

/// Shared state for the loopback-only Admin & Observability Axum router.
#[derive(Clone)]
pub struct AdminHttpState {
    pub engine: Arc<Mutex<BackendEngine>>,
    pub admin_token_sha256: [u8; 32],
}

impl AdminHttpState {
    pub fn new(engine: Arc<Mutex<BackendEngine>>, admin_bearer_secret: &str) -> Self {
        Self {
            engine,
            admin_token_sha256: sha256_bytes(admin_bearer_secret.as_bytes()),
        }
    }

    fn verify_admin_header(&self, headers: &HeaderMap) -> bool {
        let Some(raw) = headers
            .get("x-tbg-admin-token")
            .and_then(|v| v.to_str().ok())
        else {
            return false;
        };
        let digest = sha256_bytes(raw.as_bytes());
        bool::from(digest.ct_eq(&self.admin_token_sha256))
    }
}

/// Builds the loopback HTTP router exposing `/health/live`, `/health/ready`, `/metrics`, and audited `/admin/*`.
pub fn build_admin_router(state: AdminHttpState) -> Router {
    Router::new()
        .route("/health/live", get(health_live))
        .route("/health/ready", get(health_ready))
        .route("/metrics", get(metrics_text))
        .route("/admin/audit", get(list_audit_logs))
        .route("/admin/suspend", post(admin_suspend))
        .route("/admin/grant-tokens", post(admin_grant_tokens))
        .with_state(state)
}

async fn health_live() -> (StatusCode, &'static str) {
    (StatusCode::OK, "{\"live\":true}\n")
}

async fn health_ready(State(state): State<AdminHttpState>) -> (StatusCode, String) {
    let guard = state.engine.lock().unwrap_or_else(|e| e.into_inner());
    let readiness = guard.metrics_snapshot().readiness();
    let code = if readiness.ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    let body = serde_json::to_string(&readiness).unwrap_or_else(|_| "{\"ready\":false}".into());
    (code, body)
}

async fn metrics_text(State(state): State<AdminHttpState>) -> (StatusCode, String) {
    let guard = state.engine.lock().unwrap_or_else(|e| e.into_inner());
    (StatusCode::OK, guard.metrics_snapshot().render_prometheus())
}

async fn list_audit_logs(
    State(state): State<AdminHttpState>,
    headers: HeaderMap,
) -> (StatusCode, String) {
    if !state.verify_admin_header(&headers) {
        return (
            StatusCode::UNAUTHORIZED,
            "{\"error\":\"unauthorized\"}".into(),
        );
    }
    let guard = state.engine.lock().unwrap_or_else(|e| e.into_inner());
    let body = serde_json::to_string(guard.admin_audit_logs()).unwrap_or_else(|_| "[]".into());
    (StatusCode::OK, body)
}

#[derive(Deserialize)]
struct SuspendRequest {
    actor_id: String,
    account_id: AccountId,
    suspended: bool,
    reason: String,
    operation_id: OperationId,
    now_ms: TimestampMs,
}

async fn admin_suspend(
    State(state): State<AdminHttpState>,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, String) {
    if !state.verify_admin_header(&headers) {
        return (
            StatusCode::UNAUTHORIZED,
            "{\"error\":\"unauthorized\"}".into(),
        );
    }
    if body.len() > 4_096 {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            "{\"error\":\"payload too large\"}".into(),
        );
    }
    let Ok(req) = serde_json::from_slice::<SuspendRequest>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            "{\"error\":\"invalid json\"}".into(),
        );
    };
    let mut guard = state.engine.lock().unwrap_or_else(|e| e.into_inner());
    match guard.admin_set_account_suspension(
        &req.actor_id,
        AccountRole::Admin,
        req.account_id,
        req.suspended,
        &req.reason,
        req.operation_id,
        req.now_ms,
    ) {
        Ok(entry) => (
            StatusCode::OK,
            serde_json::to_string(&entry).unwrap_or_else(|_| "{\"ok\":true}".into()),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, format!("{{\"error\":\"{e}\"}}")),
    }
}

#[derive(Deserialize)]
struct GrantTokensRequest {
    actor_id: String,
    character_id: CharacterId,
    amount: i64,
    reason: String,
    operation_id: OperationId,
    now_ms: TimestampMs,
}

async fn admin_grant_tokens(
    State(state): State<AdminHttpState>,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, String) {
    if !state.verify_admin_header(&headers) {
        return (
            StatusCode::UNAUTHORIZED,
            "{\"error\":\"unauthorized\"}".into(),
        );
    }
    if body.len() > 4_096 {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            "{\"error\":\"payload too large\"}".into(),
        );
    }
    let Ok(req) = serde_json::from_slice::<GrantTokensRequest>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            "{\"error\":\"invalid json\"}".into(),
        );
    };
    let mut guard = state.engine.lock().unwrap_or_else(|e| e.into_inner());
    match guard.admin_grant_tokens(
        &req.actor_id,
        AccountRole::Admin,
        req.character_id,
        req.amount,
        &req.reason,
        req.operation_id,
        req.now_ms,
    ) {
        Ok(receipt) => (
            StatusCode::OK,
            serde_json::to_string(&receipt).unwrap_or_else(|_| "{\"ok\":true}".into()),
        ),
        Err(e) => (StatusCode::BAD_REQUEST, format!("{{\"error\":\"{e}\"}}")),
    }
}
