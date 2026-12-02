//! Compiled dual-slot rolling-deploy controller backed by PostgreSQL `deployment_journal` and `fenced_advance_region_owner` (`BE020`, `BE023`, `BE25` F5).

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::error::{BackendError, BackendResult};
use crate::ids::{DeploymentId, OwnerGeneration, Uuid128, WorldId};
use crate::persistence::fenced_advance_region_owner;
use crate::pg_store::fencing::{
    load_open_deployment, mark_region_draining, open_deployment_journal, save_world_checkpoint,
    update_deployment_journal,
};
use crate::pg_store::{begin_guarded_tx, open_client};
use crate::rolling_deploy::WorkerSlot;

use super::gateway::worker_uds_path;
use super::{
    ControlAck, GatewayControlCmd, WorkerControlCmd, WorkerUdsReply, WorkerUdsRequest, uds_rpc,
};

const LEASE_DURATION: Duration = Duration::from_secs(15);

/// Configuration for one dual-slot rolling handoff, recovery, or forward rollback.
#[derive(Debug, Clone)]
pub struct RollingControllerConfig {
    pub db_dsn: String,
    pub world_id: WorldId,
    pub uds_dir: PathBuf,
    pub candidate_admin_addr: SocketAddr,
    pub from_slot: WorkerSlot,
    pub to_slot: WorkerSlot,
    pub readiness_timeout: Duration,
}

/// Structured result emitted by `tbg-backend-admin rolling-deploy`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollingDeployReport {
    pub deployment_id: String,
    pub action: String,
    pub from_slot: String,
    pub to_slot: String,
    pub regions_handed_off: Vec<(String, OwnerGeneration)>,
    pub max_pause_ms: u64,
}

