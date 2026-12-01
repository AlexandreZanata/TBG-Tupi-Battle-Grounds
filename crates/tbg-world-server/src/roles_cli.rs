//! `--role gateway` and `--role worker` CLI runners wired into `tbg-world-server` (`BE24` §6, `BE25` F5).

use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::net::SocketAddr;
use std::path::PathBuf;

use tbg_world_backend::accounts::AuthConfig;
use tbg_world_backend::admin::load_operator_tokens_file;
use tbg_world_backend::ids::WorldId;
use tbg_world_backend::rolling_deploy::WorkerSlot;
use tbg_world_backend::runtime_wire::gateway::{GatewayConfig, start_gateway};
use tbg_world_backend::runtime_wire::worker::{WorkerConfig, start_worker};

const ROLE_USAGE: &str = "Usage:
  tbg-world-server --role gateway [--listen 127.0.0.1:8797] [--metrics-listen 127.0.0.1:8789] [--uds-dir /run/tbg-origins] [--world-id 1] [--default-region capital]
  tbg-world-server --role worker --slot a|b [--uds /run/tbg-origins/worker-{a,b}.sock] [--admin-listen 127.0.0.1:8790|8791] [--content content/backend] [--world-id 1] [--admin-tokens-file <path>]";

/// Dispatches `tbg-world-server --role gateway|worker ...`.
pub async fn run_role_command(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let str_args: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let role = find_flag(&str_args, "--role").ok_or(ROLE_USAGE)?;
    match role.as_str() {
        "gateway" => run_gateway(&str_args).await,
        "worker" => run_worker(&str_args).await,
        other => Err(format!("unknown --role '{other}'\n{ROLE_USAGE}").into()),
    }
}

async fn run_gateway(args: &[String]) -> Result<(), Box<dyn Error>> {
    let listen: SocketAddr = find_flag(args, "--listen")
        .or_else(|| env::var("TBG_ORIGINS_GATEWAY_BIND").ok())
        .unwrap_or_else(|| "127.0.0.1:8797".into())
        .parse()?;
    let metrics_listen: SocketAddr = find_flag(args, "--metrics-listen")
        .or_else(|| env::var("TBG_ORIGINS_GATEWAY_METRICS_BIND").ok())
        .unwrap_or_else(|| "127.0.0.1:8789".into())
        .parse()?;
    let uds_dir = PathBuf::from(
        find_flag(args, "--uds-dir")
            .or_else(|| env::var("TBG_ORIGINS_UDS_DIR").ok())
            .unwrap_or_else(|| "/run/tbg-origins".into()),
    );
    let world_id: WorldId = find_flag(args, "--world-id")
        .or_else(|| env::var("TBG_ORIGINS_WORLD_ID").ok())
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let default_region = find_flag(args, "--default-region")
        .or_else(|| env::var("TBG_ORIGINS_DEFAULT_REGION").ok())
        .unwrap_or_else(|| "capital".into());
    let db_dsn = require_db_url("--role gateway")?;

    let cfg = GatewayConfig {
        listen,
        metrics_listen,
        uds_dir,
        world_id,
        db_dsn,
        default_region,
    };
    let gw = start_gateway(cfg).await?;
    tracing::info!(
        listen = %gw.listen_addr,
        metrics_listen = %gw.metrics_addr,
        "TBG Origins persistent Gateway ready"
    );
    super::shutdown_signal().await;
    gw.shutdown().await;
    tracing::info!("TBG Origins persistent Gateway stopped");
    Ok(())
}

async fn run_worker(args: &[String]) -> Result<(), Box<dyn Error>> {
    let slot_str = find_flag(args, "--slot")
        .or_else(|| env::var("TBG_ORIGINS_WORKER_SLOT").ok())
        .ok_or("worker requires --slot a|b")?;
    let (slot, default_uds, default_admin) = match slot_str.as_str() {
        "a" | "A" => (
            WorkerSlot::A,
            "/run/tbg-origins/worker-a.sock",
            "127.0.0.1:8790",
        ),
        "b" | "B" => (
            WorkerSlot::B,
            "/run/tbg-origins/worker-b.sock",
            "127.0.0.1:8791",
        ),
        other => return Err(format!("invalid --slot '{other}'; expected 'a' or 'b'").into()),
    };
    let uds_path = PathBuf::from(
        find_flag(args, "--uds")
            .or_else(|| env::var("TBG_ORIGINS_WORKER_UDS").ok())
            .unwrap_or_else(|| default_uds.into()),
    );
    let admin_listen: SocketAddr = find_flag(args, "--admin-listen")
        .or_else(|| env::var("TBG_ORIGINS_ADMIN_BIND").ok())
        .unwrap_or_else(|| default_admin.into())
        .parse()?;
    let content_dir = PathBuf::from(
        find_flag(args, "--content")
            .or_else(|| env::var("TBG_ORIGINS_BACKEND_CONTENT_DIR").ok())
            .unwrap_or_else(|| "content/backend".into()),
    );
    let world_id: WorldId = find_flag(args, "--world-id")
        .or_else(|| env::var("TBG_ORIGINS_WORLD_ID").ok())
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let admin_tokens_file = find_flag(args, "--admin-tokens-file")
        .or_else(|| {
            env::var("TBG_ORIGINS_ADMIN_TOKENS_FILE")
                .ok()
                .filter(|v| !v.is_empty())
        })
        .map(PathBuf::from);
    let admin_state_operators = match admin_tokens_file {
        Some(path) => load_operator_tokens_file(&path)?
            .into_iter()
            .map(|spec| (spec.token, spec.actor_id, spec.role))
            .collect(),
        None => Vec::new(),
    };
    let db_dsn = require_db_url("--role worker")?;

    let cfg = WorkerConfig {
        slot,
        uds_path,
        admin_listen,
        content_dir,
        world_id,
        db_dsn,
        auth_config: AuthConfig::production(),
        admin_state_operators,
    };
    let worker = start_worker(cfg).await?;
    let slot_label = worker.slot.worker_id();
    tracing::info!(
        slot = slot_label,
        admin_listen = %worker.admin_addr,
        "TBG Origins persistent Worker ready"
    );
    super::shutdown_signal().await;
    worker.shutdown().await;
    tracing::info!(slot = slot_label, "TBG Origins persistent Worker stopped");
    Ok(())
}

fn require_db_url(context: &str) -> Result<String, Box<dyn Error>> {
    let url = env::var("TBG_ORIGINS_DB_URL")
        .map_err(|_| format!("Set TBG_ORIGINS_DB_URL for {context}"))?;
    if url.is_empty() {
        return Err(format!("TBG_ORIGINS_DB_URL must not be empty for {context}").into());
    }
    Ok(url)
}

fn find_flag(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}
