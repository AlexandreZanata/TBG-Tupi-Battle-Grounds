//! Region ownership fencing predicates, lease heartbeats, checkpoints, deployment journal, and admin audit (`BE019`, `BE020`, `BE023`).

use std::time::Duration;

use tokio_postgres::{GenericClient, Transaction};

use crate::accounts::AccountRole;
use crate::admin::AdminAuditLogEntry;
use crate::error::{BackendError, BackendResult};
use crate::ids::{DeploymentId, OperationId, OwnerGeneration, Uuid128, WorldId};
use crate::rolling_deploy::WorkerSlot;
use crate::snapshots::SealedRegionSnapshot;

use super::{i64_id, map_pg_err, u64_id};

/// Verifies that `(world_id, region_content_id)` is actively owned by `worker_id` at
/// `expected_generation` with a live lease (`BE24` §4.1). Acquires `FOR SHARE` lock.
pub async fn assert_region_owner(
    tx: &Transaction<'_>,
    world_id: WorldId,
    region_content_id: &str,
    worker_id: &str,
    expected_generation: OwnerGeneration,
) -> BackendResult<()> {
    let world = i64_id(world_id, "world_id")?;
    let row = tx
        .query_opt(
            "SELECT owner_worker_id, owner_generation, state,
                    (lease_expires_at > clock_timestamp()) AS lease_live
             FROM tbg_origins.region_ownership
             WHERE world_id = $1 AND region_content_id = $2
             FOR SHARE",
            &[&world, &region_content_id],
        )
        .await
        .map_err(|e| map_pg_err("check region_ownership fence", e))?;

    let Some(row) = row else {
        return Err(BackendError::NotFound(format!(
            "region_ownership {world_id}/{region_content_id}"
        )));
    };
    let stored_worker: String = row.get(0);
    let stored_gen = u64_id(row.get(1), "owner_generation")?;
    let state: String = row.get(2);
    let lease_live: bool = row.get(3);

    if stored_worker != worker_id
        || stored_gen != expected_generation
        || state != "Active"
        || !lease_live
    {
        return Err(BackendError::StaleOwnerGeneration {
            expected: stored_gen,
            provided: expected_generation,
        });
    }
    Ok(())
}

/// Renews an active region ownership lease (`BE24` §4.2). Returns `false` if ownership was lost.
pub async fn renew_region_lease(
    client: &(impl GenericClient + Sync),
    world_id: WorldId,
    region_content_id: &str,
    worker_id: &str,
    expected_generation: OwnerGeneration,
    lease: Duration,
) -> BackendResult<bool> {
    let world = i64_id(world_id, "world_id")?;
    let gen_i64 = i64_id(expected_generation, "owner_generation")?;
    let lease_ms = i64::try_from(lease.as_millis())
        .ok()
        .filter(|ms| *ms > 0)
        .ok_or_else(|| BackendError::InvalidInput("lease must be positive".into()))?;
    let row = client
        .query_opt(
            "UPDATE tbg_origins.region_ownership
             SET lease_expires_at = clock_timestamp() + ($1::bigint * interval '1 millisecond'),
                 updated_at = clock_timestamp()
             WHERE world_id = $2
               AND region_content_id = $3
               AND owner_worker_id = $4
               AND owner_generation = $5
               AND state = 'Active'
             RETURNING owner_generation",
            &[&lease_ms, &world, &region_content_id, &worker_id, &gen_i64],
        )
        .await
        .map_err(|e| map_pg_err("renew region lease", e))?;
    Ok(row.is_some())
}

/// Transitions an owned `Active` region row to `Draining` before exporting a handoff snapshot.
pub async fn mark_region_draining(
    tx: &Transaction<'_>,
    world_id: WorldId,
    region_content_id: &str,
    worker_id: &str,
    expected_generation: OwnerGeneration,
) -> BackendResult<()> {
    let world = i64_id(world_id, "world_id")?;
    let gen_i64 = i64_id(expected_generation, "owner_generation")?;
    let updated = tx
        .execute(
            "UPDATE tbg_origins.region_ownership
             SET state = 'Draining', updated_at = clock_timestamp()
             WHERE world_id = $1
               AND region_content_id = $2
               AND owner_worker_id = $3
               AND owner_generation = $4
               AND state = 'Active'",
            &[&world, &region_content_id, &worker_id, &gen_i64],
        )
        .await
        .map_err(|e| map_pg_err("mark region draining", e))?;
    if updated != 1 {
        return Err(BackendError::StaleOwnerGeneration {
            expected: expected_generation.saturating_add(1),
            provided: expected_generation,
        });
    }
    Ok(())
}

