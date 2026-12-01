//! Loopback Admin health, readiness, Prometheus metrics, and audit log handlers (`BE019`, `BE25` F6).

use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::Serialize;

use crate::error::{BackendError, BackendResult};
use crate::ids::TimestampMs;
use crate::observability::ReadinessStatus;
use crate::pg_store::fencing::list_admin_audit;

use super::{AdminAuditLogEntry, AdminHttpState, MAX_AUDIT_PAGE};

pub(crate) fn json_error(code: StatusCode, message: &str) -> (StatusCode, String) {
    let body = serde_json::json!({ "error": message }).to_string();
    (code, body)
}

pub(crate) fn now_ms() -> TimestampMs {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

pub(crate) fn validate_reason(reason: &str) -> Result<&str, (StatusCode, String)> {
    let trimmed = reason.trim();
    if !(3..=500).contains(&trimmed.len()) {
        return Err(json_error(
            StatusCode::BAD_REQUEST,
            "reason must be 3..=500 chars",
        ));
    }
    Ok(trimmed)
}

pub(crate) fn respond<T: Serialize>(result: BackendResult<T>) -> (StatusCode, String) {
    match result {
        Ok(value) => match serde_json::to_string(&value) {
            Ok(body) => (StatusCode::OK, body),
            Err(_) => json_error(StatusCode::INTERNAL_SERVER_ERROR, "encode failure"),
        },
        Err(BackendError::PermissionDenied(_)) => json_error(StatusCode::FORBIDDEN, "forbidden"),
        Err(BackendError::DatabaseUnavailable(_)) => {
            json_error(StatusCode::SERVICE_UNAVAILABLE, "database unavailable")
        }
        Err(e) => json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

pub(crate) async fn health_live() -> (StatusCode, &'static str) {
    (StatusCode::OK, "{\"live\":true}\n")
}

pub(crate) async fn health_ready(State(state): State<AdminHttpState>) -> (StatusCode, String) {
    let shutting_down = state
        .runtime_metrics
        .as_ref()
        .is_some_and(|m| m.shutting_down.load(Ordering::Acquire));
    let db_live = match &state.pg_store {
        Some(store) => {
            let ok = store.is_available() && store.health_probe().await;
            if let Ok(mut guard) = state.engine() {
                guard.set_db_available(ok);
            }
            ok
        }
        None => match state.engine() {
            Ok(guard) => guard.db_available,
            Err(resp) => return resp,
        },
    };
    let content_revision = match state.engine() {
        Ok(guard) => guard.catalog().revision,
        Err(resp) => return resp,
    };
    let ready = db_live && content_revision >= 1 && !shutting_down;
    let status = ReadinessStatus {
        live: true,
        ready,
        db_available: db_live,
        content_revision,
        detail: if shutting_down {
            "shutting_down".into()
        } else if !db_live {
            "database_unavailable".into()
        } else if content_revision == 0 {
            "content_not_loaded".into()
        } else {
            "ready".into()
        },
    };
    let code = if ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    let body = serde_json::to_string(&status).unwrap_or_else(|_| "{\"ready\":false}".into());
    (code, body)
}

pub(crate) async fn metrics_text(State(state): State<AdminHttpState>) -> (StatusCode, String) {
    let mut text = match state.engine() {
        Ok(guard) => guard.metrics_snapshot_at(now_ms()).render_prometheus(),
        Err(resp) => return resp,
    };
    if let (Some(rt), Some(store)) = (&state.runtime_metrics, &state.pg_store) {
        let pool = store.pool_metrics().await;
        text.push_str(&rt.render_prometheus_appendix(pool).await);
    }
    (StatusCode::OK, text)
}

pub(crate) async fn list_audit_logs(
    State(state): State<AdminHttpState>,
    headers: HeaderMap,
) -> (StatusCode, String) {
    if state.operator(&headers).is_none() {
        return json_error(StatusCode::UNAUTHORIZED, "unauthorized");
    }
    if let Some(store) = &state.pg_store {
        let conn = match store.acquire().await {
            Ok(c) => c,
            Err(_) => return json_error(StatusCode::SERVICE_UNAVAILABLE, "database unavailable"),
        };
        return respond(list_admin_audit(conn.client(), MAX_AUDIT_PAGE).await);
    }
    let guard = match state.engine() {
        Ok(guard) => guard,
        Err(resp) => return resp,
    };
    let page: Vec<&AdminAuditLogEntry> = guard
        .admin_audit_logs()
        .iter()
        .rev()
        .take(MAX_AUDIT_PAGE)
        .collect();
    respond(Ok(page))
}
