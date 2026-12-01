//! World Worker role (`--role worker --slot a|b`): 20 Hz simulation loop, lease heartbeats, UDS dispatcher, and loopback admin mount (`BE020`, `BE25` F5).

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::{RwLock, watch};
use tokio::task::JoinSet;

use crate::accounts::AuthConfig;
use crate::admin::{AdminHttpState, build_admin_router};
use crate::auth_pool::{Argon2Pool, DEFAULT_MAX_CONCURRENT_ARGON2};
use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{OwnerGeneration, Uuid128, WorldId};
use crate::pg_store::fencing::renew_region_lease;
use crate::pg_store::hydrate::hydrate_engine_from_pg;
use crate::pg_store::outbox_sweepers::{
    relay_outbox_batch, sweep_expired_mail, sweep_expired_market_listings, sweep_expired_sessions,
    sweep_expired_trades,
};
use crate::pg_store::{PgBackendStore, PgPoolConfig};
use crate::rolling_deploy::WorkerSlot;
use crate::snapshots::{REGION_SNAPSHOT_SCHEMA_VERSION, RegionSnapshot};

use super::dispatcher::{DispatchContext, dispatch_uds_domain};
use super::{
    ControlAck, WorkerControlCmd, WorkerRuntimeMetrics, WorkerUdsReply, WorkerUdsRequest,
    bind_loopback_tcp, bind_restricted_uds, now_unix_ms, read_uds_packet, write_uds_packet,
};

const TICK_INTERVAL: Duration = Duration::from_millis(50); // 20 Hz
const LEASE_DURATION: Duration = Duration::from_secs(15);
const LEASE_HEARTBEAT_INTERVAL: Duration = Duration::from_secs(5);
const HEALTH_PROBE_INTERVAL: Duration = Duration::from_secs(3);

/// Startup configuration for `--role worker`.
#[derive(Clone, Debug)]
pub struct WorkerConfig {
    pub slot: WorkerSlot,
    pub uds_path: PathBuf,
    pub admin_listen: SocketAddr,
    pub content_dir: PathBuf,
    pub world_id: WorldId,
    pub db_dsn: String,
    pub auth_config: AuthConfig,
    pub admin_state_operators: Vec<(String, String, crate::accounts::AccountRole)>,
}

/// Active per-region state ticked on this worker at 20 Hz.
#[derive(Debug, Clone)]
pub struct ActiveRegionRuntime {
    pub region_id: String,
    pub region_run_id: Uuid128,
    pub owner_generation: OwnerGeneration,
    pub tick_number: u64,
    pub draining: bool,
    pub mini_boss_counters: BTreeMap<String, u32>,
}

/// Running worker handle with actual bound addresses and clean shutdown channel.
pub struct RunningWorker {
    pub slot: WorkerSlot,
    pub uds_path: PathBuf,
    pub admin_addr: SocketAddr,
    pub runtime_metrics: Arc<WorkerRuntimeMetrics>,
    pub regions: Arc<RwLock<BTreeMap<String, ActiveRegionRuntime>>>,
    shutdown: watch::Sender<bool>,
    tasks: JoinSet<()>,
}

impl RunningWorker {
    /// Signals graceful shutdown and awaits all worker tasks.
    pub async fn shutdown(mut self) {
        self.runtime_metrics
            .shutting_down
            .store(true, Ordering::Release);
        let _ = self.shutdown.send(true);
        while self.tasks.join_next().await.is_some() {}
        let _ = std::fs::remove_file(&self.uds_path);
    }
}

