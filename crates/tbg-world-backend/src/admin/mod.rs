//! Restricted loopback-only Admin HTTP API, operator token loading, and durable audit logging (`BE019`, `BE25` F6).

mod content_routes;
mod health_routes;
mod moderation_routes;
mod tokens;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use crate::accounts::AccountRole;
use crate::engine::BackendEngine;
use crate::error::{BackendError, BackendResult};
use crate::ids::{OperationId, TimestampMs, sha256_bytes};
use crate::pg_store::PgBackendStore;
use crate::runtime_wire::WorkerRuntimeMetrics;

pub use tokens::{OperatorTokenSpec, load_operator_tokens_file};

/// Admin request bodies are small JSON objects.
pub(crate) const MAX_ADMIN_BODY_BYTES: usize = 4_096;
/// `/admin/audit` returns at most this many entries, newest first.
pub(crate) const MAX_AUDIT_PAGE: usize = 50;
/// Operator tokens must carry real entropy.
pub(crate) const MIN_OPERATOR_TOKEN_BYTES: usize = 32;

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
pub(crate) struct Operator {
    pub(crate) actor_id: String,
    pub(crate) role: AccountRole,
}

/// Shared state for the loopback-only Admin & Observability Axum router.
#[derive(Clone)]
pub struct AdminHttpState {
    pub(crate) engine: Arc<Mutex<BackendEngine>>,
    pub(crate) pg_store: Option<PgBackendStore>,
    pub(crate) runtime_metrics: Option<Arc<WorkerRuntimeMetrics>>,
    operators: BTreeMap<[u8; 32], Operator>,
}

impl AdminHttpState {
    pub fn new(engine: Arc<Mutex<BackendEngine>>) -> Self {
        Self {
            engine,
            pg_store: None,
            runtime_metrics: None,
            operators: BTreeMap::new(),
        }
    }

    /// Attaches a durable PostgreSQL store for transactional admin writes, audit reads, and live `/health/ready`.
    pub fn with_pg_store(mut self, store: PgBackendStore) -> Self {
        self.pg_store = Some(store);
        self
    }

    /// Attaches live 20 Hz tick and SQL pool runtime metrics for `/metrics` and draining readiness.
    pub fn with_runtime_metrics(mut self, metrics: Arc<WorkerRuntimeMetrics>) -> Self {
        self.runtime_metrics = Some(metrics);
        self
    }

    /// Register one operator's token (stored only as its SHA-256 hash).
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

    /// Loads all operator tokens from a restricted (`mode & 0o007 == 0`) JSON file.
    pub fn with_operators_file(mut self, path: &std::path::Path) -> BackendResult<Self> {
        let specs = load_operator_tokens_file(path)?;
        for spec in specs {
            self = self.with_operator(&spec.token, &spec.actor_id, spec.role)?;
        }
        Ok(self)
    }

    /// The operator a request's token belongs to, compared in constant time.
    pub(crate) fn operator(&self, headers: &HeaderMap) -> Option<Operator> {
        let raw = headers
            .get("x-tbg-admin-token")
            .and_then(|v| v.to_str().ok())?;
        let digest = sha256_bytes(raw.as_bytes());
        let mut found = None;
        for (hash, operator) in &self.operators {
            if bool::from(digest.ct_eq(hash)) {
                found = Some(operator.clone());
            }
        }
        found
    }

    /// Fails closed if the engine mutex was poisoned.
    pub(crate) fn engine(&self) -> Result<MutexGuard<'_, BackendEngine>, (StatusCode, String)> {
        self.engine.lock().map_err(|_| {
            health_routes::json_error(StatusCode::SERVICE_UNAVAILABLE, "engine unavailable")
        })
    }
}

/// Builds the loopback HTTP router exposing `/health/live`, `/health/ready`, `/metrics`,
/// and audited RBAC `/admin/*` endpoints (`BE019`, `BE24` §5.2).
pub fn build_admin_router(state: AdminHttpState) -> Router {
    Router::new()
        .route("/health/live", get(health_routes::health_live))
        .route("/health/ready", get(health_routes::health_ready))
        .route("/metrics", get(health_routes::metrics_text))
        .route("/admin/audit", get(health_routes::list_audit_logs))
        .route("/admin/suspend", post(moderation_routes::admin_suspend))
        .route("/admin/mute", post(moderation_routes::admin_mute))
        .route(
            "/admin/grant-tokens",
            post(moderation_routes::admin_grant_tokens),
        )
        .route(
            "/admin/content/publish",
            post(content_routes::admin_content_publish),
        )
        .route(
            "/admin/content/rollback",
            post(content_routes::admin_content_rollback),
        )
        .layer(DefaultBodyLimit::max(MAX_ADMIN_BODY_BYTES))
        .with_state(state)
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
        let (_, body) = health_routes::json_error(StatusCode::BAD_REQUEST, "say \"hi\"");
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(parsed["error"], "say \"hi\"");
    }
}
