//! Restricted loopback Admin HTTP API, mandatory audit logging, and operational controls (`BE019`).
//!
//! Each operator has their own bearer token; the server maps its hash to the
//! operator's actor id and role, so a request body never names who acts or
//! with which authority, and the server clock stamps every entry. The router
//! is not mounted by any binary yet: whoever mounts it must bind it to
//! loopback (SECURITY.md).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use crate::accounts::AccountRole;
use crate::engine::BackendEngine;
use crate::error::{BackendError, BackendResult};
use crate::ids::{AccountId, CharacterId, OperationId, TimestampMs, sha256_bytes};

/// Admin request bodies are small JSON objects.
const MAX_ADMIN_BODY_BYTES: usize = 4_096;
/// `/admin/audit` returns at most this many entries, newest first.
const MAX_AUDIT_PAGE: usize = 50;
/// Operator tokens must carry real entropy.
const MIN_OPERATOR_TOKEN_BYTES: usize = 32;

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

/// Who an operator token belongs to.
#[derive(Clone, Debug)]
struct Operator {
    actor_id: String,
    role: AccountRole,
}

/// Shared state for the loopback-only Admin & Observability Axum router.
#[derive(Clone)]
pub struct AdminHttpState {
    engine: Arc<Mutex<BackendEngine>>,
    operators: BTreeMap<[u8; 32], Operator>,
}

impl AdminHttpState {
    pub fn new(engine: Arc<Mutex<BackendEngine>>) -> Self {
        Self {
            engine,
            operators: BTreeMap::new(),
        }
    }

    /// Register one operator's token (stored only as its hash).
    pub fn with_operator(
        mut self,
        bearer_token: &str,
        actor_id: &str,
        role: AccountRole,
    ) -> BackendResult<Self> {
        if bearer_token.len() < MIN_OPERATOR_TOKEN_BYTES {
            return Err(BackendError::InvalidInput(
                "operator token must be at least 32 bytes".into(),
            ));
        }
        if role == AccountRole::Player || actor_id.trim().is_empty() {
            return Err(BackendError::InvalidInput(
                "operators are named Moderators or Admins".into(),
            ));
        }
        self.operators.insert(
            sha256_bytes(bearer_token.as_bytes()),
            Operator {
                actor_id: actor_id.to_owned(),
                role,
            },
        );
        Ok(self)
    }

    /// The operator a request's token belongs to, compared in constant time.
    fn operator(&self, headers: &HeaderMap) -> Option<Operator> {
        let raw = headers
            .get("x-tbg-admin-token")
            .and_then(|v| v.to_str().ok())?;
        let digest = sha256_bytes(raw.as_bytes());
        // Every registered hash is compared, so timing does not reveal which matched.
        let mut found = None;
        for (hash, operator) in &self.operators {
            if bool::from(digest.ct_eq(hash)) {
                found = Some(operator.clone());
            }
        }
        found
    }

    /// A poisoned engine (a panic mid-operation) is never used again: the
    /// API fails closed until the process restarts.
    fn engine(&self) -> Result<MutexGuard<'_, BackendEngine>, (StatusCode, String)> {
        self.engine
            .lock()
            .map_err(|_| error(StatusCode::SERVICE_UNAVAILABLE, "engine unavailable"))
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
        // Bodies are refused before they are buffered past the limit.
        .layer(DefaultBodyLimit::max(MAX_ADMIN_BODY_BYTES))
        .with_state(state)
}

fn error(code: StatusCode, message: &str) -> (StatusCode, String) {
    let body = serde_json::json!({ "error": message }).to_string();
    (code, body)
}