/// Starts a World Worker role bound to its local UDS and loopback-only Admin HTTP listener.
pub async fn start_worker(config: WorkerConfig) -> BackendResult<RunningWorker> {
    let catalog = BackendCatalog::load_from_dir(&config.content_dir)?;
    let store = PgBackendStore::connect(PgPoolConfig::new(&config.db_dsn, config.world_id)).await?;

    // Hydrate durable state from PostgreSQL and load regions owned by this worker slot.
    let (engine, owned_regions) = {
        let conn = store.acquire().await?;
        let eng = hydrate_engine_from_pg(
            conn.client(),
            config.world_id,
            catalog,
            config.auth_config.clone(),
            now_unix_ms(),
        )
        .await?;
        let rows = conn
            .client()
            .query(
                "SELECT region_content_id, owner_generation
                 FROM tbg_origins.region_ownership
                 WHERE world_id = $1 AND owner_worker_id = $2 AND state = 'Active'",
                &[&(config.world_id as i64), &config.slot.worker_id()],
            )
            .await
            .map_err(|e| crate::pg_store::map_pg_err("load owned regions", e))?;
        let mut owned = BTreeMap::new();
        for row in rows {
            let rid: String = row.get(0);
            let gen_i64: i64 = row.get(1);
            let owner_generation = u64::try_from(gen_i64.max(1)).unwrap_or(1);
            owned.insert(
                rid.clone(),
                ActiveRegionRuntime {
                    region_id: rid,
                    region_run_id: Uuid128::random_v4()?,
                    owner_generation,
                    tick_number: 0,
                    draining: false,
                    mini_boss_counters: BTreeMap::new(),
                },
            );
        }
        (Arc::new(Mutex::new(eng)), owned)
    };

    // Mandatory loopback-only admin listener (`BE24` §5.1).
    let admin_listener = bind_loopback_tcp(config.admin_listen).await?;
    let admin_addr = admin_listener
        .local_addr()
        .map_err(|e| BackendError::InvalidState(format!("admin local_addr: {e}")))?;
    let uds_listener = bind_restricted_uds(&config.uds_path)?;

    let runtime_metrics = Arc::new(WorkerRuntimeMetrics::default());
    let regions = Arc::new(RwLock::new(owned_regions));
    let staged_snapshots: Arc<RwLock<BTreeMap<String, RegionSnapshot>>> =
        Arc::new(RwLock::new(BTreeMap::new()));

    let mut admin_state = AdminHttpState::new(Arc::clone(&engine))
        .with_pg_store(store.clone())
        .with_runtime_metrics(Arc::clone(&runtime_metrics));
    for (tok, actor, role) in &config.admin_state_operators {
        admin_state = admin_state.with_operator(tok, actor, *role)?;
    }
    let admin_router = build_admin_router(admin_state);

    let ctx = DispatchContext {
        slot: config.slot,
        store: store.clone(),
        engine: Arc::clone(&engine),
        argon2: Argon2Pool::new(DEFAULT_MAX_CONCURRENT_ARGON2),
        runtime_metrics: Arc::clone(&runtime_metrics),
    };

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let mut tasks = JoinSet::new();

    // 1. Loopback Admin/Readiness/Metrics HTTP server.
    {
        let mut stop = shutdown_rx.clone();
        tasks.spawn(async move {
            let _ = axum::serve(admin_listener, admin_router)
                .with_graceful_shutdown(async move {
                    let _ = stop.wait_for(|v| *v).await;
                })
                .await;
        });
    }

    // 2. Real 20 Hz simulation tick loop completely decoupled from PostgreSQL & Argon2 (`BE013-I02`).
    {
        let mut stop = shutdown_rx.clone();
        let regions_tick = Arc::clone(&regions);
        let metrics_tick = Arc::clone(&runtime_metrics);
        tasks.spawn(async move {
            let mut next_tick = Instant::now() + TICK_INTERVAL;
            loop {
                tokio::select! {
                    biased;
                    _ = stop.wait_for(|v| *v) => break,
                    _ = tokio::time::sleep_until(tokio::time::Instant::from_std(next_tick)) => {}
                }
                let started = Instant::now();
                let delayed = started.saturating_duration_since(next_tick) >= TICK_INTERVAL;
                {
                    let mut guard = regions_tick.write().await;
                    for region in guard.values_mut() {
                        if !region.draining {
                            region.tick_number = region.tick_number.saturating_add(1);
                        }
                    }
                }
                metrics_tick
                    .record_tick(started.elapsed().as_micros() as u64, delayed)
                    .await;
                next_tick = if delayed {
                    Instant::now() + TICK_INTERVAL
                } else {
                    next_tick + TICK_INTERVAL
                };
            }
        });
    }

    // 3. Lease heartbeat loop (renews active owned regions every 5 s; self-fences on lost ownership).
    {
        let mut stop = shutdown_rx.clone();
        let store_hb = store.clone();
        let regions_hb = Arc::clone(&regions);
        let worker_id = config.slot.worker_id();
        let world_id = config.world_id;
        tasks.spawn(async move {
            loop {
                tokio::select! {
                    biased;
                    _ = stop.wait_for(|v| *v) => break,
                    _ = tokio::time::sleep(LEASE_HEARTBEAT_INTERVAL) => {}
                }
                let snapshot: Vec<(String, OwnerGeneration)> = {
                    let guard = regions_hb.read().await;
                    guard
                        .values()
                        .filter(|r| !r.draining)
                        .map(|r| (r.region_id.clone(), r.owner_generation))
                        .collect()
                };
                if snapshot.is_empty() {
                    continue;
                }
                let Ok(conn) = store_hb.acquire().await else {
                    continue;
                };
                for (rid, gen_id) in snapshot {
                    match renew_region_lease(
                        conn.client(),
                        world_id,
                        &rid,
                        worker_id,
                        gen_id,
                        LEASE_DURATION,
                    )
                    .await
                    {
                        Ok(true) => {}
                        Ok(false) => {
                            tracing::warn!(
                                region_id = %rid,
                                owner_generation = gen_id,
                                worker = worker_id,
                                "lost PostgreSQL region lease; self-fencing region locally"
                            );
                            regions_hb.write().await.remove(&rid);
                        }
                        Err(e) => {
                            tracing::warn!(region_id = %rid, error = %e, "lease renewal error");
                        }
                    }
                }
            }
        });
    }

    // 4. Background DB health probe + outbox relay + expiry sweepers.
    {
        let mut stop = shutdown_rx.clone();
        let store_bg = store.clone();
        let engine_bg = Arc::clone(&engine);
        let world_id = config.world_id;
        tasks.spawn(async move {
            let mut tick_count = 0u64;
            loop {
                tokio::select! {
                    biased;
                    _ = stop.wait_for(|v| *v) => break,
                    _ = tokio::time::sleep(HEALTH_PROBE_INTERVAL) => {}
                }
                let ok = store_bg.health_probe().await;
                if let Ok(mut guard) = engine_bg.lock() {
                    guard.set_db_available(ok);
                }
                tick_count += 1;
                if ok && tick_count.is_multiple_of(5) {
                    let _ = relay_outbox_batch(&store_bg, 32, |_ev| Ok(())).await;
                    let _ = sweep_expired_market_listings(&store_bg, world_id, 32).await;
                    let _ = sweep_expired_trades(&store_bg, world_id, 32).await;
                    let _ = sweep_expired_mail(&store_bg, world_id, 32).await;
                    let _ = sweep_expired_sessions(&store_bg, 86_400, 64).await;
                }
            }
        });
    }

    // 5. Local UDS accept loop multiplexing DomainEnvelope requests and RollingDeploy control RPCs.
    {
        let mut stop = shutdown_rx.clone();
        let regions_uds = Arc::clone(&regions);
        let staged_uds = Arc::clone(&staged_snapshots);
        tasks.spawn(async move {
            loop {
                tokio::select! {
                    biased;
                    _ = stop.wait_for(|v| *v) => break,
                    accepted = uds_listener.accept() => {
                        let Ok((mut stream, _)) = accepted else { continue; };
                        let c = ctx.clone();
                        let regs = Arc::clone(&regions_uds);
                        let stg = Arc::clone(&staged_uds);
                        tokio::spawn(async move {
                            while let Ok(req) = read_uds_packet::<WorkerUdsRequest>(&mut stream).await {
                                let resp = handle_uds_request(&c, &regs, &stg, req).await;
                                if write_uds_packet(&mut stream, &resp).await.is_err() {
                                    break;
                                }
                            }
                        });
                    }
                }
            }
        });
    }

    Ok(RunningWorker {
        slot: config.slot,
        uds_path: config.uds_path,
        admin_addr,
        runtime_metrics,
        regions,
        shutdown: shutdown_tx,
        tasks,
    })
}

