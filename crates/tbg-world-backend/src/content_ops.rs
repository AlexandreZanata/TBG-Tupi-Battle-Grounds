//! Migrator-privileged live content publish and rollback with worker UDS notification (`BE021`, `BE25` F6).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tokio_postgres::Client;

use crate::accounts::AccountRole;
use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{Uuid128, hex_encode};
use crate::pg_store::fencing::append_admin_audit;
use crate::pg_store::wallet::sync_catalog_definitions_migrator;
use crate::pg_store::{begin_guarded_tx, map_pg_err};
use crate::runtime_wire::{WorkerControlCmd, WorkerUdsReply, WorkerUdsRequest, uds_rpc};

/// Report returned by `publish_content_migrator` and `rollback_content_migrator`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentOpsReport {
    pub action: String,
    pub previous_revision: Option<u32>,
    pub active_revision: u32,
    pub bundle_sha256: Option<String>,
    pub audit_id: u64,
    pub worker_notifications: Vec<(String, bool, String)>,
}

/// Validates a content bundle + asset registry, writes `item_definitions` & `content_revisions`
/// via the migrator connection, records `admin_audit_logs`, and notifies running workers over UDS.
pub async fn publish_content_migrator(
    migrator: &mut Client,
    content_dir: &Path,
    assets_registry: &Path,
    actor_id: &str,
    reason: &str,
    worker_uds_paths: &[PathBuf],
) -> BackendResult<ContentOpsReport> {
    validate_actor_and_reason(actor_id, reason)?;
    let catalog = BackendCatalog::load_from_dir(content_dir)?;
    let assets_raw = std::fs::read_to_string(assets_registry)
        .map_err(|e| BackendError::ContentValidation(format!("read assets registry: {e}")))?;
    catalog.validate_against_asset_registry(&assets_raw)?;

    let new_rev = i32::try_from(catalog.revision)
        .map_err(|_| BackendError::InvalidInput("revision exceeds i32".into()))?;
    let op_id = Uuid128::random_v4()?;

    let tx = begin_guarded_tx(migrator).await?;
    let max_rev: Option<i32> = tx
        .query_one(
            "SELECT MAX(revision) FROM tbg_origins.content_revisions",
            &[],
        )
        .await
        .map_err(|e| map_pg_err("read max content revision", e))?
        .get(0);
    if let Some(highest) = max_rev
        && new_rev <= highest
    {
        return Err(BackendError::ContentValidation(format!(
            "candidate revision {new_rev} must exceed highest recorded revision {highest}"
        )));
    }

    // BE015-I01: refuse removing any item_id currently referenced in durable state.
    let referenced = collect_referenced_items_pg(&tx).await?;
    for item_id in &referenced {
        if !catalog.items.contains_key(item_id) {
            return Err(BackendError::ContentValidation(format!(
                "candidate revision {new_rev} illegally removes referenced item_id '{item_id}'"
            )));
        }
    }

    let prev_rev: Option<i32> = tx
        .query_opt(
            "SELECT revision FROM tbg_origins.content_revisions WHERE status = 'Active'",
            &[],
        )
        .await
        .map_err(|e| map_pg_err("read active content revision", e))?
        .map(|r| r.get(0));

    tx.execute(
        "UPDATE tbg_origins.content_revisions SET status = 'Superseded' WHERE status = 'Active'",
        &[],
    )
    .await
    .map_err(|e| map_pg_err("supersede active revision", e))?;

    let digest_slice: &[u8] = &catalog.bundle_sha256;
    tx.execute(
        "INSERT INTO tbg_origins.content_revisions
             (revision, bundle_sha256, status, actor_id, activated_at)
         VALUES ($1, $2, 'Active', $3, clock_timestamp())",
        &[&new_rev, &digest_slice, &actor_id],
    )
    .await
    .map_err(|e| map_pg_err("insert active content revision", e))?;

    sync_catalog_definitions_migrator(&tx, &catalog, actor_id).await?;

    let audit_id = append_admin_audit(
        &tx,
        actor_id,
        AccountRole::Admin,
        "publish_content",
        &format!("content_revision:{new_rev}"),
        reason.trim(),
        op_id,
        &serde_json::json!({ "revision": prev_rev }).to_string(),
        &serde_json::json!({
            "revision": new_rev,
            "bundle_sha256": hex_encode(&catalog.bundle_sha256)
        })
        .to_string(),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit publish_content", e))?;

    let content_str = content_dir.to_string_lossy().into_owned();
    let assets_str = assets_registry.to_string_lossy().into_owned();
    let notifications = notify_workers(
        worker_uds_paths,
        &WorkerControlCmd::ReloadContent {
            content_dir: content_str,
            assets_path: Some(assets_str),
        },
    )
    .await;

    Ok(ContentOpsReport {
        action: "publish-content".into(),
        previous_revision: prev_rev.and_then(|v| u32::try_from(v).ok()),
        active_revision: catalog.revision,
        bundle_sha256: Some(hex_encode(&catalog.bundle_sha256)),
        audit_id,
        worker_notifications: notifications,
    })
}

/// Rolls back `tbg_origins.content_revisions` to an older previously-active revision via the migrator
/// role, appends `admin_audit_logs`, and notifies running workers over UDS (`BE021`).
pub async fn rollback_content_migrator(
    migrator: &mut Client,
    target_revision: u32,
    actor_id: &str,
    reason: &str,
    worker_uds_paths: &[PathBuf],
) -> BackendResult<ContentOpsReport> {
    validate_actor_and_reason(actor_id, reason)?;
    let target_i32 = i32::try_from(target_revision)
        .map_err(|_| BackendError::InvalidInput("target_revision exceeds i32".into()))?;
    let op_id = Uuid128::random_v4()?;

    let tx = begin_guarded_tx(migrator).await?;
    let active_rev: i32 = tx
        .query_opt(
            "SELECT revision FROM tbg_origins.content_revisions WHERE status = 'Active'",
            &[],
        )
        .await
        .map_err(|e| map_pg_err("read active revision", e))?
        .map(|r| r.get(0))
        .ok_or_else(|| BackendError::NotFound("no active content revision".into()))?;

    if target_i32 >= active_rev {
        return Err(BackendError::InvalidState(format!(
            "rollback target {target_revision} must be older than active revision {active_rev}"
        )));
    }
    let target_row = tx
        .query_opt(
            "SELECT status, bundle_sha256 FROM tbg_origins.content_revisions WHERE revision = $1",
            &[&target_i32],
        )
        .await
        .map_err(|e| map_pg_err("read target revision", e))?
        .ok_or_else(|| {
            BackendError::NotFound(format!("content revision {target_revision} not found"))
        })?;
    let target_status: String = target_row.get(0);
    if target_status != "Superseded" && target_status != "RolledBack" {
        return Err(BackendError::InvalidState(format!(
            "revision {target_revision} has status '{target_status}' and was never active"
        )));
    }
    let digest_bytes: Vec<u8> = target_row.get(1);

    tx.execute(
        "UPDATE tbg_origins.content_revisions SET status = 'RolledBack' WHERE revision = $1",
        &[&active_rev],
    )
    .await
    .map_err(|e| map_pg_err("mark active RolledBack", e))?;

    tx.execute(
        "UPDATE tbg_origins.content_revisions
         SET status = 'Active', activated_at = clock_timestamp()
         WHERE revision = $1",
        &[&target_i32],
    )
    .await
    .map_err(|e| map_pg_err("activate rollback target", e))?;

    let audit_id = append_admin_audit(
        &tx,
        actor_id,
        AccountRole::Admin,
        "rollback_content",
        &format!("content_revision:{target_revision}"),
        reason.trim(),
        op_id,
        &serde_json::json!({ "revision": active_rev }).to_string(),
        &serde_json::json!({ "revision": target_revision }).to_string(),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| map_pg_err("commit rollback_content", e))?;

    let notifications = notify_workers(
        worker_uds_paths,
        &WorkerControlCmd::RollbackContent { target_revision },
    )
    .await;

    Ok(ContentOpsReport {
        action: "rollback-content".into(),
        previous_revision: u32::try_from(active_rev).ok(),
        active_revision: target_revision,
        bundle_sha256: Some(hex_encode(&digest_bytes)),
        audit_id,
        worker_notifications: notifications,
    })
}

fn validate_actor_and_reason(actor_id: &str, reason: &str) -> BackendResult<()> {
    if actor_id.trim().is_empty() {
        return Err(BackendError::InvalidInput(
            "actor_id must not be empty".into(),
        ));
    }
    let trimmed = reason.trim();
    if !(3..=500).contains(&trimmed.len()) {
        return Err(BackendError::InvalidInput(
            "reason must be 3..=500 chars".into(),
        ));
    }
    Ok(())
}

async fn collect_referenced_items_pg(
    tx: &tokio_postgres::Transaction<'_>,
) -> BackendResult<BTreeSet<String>> {
    let rows = tx
        .query(
            "SELECT DISTINCT item_id FROM (
                 SELECT item_id FROM tbg_origins.inventory_slots
                 UNION
                 SELECT item_id FROM tbg_origins.storage_slots
                 UNION
                 SELECT item_id FROM tbg_origins.item_instances WHERE location_kind <> 'Destroyed'
                 UNION
                 SELECT item_id FROM tbg_origins.market_listings WHERE status IN ('Active', 'Expired')
             ) referenced",
            &[],
        )
        .await
        .map_err(|e| map_pg_err("collect referenced item_ids", e))?;
    Ok(rows.into_iter().map(|r| r.get::<_, String>(0)).collect())
}

async fn notify_workers(paths: &[PathBuf], cmd: &WorkerControlCmd) -> Vec<(String, bool, String)> {
    let mut results = Vec::with_capacity(paths.len());
    for path in paths {
        let label = path.to_string_lossy().into_owned();
        if !path.exists() {
            results.push((label, false, "worker socket not present".into()));
            continue;
        }
        match uds_rpc::<WorkerUdsRequest, WorkerUdsReply>(
            path,
            &WorkerUdsRequest::Control(cmd.clone()),
        )
        .await
        {
            Ok(WorkerUdsReply::Control(ack)) => results.push((label, ack.ok, ack.message)),
            Ok(_) => results.push((label, false, "unexpected non-control reply".into())),
            Err(e) => results.push((label, false, e.to_string())),
        }
    }
    results
}