/// Polls a candidate worker's loopback `/health/ready` endpoint over raw HTTP/1.1 (`BE24` §4.3).
pub async fn poll_loopback_readiness(addr: SocketAddr, timeout: Duration) -> BackendResult<()> {
    if !addr.ip().is_loopback() {
        return Err(BackendError::InvalidInput(
            "candidate readiness probe must target loopback".into(),
        ));
    }
    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(Ok(mut stream)) =
            tokio::time::timeout(Duration::from_secs(1), TcpStream::connect(addr)).await
        {
            let req =
                format!("GET /health/ready HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
            if stream.write_all(req.as_bytes()).await.is_ok() {
                let mut resp = String::new();
                if stream.read_to_string(&mut resp).await.is_ok()
                    && resp.starts_with("HTTP/1.1 200")
                    && resp.contains("\"ready\":true")
                {
                    return Ok(());
                }
            }
        }
        if Instant::now() >= deadline {
            return Err(BackendError::DeploymentRejected(format!(
                "candidate worker {addr} did not become ready within {:?}",
                timeout
            )));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Executes a full fenced dual-slot rolling handoff from `from_slot` to `to_slot` (`BE24` §4.3).
pub async fn run_rolling_deploy(
    cfg: &RollingControllerConfig,
) -> BackendResult<RollingDeployReport> {
    if cfg.from_slot == cfg.to_slot {
        return Err(BackendError::DeploymentRejected(
            "from_slot and to_slot must differ".into(),
        ));
    }
    let mut client = open_client(&cfg.db_dsn, Duration::from_secs(5)).await?;
    let deployment_id: DeploymentId = Uuid128::random_v4()?;

    // 1. Discover active regions owned by `from_slot` and open durable `deployment_journal`.
    let regions_to_move: Vec<(String, OwnerGeneration)> = {
        let rows = client
            .query(
                "SELECT region_content_id, owner_generation
                 FROM tbg_origins.region_ownership
                 WHERE world_id = $1 AND owner_worker_id = $2 AND state = 'Active'
                 ORDER BY region_content_id ASC",
                &[&(cfg.world_id as i64), &cfg.from_slot.worker_id()],
            )
            .await
            .map_err(|e| crate::pg_store::map_pg_err("list source regions", e))?;
        rows.into_iter()
            .map(|r| {
                let rid: String = r.get(0);
                let g: i64 = r.get(1);
                (rid, u64::try_from(g.max(1)).unwrap_or(1))
            })
            .collect()
    };
    if regions_to_move.is_empty() {
        return Err(BackendError::DeploymentRejected(format!(
            "no active regions owned by {}",
            cfg.from_slot.worker_id()
        )));
    }

    let mut journal_regions = serde_json::Map::new();
    for (rid, g) in &regions_to_move {
        journal_regions.insert(
            rid.clone(),
            serde_json::json!({ "step": "Pending", "source_generation": g }),
        );
    }
    {
        let tx = begin_guarded_tx(&mut client).await?;
        open_deployment_journal(
            &tx,
            deployment_id,
            cfg.from_slot,
            cfg.to_slot,
            &serde_json::Value::Object(journal_regions.clone()),
        )
        .await?;
        tx.commit()
            .await
            .map_err(|e| crate::pg_store::map_pg_err("commit deployment preflight", e))?;
    }

    // 2. Verify candidate worker readiness on loopback `/health/ready`.
    if let Err(err) = poll_loopback_readiness(cfg.candidate_admin_addr, cfg.readiness_timeout).await
    {
        let tx = begin_guarded_tx(&mut client).await?;
        let _ = update_deployment_journal(
            &tx,
            deployment_id,
            "Aborted",
            &serde_json::Value::Object(journal_regions),
            true,
        )
        .await;
        let _ = tx.commit().await;
        return Err(err);
    }
    {
        let tx = begin_guarded_tx(&mut client).await?;
        update_deployment_journal(
            &tx,
            deployment_id,
            "CandidateReady",
            &serde_json::Value::Object(journal_regions.clone()),
            false,
        )
        .await?;
        tx.commit()
            .await
            .map_err(|e| crate::pg_store::map_pg_err("commit CandidateReady", e))?;
    }

    // 3. Per-region fenced cutover: Drain -> Stage -> Atomic PG fenced_advance + checkpoint -> Switch Gateway.
    let from_sock = worker_uds_path(&cfg.uds_dir, cfg.from_slot);
    let to_sock = worker_uds_path(&cfg.uds_dir, cfg.to_slot);
    let gw_sock = cfg.uds_dir.join("gateway-control.sock");
    let mut handed_off = Vec::with_capacity(regions_to_move.len());
    let mut max_pause_ms = 0u64;

    for (rid, gen_g) in regions_to_move {
        let pause_start = Instant::now();

        // Step 3a: Mark Draining in PostgreSQL + deployment_journal, buffer at Gateway, export snapshot.
        journal_regions.insert(
            rid.clone(),
            serde_json::json!({ "step": "DrainingSource", "drain_generation": gen_g }),
        );
        {
            let tx = begin_guarded_tx(&mut client).await?;
            mark_region_draining(&tx, cfg.world_id, &rid, cfg.from_slot.worker_id(), gen_g).await?;
            update_deployment_journal(
                &tx,
                deployment_id,
                "HandingOff",
                &serde_json::Value::Object(journal_regions.clone()),
                false,
            )
            .await?;
            tx.commit()
                .await
                .map_err(|e| crate::pg_store::map_pg_err("commit DrainingSource", e))?;
        }

        if gw_sock.exists() {
            let ack: ControlAck = uds_rpc(
                &gw_sock,
                &GatewayControlCmd::UpdateRoute {
                    region_id: rid.clone(),
                    slot: cfg.from_slot,
                    owner_generation: gen_g,
                    handoff_buffering: true,
                },
            )
            .await?;
            if !ack.ok {
                return Err(BackendError::DeploymentRejected(ack.message));
            }
        }

        let export_resp: WorkerUdsReply = uds_rpc(
            &from_sock,
            &WorkerUdsRequest::Control(WorkerControlCmd::DrainAndExport {
                region_id: rid.clone(),
                expected_generation: gen_g,
            }),
        )
        .await?;
        let sealed = match export_resp {
            WorkerUdsReply::Control(ack) if ack.ok => ack
                .snapshot
                .ok_or_else(|| BackendError::DeploymentRejected("missing snapshot".into()))?,
            WorkerUdsReply::Control(ack) => {
                return Err(BackendError::DeploymentRejected(ack.message));
            }
            _ => return Err(BackendError::Protocol("unexpected worker reply".into())),
        };

        // Step 3b: Stage sealed snapshot on candidate worker.
        let stage_resp: WorkerUdsReply = uds_rpc(
            &to_sock,
            &WorkerUdsRequest::Control(WorkerControlCmd::StageSnapshot {
                sealed: sealed.clone(),
            }),
        )
        .await?;
        match stage_resp {
            WorkerUdsReply::Control(ack) if ack.ok => {}
            WorkerUdsReply::Control(ack) => {
                return Err(BackendError::DeploymentRejected(ack.message));
            }
            _ => return Err(BackendError::Protocol("unexpected stage reply".into())),
        }

        // Step 3c: Atomic PostgreSQL fenced cutover (`fenced_advance_region_owner` + `world_checkpoints`).
        let next_gen = {
            let tx = begin_guarded_tx(&mut client).await?;
            let new_gen = fenced_advance_region_owner(
                &tx,
                cfg.world_id,
                &rid,
                gen_g,
                cfg.to_slot.worker_id(),
                LEASE_DURATION,
            )
            .await?;
            save_world_checkpoint(&tx, cfg.world_id, &rid, new_gen, &sealed).await?;
            journal_regions.insert(
                rid.clone(),
                serde_json::json!({ "step": "CutoverCommitted", "new_generation": new_gen }),
            );
            update_deployment_journal(
                &tx,
                deployment_id,
                "HandingOff",
                &serde_json::Value::Object(journal_regions.clone()),
                false,
            )
            .await?;
            tx.commit()
                .await
                .map_err(|e| crate::pg_store::map_pg_err("commit fenced cutover", e))?;
            new_gen
        };

        // Step 3d: Activate on candidate, switch Gateway route (flushing buffered frames at G+1), drop source.
        let _: WorkerUdsReply = uds_rpc(
            &to_sock,
            &WorkerUdsRequest::Control(WorkerControlCmd::ActivateRegion {
                region_id: rid.clone(),
                owner_generation: next_gen,
            }),
        )
        .await?;
        if gw_sock.exists() {
            let ack: ControlAck = uds_rpc(
                &gw_sock,
                &GatewayControlCmd::UpdateRoute {
                    region_id: rid.clone(),
                    slot: cfg.to_slot,
                    owner_generation: next_gen,
                    handoff_buffering: false,
                },
            )
            .await?;
            if !ack.ok {
                return Err(BackendError::DeploymentRejected(ack.message));
            }
        }
        let _ = uds_rpc::<WorkerUdsRequest, WorkerUdsReply>(
            &from_sock,
            &WorkerUdsRequest::Control(WorkerControlCmd::DropRegion {
                region_id: rid.clone(),
            }),
        )
        .await;

        max_pause_ms = max_pause_ms.max(pause_start.elapsed().as_millis() as u64);
        handed_off.push((rid, next_gen));
    }

    // 4. Mark deployment Completed in PostgreSQL.
    {
        let tx = begin_guarded_tx(&mut client).await?;
        update_deployment_journal(
            &tx,
            deployment_id,
            "Completed",
            &serde_json::Value::Object(journal_regions),
            true,
        )
        .await?;
        tx.commit()
            .await
            .map_err(|e| crate::pg_store::map_pg_err("commit deployment Completed", e))?;
    }

    Ok(RollingDeployReport {
        deployment_id: deployment_id.to_hyphenated(),
        action: "rolling-deploy".into(),
        from_slot: cfg.from_slot.worker_id().into(),
        to_slot: cfg.to_slot.worker_id().into(),
        regions_handed_off: handed_off,
        max_pause_ms,
    })
}

/// Crash-recovers any interrupted open row in `tbg_origins.deployment_journal` (`BE24` §4.3.5):
/// returns draining regions strictly forward to `from_slot` at `G + 1` without touching
/// regions already `CutoverCommitted` on `to_slot`.
pub async fn recover_rolling_deploy(
    db_dsn: &str,
    world_id: WorldId,
    uds_dir: &PathBuf,
) -> BackendResult<Option<RollingDeployReport>> {
    let mut client = open_client(db_dsn, Duration::from_secs(5)).await?;
    let Some(open) = load_open_deployment(&client).await? else {
        return Ok(None);
    };

    let gw_sock = uds_dir.join("gateway-control.sock");
    let from_sock = worker_uds_path(uds_dir, open.from_slot);
    let mut recovered = Vec::new();
    let mut regions_map = open.regions_json.as_object().cloned().unwrap_or_default();

    for (rid, entry) in regions_map.clone() {
        let step = entry.get("step").and_then(|v| v.as_str()).unwrap_or("");
        if step == "DrainingSource" || step == "SnapshotLoadedOnCandidate" {
            let drain_gen = entry
                .get("drain_generation")
                .and_then(|v| v.as_u64())
                .unwrap_or(1);
            let tx = begin_guarded_tx(&mut client).await?;
            let advanced = fenced_advance_region_owner(
                &tx,
                world_id,
                &rid,
                drain_gen,
                open.from_slot.worker_id(),
                LEASE_DURATION,
            )
            .await?;
            tx.commit()
                .await
                .map_err(|e| crate::pg_store::map_pg_err("commit forward recovery", e))?;

            if from_sock.exists() {
                let _ = uds_rpc::<WorkerUdsRequest, WorkerUdsReply>(
                    &from_sock,
                    &WorkerUdsRequest::Control(WorkerControlCmd::ActivateRegion {
                        region_id: rid.clone(),
                        owner_generation: advanced,
                    }),
                )
                .await;
            }
            if gw_sock.exists() {
                let _ = uds_rpc::<GatewayControlCmd, ControlAck>(
                    &gw_sock,
                    &GatewayControlCmd::UpdateRoute {
                        region_id: rid.clone(),
                        slot: open.from_slot,
                        owner_generation: advanced,
                        handoff_buffering: false,
                    },
                )
                .await;
            }
            regions_map.insert(
                rid.clone(),
                serde_json::json!({ "step": "RecoveredForward", "new_generation": advanced }),
            );
            recovered.push((rid, advanced));
        }
    }

    let tx = begin_guarded_tx(&mut client).await?;
    update_deployment_journal(
        &tx,
        open.deployment_id,
        "RolledBack",
        &serde_json::Value::Object(regions_map),
        true,
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| crate::pg_store::map_pg_err("commit recovery RolledBack", e))?;

    Ok(Some(RollingDeployReport {
        deployment_id: open.deployment_id.to_hyphenated(),
        action: "recover".into(),
        from_slot: open.from_slot.worker_id().into(),
        to_slot: open.to_slot.worker_id().into(),
        regions_handed_off: recovered,
        max_pause_ms: 0,
    }))
}