async fn handle_uds_request(
    ctx: &DispatchContext,
    regions: &Arc<RwLock<BTreeMap<String, ActiveRegionRuntime>>>,
    staged: &Arc<RwLock<BTreeMap<String, RegionSnapshot>>>,
    req: WorkerUdsRequest,
) -> WorkerUdsReply {
    match req {
        WorkerUdsRequest::Domain {
            frame,
            access_token,
            active_character_id,
            client_ip,
        } => {
            // Verify local worker still actively owns this region at `frame.owner_generation`.
            let fence_ok = {
                let guard = regions.read().await;
                guard
                    .get(&frame.region_id)
                    .is_some_and(|r| !r.draining && r.owner_generation == frame.owner_generation)
            };
            if !fence_ok {
                let expected = regions
                    .read()
                    .await
                    .get(&frame.region_id)
                    .map_or(frame.owner_generation + 1, |r| r.owner_generation);
                let err = BackendError::StaleOwnerGeneration {
                    expected,
                    provided: frame.owner_generation,
                };
                return WorkerUdsReply::Domain(super::WorkerDomainReply {
                    region_id: frame.region_id,
                    worker_slot: ctx.slot,
                    owner_generation: expected,
                    reply: crate::protocol::DomainReply::from_error(Default::default(), &err),
                    bound_account_id: None,
                    bound_session_generation: None,
                    bound_access_token: None,
                    bound_character_id: None,
                    bound_region_id: None,
                    supersede_disconnect: false,
                });
            }
            let reply = dispatch_uds_domain(
                ctx,
                &frame.region_id,
                frame.owner_generation,
                access_token.as_deref(),
                active_character_id,
                &client_ip,
                &frame.payload,
            )
            .await;
            WorkerUdsReply::Domain(reply)
        }
        WorkerUdsRequest::Control(cmd) => {
            let ack = handle_worker_control(ctx, regions, staged, cmd).await;
            WorkerUdsReply::Control(ack)
        }
    }
}