fn now_ms() -> TimestampMs {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

fn respond<T: Serialize>(result: BackendResult<T>) -> (StatusCode, String) {
    match result {
        Ok(value) => match serde_json::to_string(&value) {
            Ok(body) => (StatusCode::OK, body),
            Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "encode failure"),
        },
        Err(e) => error(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

async fn health_live() -> (StatusCode, &'static str) {
    (StatusCode::OK, "{\"live\":true}\n")
}

async fn health_ready(State(state): State<AdminHttpState>) -> (StatusCode, String) {
    let guard = match state.engine() {
        Ok(guard) => guard,
        Err(response) => return response,
    };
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
    match state.engine() {
        Ok(guard) => (
            StatusCode::OK,
            guard.metrics_snapshot_at(now_ms()).render_prometheus(),
        ),
        Err(response) => response,
    }
}

async fn list_audit_logs(
    State(state): State<AdminHttpState>,
    headers: HeaderMap,
) -> (StatusCode, String) {
    if state.operator(&headers).is_none() {
        return error(StatusCode::UNAUTHORIZED, "unauthorized");
    }
    let guard = match state.engine() {
        Ok(guard) => guard,
        Err(response) => return response,
    };
    let page: Vec<&AdminAuditLogEntry> = guard
        .admin_audit_logs()
        .iter()
        .rev()
        .take(MAX_AUDIT_PAGE)
        .collect();
    respond(Ok(page))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SuspendRequest {
    account_id: AccountId,
    suspended: bool,
    reason: String,
    operation_id: OperationId,
}

async fn admin_suspend(
    State(state): State<AdminHttpState>,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, String) {
    let Some(operator) = state.operator(&headers) else {
        return error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let Ok(req) = serde_json::from_slice::<SuspendRequest>(&body) else {
        return error(StatusCode::BAD_REQUEST, "invalid json");
    };
    let mut guard = match state.engine() {
        Ok(guard) => guard,
        Err(response) => return response,
    };
    respond(guard.admin_set_account_suspension(
        &operator.actor_id,
        operator.role,
        req.account_id,
        req.suspended,
        &req.reason,
        req.operation_id,
        now_ms(),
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

async fn admin_grant_tokens(
    State(state): State<AdminHttpState>,
    headers: HeaderMap,
    body: Bytes,
) -> (StatusCode, String) {
    let Some(operator) = state.operator(&headers) else {
        return error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    let Ok(req) = serde_json::from_slice::<GrantTokensRequest>(&body) else {
        return error(StatusCode::BAD_REQUEST, "invalid json");
    };
    let mut guard = match state.engine() {
        Ok(guard) => guard,
        Err(response) => return response,
    };
    respond(guard.admin_grant_tokens(
        &operator.actor_id,
        operator.role,
        req.character_id,
        req.amount,
        &req.reason,
        req.operation_id,
        now_ms(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::AuthConfig;
    use crate::content::BackendCatalog;

    fn state() -> AdminHttpState {
        let root =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
        let catalog = BackendCatalog::load_from_dir(&root).unwrap();
        let engine = BackendEngine::new(1, catalog, AuthConfig::fast_test(), 1_000);
        AdminHttpState::new(Arc::new(Mutex::new(engine)))
    }

    fn header(token: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("x-tbg-admin-token", token.parse().unwrap());
        headers
    }

    #[test]
    fn each_token_maps_to_its_own_operator_and_role() {
        let moderator = "m".repeat(40);
        let admin = "a".repeat(40);
        let state = state()
            .with_operator(&moderator, "mod-ana", AccountRole::Moderator)
            .unwrap()
            .with_operator(&admin, "admin-bia", AccountRole::Admin)
            .unwrap();
        let found = state.operator(&header(&moderator)).unwrap();
        assert_eq!(
            (found.actor_id.as_str(), found.role),
            ("mod-ana", AccountRole::Moderator)
        );
        assert!(state.operator(&header("wrong")).is_none());
        assert!(state.operator(&HeaderMap::new()).is_none());
    }

    #[test]
    fn weak_tokens_and_player_operators_are_refused() {
        assert!(state().with_operator("", "x", AccountRole::Admin).is_err());
        assert!(
            state()
                .with_operator("short", "x", AccountRole::Admin)
                .is_err()
        );
        assert!(
            state()
                .with_operator(&"p".repeat(40), "x", AccountRole::Player)
                .is_err()
        );
    }

    #[test]
    fn error_bodies_are_valid_json() {
        let (_, body) = error(StatusCode::BAD_REQUEST, "say \"hi\"");
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(parsed["error"], "say \"hi\"");
    }
}