/// Persists a sealed `RegionSnapshot` checkpoint into `tbg_origins.world_checkpoints`.
pub async fn save_world_checkpoint(
    tx: &Transaction<'_>,
    world_id: WorldId,
    region_content_id: &str,
    owner_generation: OwnerGeneration,
    sealed: &SealedRegionSnapshot,
) -> BackendResult<Uuid128> {
    let checkpoint_id = Uuid128::random_v4()?;
    let cp_str = checkpoint_id.to_hyphenated();
    let world = i64_id(world_id, "world_id")?;
    let gen_i64 = i64_id(owner_generation, "owner_generation")?;
    let schema_ver = i32::try_from(sealed.schema_version)
        .map_err(|_| BackendError::InvalidInput("schema_version exceeds int4".into()))?;
    tx.execute(
        "INSERT INTO tbg_origins.world_checkpoints
             (checkpoint_id, world_id, region_content_id, owner_generation,
              schema_version, snapshot_sha256, payload_bytes)
         VALUES ($1::text::uuid, $2, $3, $4, $5, $6, $7)",
        &[
            &cp_str,
            &world,
            &region_content_id,
            &gen_i64,
            &schema_ver,
            &sealed.sha256.as_slice(),
            &sealed.payload_bytes.as_slice(),
        ],
    )
    .await
    .map_err(|e| map_pg_err("insert world_checkpoints", e))?;
    Ok(checkpoint_id)
}

/// Loads the newest sealed checkpoint for `(world_id, region_content_id)`.
pub async fn load_latest_world_checkpoint(
    client: &(impl GenericClient + Sync),
    world_id: WorldId,
    region_content_id: &str,
) -> BackendResult<Option<(OwnerGeneration, SealedRegionSnapshot)>> {
    let world = i64_id(world_id, "world_id")?;
    let row = client
        .query_opt(
            "SELECT owner_generation, schema_version, snapshot_sha256, payload_bytes
             FROM tbg_origins.world_checkpoints
             WHERE world_id = $1 AND region_content_id = $2
             ORDER BY owner_generation DESC, created_at DESC
             LIMIT 1",
            &[&world, &region_content_id],
        )
        .await
        .map_err(|e| map_pg_err("load latest world_checkpoints", e))?;
    let Some(row) = row else {
        return Ok(None);
    };
    let gen_u64 = u64_id(row.get(0), "owner_generation")?;
    let schema_i32: i32 = row.get(1);
    let sha_vec: Vec<u8> = row.get(2);
    let payload: Vec<u8> = row.get(3);
    let sha256: [u8; 32] = sha_vec
        .try_into()
        .map_err(|_| BackendError::InvalidState("checkpoint sha256 length invalid".into()))?;
    let schema_version = u32::try_from(schema_i32)
        .map_err(|_| BackendError::InvalidState("checkpoint schema_version invalid".into()))?;
    Ok(Some((
        gen_u64,
        SealedRegionSnapshot {
            schema_version,
            region_id: region_content_id.to_string(),
            owner_generation: gen_u64,
            sha256,
            payload_bytes: payload,
        },
    )))
}

/// Durable row in `tbg_origins.deployment_journal`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PgDeploymentJournal {
    pub deployment_id: DeploymentId,
    pub from_slot: WorkerSlot,
    pub to_slot: WorkerSlot,
    pub phase: String,
    pub regions_json: serde_json::Value,
}

fn slot_label(slot: WorkerSlot) -> &'static str {
    match slot {
        WorkerSlot::A => "A",
        WorkerSlot::B => "B",
    }
}

fn parse_slot(label: &str) -> BackendResult<WorkerSlot> {
    match label {
        "A" => Ok(WorkerSlot::A),
        "B" => Ok(WorkerSlot::B),
        _ => Err(BackendError::InvalidState(format!(
            "invalid deployment slot {label}"
        ))),
    }
}

/// Inserts a new `Preflight` row in `deployment_journal` (unique index enforces <= 1 open deploy).
pub async fn open_deployment_journal(
    tx: &Transaction<'_>,
    deployment_id: DeploymentId,
    from_slot: WorkerSlot,
    to_slot: WorkerSlot,
    regions_json: &serde_json::Value,
) -> BackendResult<()> {
    let dep_str = deployment_id.to_hyphenated();
    let json_text = regions_json.to_string();
    tx.execute(
        "INSERT INTO tbg_origins.deployment_journal
             (deployment_id, from_slot, to_slot, phase, regions_json)
         VALUES ($1::text::uuid, $2, $3, 'Preflight', $4::text::jsonb)",
        &[
            &dep_str,
            &slot_label(from_slot),
            &slot_label(to_slot),
            &json_text,
        ],
    )
    .await
    .map_err(|e| map_pg_err("open deployment_journal", e))?;
    Ok(())
}