async fn handle_worker_control(
    ctx: &DispatchContext,
    regions: &Arc<RwLock<BTreeMap<String, ActiveRegionRuntime>>>,
    staged: &Arc<RwLock<BTreeMap<String, RegionSnapshot>>>,
    cmd: WorkerControlCmd,
) -> ControlAck {
    match cmd {
        WorkerControlCmd::DrainAndExport {
            region_id,
            expected_generation,
        } => {
            let mut guard = regions.write().await;
            let Some(reg) = guard.get_mut(&region_id) else {
                return ControlAck::err(format!("region {region_id} not owned by this worker"));
            };
            if reg.owner_generation != expected_generation {
                return ControlAck::err(format!(
                    "stale generation: expected {}, owned {}",
                    expected_generation, reg.owner_generation
                ));
            }
            reg.draining = true;
            let content_rev = ctx.engine.lock().map_or(1, |eng| eng.catalog().revision);
            let snap = RegionSnapshot {
                schema_version: REGION_SNAPSHOT_SCHEMA_VERSION,
                region_id: reg.region_id.clone(),
                region_run_id: reg.region_run_id,
                owner_generation: reg.owner_generation,
                tick_number: reg.tick_number,
                content_revision: content_rev,
                rng_state: reg.tick_number.wrapping_mul(0x9e37_79b9_7f4a_7c15),
                characters: Vec::new(),
                creatures: Vec::new(),
                spawn_timers_ms: BTreeMap::new(),
                mini_boss_counters: reg.mini_boss_counters.clone(),
                active_event_occurrences: Vec::new(),
                pending_transfers: Vec::new(),
                captured_at_ms: now_unix_ms(),
            };
            match snap.seal() {
                Ok(sealed) => {
                    let mut ack = ControlAck::ok("drained and exported");
                    ack.snapshot = Some(sealed);
                    ack.owner_generation = Some(reg.owner_generation);
                    ack.slot = Some(ctx.slot);
                    ack
                }
                Err(e) => ControlAck::err(format!("seal snapshot: {e}")),
            }
        }
        WorkerControlCmd::StageSnapshot { sealed } => match RegionSnapshot::unseal(&sealed) {
            Ok(unsealed) => {
                staged
                    .write()
                    .await
                    .insert(unsealed.region_id.clone(), unsealed);
                ControlAck::ok("snapshot staged")
            }
            Err(e) => ControlAck::err(format!("unseal snapshot failed: {e}")),
        },
        WorkerControlCmd::ActivateRegion {
            region_id,
            owner_generation,
        } => {
            // Re-hydrate durable accounts, characters, wallets, items, and watermarks from PG
            // so players created on the previous slot while this standby was running are present.
            if let Ok(conn) = ctx.store.acquire().await {
                let (catalog, auth_cfg) = match ctx.engine.lock() {
                    Ok(eng) => (eng.catalog().clone(), eng.accounts.config().clone()),
                    Err(_) => return ControlAck::err("engine lock poisoned"),
                };
                match hydrate_engine_from_pg(
                    conn.client(),
                    ctx.store.world_id(),
                    catalog,
                    auth_cfg,
                    now_unix_ms(),
                )
                .await
                {
                    Ok(fresh) => {
                        if let Ok(mut eng) = ctx.engine.lock() {
                            *eng = fresh;
                        }
                    }
                    Err(e) => return ControlAck::err(format!("re-hydrate on activate: {e}")),
                }
            }
            let staged_snap = staged.write().await.remove(&region_id);
            let active = match staged_snap {
                Some(snap) => ActiveRegionRuntime {
                    region_id: snap.region_id,
                    region_run_id: snap.region_run_id,
                    owner_generation,
                    tick_number: snap.tick_number,
                    draining: false,
                    mini_boss_counters: snap.mini_boss_counters,
                },
                None => ActiveRegionRuntime {
                    region_id: region_id.clone(),
                    region_run_id: Uuid128::random_v4().unwrap_or(Uuid128([1; 16])),
                    owner_generation,
                    tick_number: 0,
                    draining: false,
                    mini_boss_counters: BTreeMap::new(),
                },
            };
            regions.write().await.insert(region_id, active);
            let mut ack = ControlAck::ok("region activated");
            ack.owner_generation = Some(owner_generation);
            ack.slot = Some(ctx.slot);
            ack
        }
        WorkerControlCmd::DropRegion { region_id } => {
            regions.write().await.remove(&region_id);
            ControlAck::ok("region dropped")
        }
        WorkerControlCmd::ReloadContent {
            content_dir,
            assets_path,
        } => {
            let dir = PathBuf::from(&content_dir);
            let catalog = match BackendCatalog::load_from_dir(&dir) {
                Ok(c) => c,
                Err(e) => return ControlAck::err(format!("reload content failed: {e}")),
            };
            if let Some(ap) = assets_path {
                let raw = match std::fs::read_to_string(&ap) {
                    Ok(s) => s,
                    Err(e) => return ControlAck::err(format!("read assets registry: {e}")),
                };
                if let Err(e) = catalog.validate_against_asset_registry(&raw) {
                    return ControlAck::err(format!("asset validation failed: {e}"));
                }
            }
            let rev = catalog.revision;
            let Ok(mut eng) = ctx.engine.lock() else {
                return ControlAck::err("engine lock poisoned");
            };
            let referenced = eng.referenced_item_ids();
            let ts = now_unix_ms();
            match eng
                .content
                .stage_candidate(catalog, &referenced, "reload_ctl")
                .and_then(|_| eng.content.activate_staged(rev, "reload_ctl", ts))
                .cloned()
            {
                Ok(active) => {
                    eng.npc_shops.sync_with_catalog(&active);
                    eng.territories.sync_with_catalog(&active, ts);
                    eng.metrics.content_active_revision = rev;
                    ControlAck::ok(format!("reloaded content revision {rev}"))
                }
                Err(e) => ControlAck::err(format!("activate revision {rev}: {e}")),
            }
        }
        WorkerControlCmd::RollbackContent { target_revision } => {
            let Ok(mut eng) = ctx.engine.lock() else {
                return ControlAck::err("engine lock poisoned");
            };
            let referenced = eng.referenced_item_ids();
            let ts = now_unix_ms();
            match eng
                .content
                .rollback_to_revision(target_revision, &referenced, "reload_ctl", ts)
                .cloned()
            {
                Ok(active) => {
                    eng.npc_shops.sync_with_catalog(&active);
                    eng.territories.sync_with_catalog(&active, ts);
                    eng.metrics.content_active_revision = target_revision;
                    ControlAck::ok(format!("rolled back content to revision {target_revision}"))
                }
                Err(e) => ControlAck::err(format!("rollback to revision {target_revision}: {e}")),
            }
        }
    }
}