/// Advances phase and per-region progress JSON in `deployment_journal`.
pub async fn update_deployment_journal(
    tx: &Transaction<'_>,
    deployment_id: DeploymentId,
    phase: &str,
    regions_json: &serde_json::Value,
    completed: bool,
) -> BackendResult<()> {
    let dep_str = deployment_id.to_hyphenated();
    let json_text = regions_json.to_string();
    let updated = if completed {
        tx.execute(
            "UPDATE tbg_origins.deployment_journal
             SET phase = $2, regions_json = $3::text::jsonb,
                 updated_at = clock_timestamp(), completed_at = clock_timestamp()
             WHERE deployment_id = $1::text::uuid",
            &[&dep_str, &phase, &json_text],
        )
        .await
    } else {
        tx.execute(
            "UPDATE tbg_origins.deployment_journal
             SET phase = $2, regions_json = $3::text::jsonb, updated_at = clock_timestamp()
             WHERE deployment_id = $1::text::uuid",
            &[&dep_str, &phase, &json_text],
        )
        .await
    }
    .map_err(|e| map_pg_err("update deployment_journal", e))?;
    if updated != 1 {
        return Err(BackendError::NotFound(format!(
            "deployment_journal {dep_str}"
        )));
    }
    Ok(())
}

/// Reads the currently open deployment row, if any (`Preflight`, `CandidateReady`, or `HandingOff`).
pub async fn load_open_deployment(
    client: &(impl GenericClient + Sync),
) -> BackendResult<Option<PgDeploymentJournal>> {
    let row = client
        .query_opt(
            "SELECT deployment_id::text, from_slot, to_slot, phase, regions_json::text
             FROM tbg_origins.deployment_journal
             WHERE phase IN ('Preflight', 'CandidateReady', 'HandingOff')
             LIMIT 1",
            &[],
        )
        .await
        .map_err(|e| map_pg_err("load open deployment_journal", e))?;
    let Some(row) = row else {
        return Ok(None);
    };
    let dep_text: String = row.get(0);
    let from_text: String = row.get(1);
    let to_text: String = row.get(2);
    let phase: String = row.get(3);
    let json_text: String = row.get(4);
    let regions_json = serde_json::from_str(&json_text)
        .map_err(|e| BackendError::InvalidState(format!("parse regions_json: {e}")))?;
    Ok(Some(PgDeploymentJournal {
        deployment_id: Uuid128::parse_hyphenated(&dep_text)?,
        from_slot: parse_slot(&from_text)?,
        to_slot: parse_slot(&to_text)?,
        phase,
        regions_json,
    }))
}

/// Appends an immutable entry to `tbg_origins.admin_audit_logs` inside the operator transaction.
#[allow(clippy::too_many_arguments)]
pub async fn append_admin_audit(
    tx: &Transaction<'_>,
    actor_id: &str,
    actor_role: AccountRole,
    action: &str,
    target_ref: &str,
    reason: &str,
    operation_id: OperationId,
    before_json: &str,
    after_json: &str,
) -> BackendResult<u64> {
    let role_str = match actor_role {
        AccountRole::Moderator => "Moderator",
        AccountRole::Admin => "Admin",
        AccountRole::Player => {
            return Err(BackendError::PermissionDenied(
                "Player role cannot write admin_audit_logs".into(),
            ));
        }
    };
    let op_str = operation_id.to_hyphenated();
    let row = tx
        .query_one(
            "INSERT INTO tbg_origins.admin_audit_logs
                 (actor_id, actor_role, action, target_ref, reason,
                  operation_id, before_json, after_json)
             VALUES ($1, $2, $3, $4, $5, $6::text::uuid, $7::text::jsonb, $8::text::jsonb)
             RETURNING audit_id",
            &[
                &actor_id,
                &role_str,
                &action,
                &target_ref,
                &reason,
                &op_str,
                &before_json,
                &after_json,
            ],
        )
        .await
        .map_err(|e| map_pg_err("insert admin_audit_logs", e))?;
    u64_id(row.get(0), "audit_id")
}

/// Reads newest-first audit rows capped at `limit` (`<= 50`, `BE24` §5.2).
pub async fn list_admin_audit(
    client: &(impl GenericClient + Sync),
    limit: usize,
) -> BackendResult<Vec<AdminAuditLogEntry>> {
    let capped = i64::try_from(limit.clamp(1, 50)).unwrap_or(50);
    let rows = client
        .query(
            "SELECT audit_id, actor_id, actor_role, action, target_ref, reason,
                    operation_id::text, before_json::text, after_json::text,
                    (EXTRACT(EPOCH FROM created_at) * 1000)::bigint
             FROM tbg_origins.admin_audit_logs
             ORDER BY audit_id DESC
             LIMIT $1",
            &[&capped],
        )
        .await
        .map_err(|e| map_pg_err("select admin_audit_logs", e))?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let role_str: String = row.get(2);
        let actor_role = match role_str.as_str() {
            "Admin" => AccountRole::Admin,
            _ => AccountRole::Moderator,
        };
        let op_str: String = row.get(6);
        let ts_ms: i64 = row.get(9);
        out.push(AdminAuditLogEntry {
            audit_id: u64_id(row.get(0), "audit_id")?,
            actor_id: row.get(1),
            actor_role,
            action: row.get(3),
            target_ref: row.get(4),
            reason: row.get(5),
            operation_id: Uuid128::parse_hyphenated(&op_str)?,
            before_json: row.get(7),
            after_json: row.get(8),
            created_at_ms: u64::try_from(ts_ms.max(0)).unwrap_or(0),
        });
    }
    Ok(out)
}
