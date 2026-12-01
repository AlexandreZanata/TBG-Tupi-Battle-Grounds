//! Restricted administrative CLI for TBG Origins backend operations (`BE019`).
#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use tbg_world_backend::capacity::{CapacityBenchConfig, run_local_capacity_benchmark};
use tbg_world_backend::content::BackendCatalog;
use tbg_world_backend::content_ops::{publish_content_migrator, rollback_content_migrator};
use tbg_world_backend::cutover::{CutoverOptions, run_cutover};
use tbg_world_backend::ids::hex_encode;
use tbg_world_backend::persistence::{
    BACKEND_MIGRATIONS, apply_backend_migrations, migration_checksum,
};
use tbg_world_backend::rolling_deploy::WorkerSlot;
use tbg_world_backend::runtime_wire::rolling_controller::{
    RollingControllerConfig, recover_rolling_deploy, run_rolling_deploy,
};

/// Same variable `tbg-world-server migrate` reads for the migrator role.
const MIGRATOR_URL_VAR: &str = "TBG_ORIGINS_MIGRATOR_URL";

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_usage();
        return ExitCode::FAILURE;
    }

    match args[1].as_str() {
        "validate-content" => cmd_validate_content(&args[2..]),
        "list-migrations" => cmd_list_migrations(),
        "migrate" => cmd_migrate(&args[2..]).await,
        "cutover" => cmd_cutover(&args[2..]).await,
        "rolling-deploy" => cmd_rolling_deploy(&args[2..]).await,
        "publish-content" => cmd_publish_content(&args[2..]).await,
        "rollback-content" => cmd_rollback_content(&args[2..]).await,
        "capacity-bench" => cmd_capacity_bench(&args[2..]),
        "--help" | "-h" | "help" => {
            print_usage();
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("Unknown subcommand: {other}");
            print_usage();
            ExitCode::FAILURE
        }
    }
}

fn print_usage() {
    println!(
        "tbg-backend-admin <subcommand>\n\
         Subcommands:\n\
         \x20 validate-content --content <dir> [--world-content <dir>] [--assets <registry.json>]\n\
         \x20 list-migrations\n\
         \x20 migrate   (connects with {MIGRATOR_URL_VAR}; never pass the URL on the command line)\n\
         \x20 cutover --dry-run|--apply [--content <dir>] [--world-id 1] [--provision-bots 0]\n\
         \x20 rolling-deploy --from a|b --to a|b --uds-dir <dir> --candidate-admin <127.0.0.1:PORT> [--world-id 1] [--recover] [--rollback]\n\
         \x20 publish-content --content <dir> --assets <registry.json> --reason <text> [--actor <id>] [--worker-uds <path>...]\n\
         \x20 rollback-content --to-revision <N> --reason <text> [--actor <id>] [--worker-uds <path>...]\n\
         \x20 capacity-bench --content <dir> [--regions 20] [--players-per-region 50] [--ticks 100]"
    );
}

fn find_flag(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn find_all_flags(args: &[String], flag: &str) -> Vec<PathBuf> {
    args.windows(2)
        .filter(|w| w[0] == flag)
        .map(|w| PathBuf::from(&w[1]))
        .collect()
}

async fn connect_migrator_env() -> Result<tokio_postgres::Client, String> {
    let db_url = env::var(MIGRATOR_URL_VAR).map_err(|_| format!("set {MIGRATOR_URL_VAR}"))?;
    if db_url.is_empty() {
        return Err(format!("set {MIGRATOR_URL_VAR}"));
    }
    let config = db_url
        .parse::<tokio_postgres::Config>()
        .map_err(|_| format!("{MIGRATOR_URL_VAR} is not a valid PostgreSQL connection string"))?;
    let (client, connection) = config
        .connect(tokio_postgres::NoTls)
        .await
        .map_err(|e| format!("postgres connect failed: {e}"))?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    Ok(client)
}

fn cmd_validate_content(args: &[String]) -> ExitCode {
    let content_dir = find_flag(args, "--content")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("content/backend"));
    let catalog = match BackendCatalog::load_from_dir(&content_dir) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ERROR content validation failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "OK content bundle valid: revision={} sha256={} items={} abilities={} creatures={} loot_tables={} shops={} recipes={} quests={} events={} territories={}",
        catalog.revision,
        hex_encode(&catalog.bundle_sha256),
        catalog.items.len(),
        catalog.abilities.len(),
        catalog.creatures.len(),
        catalog.loot_tables.len(),
        catalog.shops.len(),
        catalog.recipes.len(),
        catalog.quests.len(),
        catalog.events.len(),
        catalog.territories.len(),
    );

    let assets_raw = if let Some(assets_path) = find_flag(args, "--assets") {
        match fs::read_to_string(&assets_path) {
            Ok(s) => Some((assets_path, s)),
            Err(e) => {
                eprintln!("ERROR read assets registry {assets_path}: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        None
    };

    if let Some(world_dir) = find_flag(args, "--world-content") {
        match catalog.validate_against_world_and_assets(
            &PathBuf::from(&world_dir),
            assets_raw.as_ref().map(|(_, s)| s.as_str()),
        ) {
            Ok(report) => println!(
                "OK world/backend/asset cross-validation passed (regions={} species={} weapons={} asset_refs={})",
                report.regions_verified,
                report.world_species_verified,
                report.world_weapons_verified,
                report.asset_refs_verified,
            ),
            Err(e) => {
                eprintln!("ERROR world/backend cross-validation failed: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else if let Some((assets_path, raw)) = assets_raw {
        match catalog.validate_against_asset_registry(&raw) {
            Ok(checked) => println!(
                "OK visual_asset_id cross-validation passed ({checked} references verified against {assets_path})"
            ),
            Err(e) => {
                eprintln!("ERROR asset registry cross-validation failed: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}

fn cmd_list_migrations() -> ExitCode {
    for mig in BACKEND_MIGRATIONS {
        println!(
            "version={} name={} sha256={}",
            mig.version,
            mig.name,
            hex_encode(&migration_checksum(mig))
        );
    }
    ExitCode::SUCCESS
}

/// The URL carries a credential, so it comes from the environment (as for
/// `tbg-world-server migrate`), never from argv, and is never printed.
async fn cmd_migrate(args: &[String]) -> ExitCode {
    if !args.is_empty() {
        eprintln!("ERROR migrate takes no arguments; set {MIGRATOR_URL_VAR} instead");
        return ExitCode::FAILURE;
    }
    let db_url = match env::var(MIGRATOR_URL_VAR) {
        Ok(url) if !url.is_empty() => url,
        Ok(_) | Err(env::VarError::NotPresent) => {
            eprintln!("ERROR set {MIGRATOR_URL_VAR}");
            return ExitCode::FAILURE;
        }
        Err(env::VarError::NotUnicode(_)) => {
            eprintln!("ERROR {MIGRATOR_URL_VAR} must be UTF-8");
            return ExitCode::FAILURE;
        }
    };
    // Parse errors may quote fragments of the URL, so they are not printed.
    let Ok(config) = db_url.parse::<tokio_postgres::Config>() else {
        eprintln!("ERROR {MIGRATOR_URL_VAR} is not a valid PostgreSQL connection string");
        return ExitCode::FAILURE;
    };
    let (mut client, connection) = match config.connect(tokio_postgres::NoTls).await {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("ERROR postgres connect failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    tokio::spawn(async move {
        let _ = connection.await;
    });
    match apply_backend_migrations(&mut client).await {
        Ok(applied) => {
            println!("OK backend migrations verified (newly applied: {applied:?})");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ERROR backend migrations failed: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn cmd_cutover(args: &[String]) -> ExitCode {
    let apply = args.iter().any(|a| a == "--apply");
    let dry_run = args.iter().any(|a| a == "--dry-run");
    if apply == dry_run {
        eprintln!("ERROR specify exactly one of --dry-run or --apply");
        return ExitCode::FAILURE;
    }
    let content_dir = find_flag(args, "--content")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("content/backend"));
    let world_id = find_flag(args, "--world-id")
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let provision_bots = find_flag(args, "--provision-bots")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let catalog = match BackendCatalog::load_from_dir(&content_dir) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ERROR load catalog: {e}");
            return ExitCode::FAILURE;
        }
    };
    let db_url = match env::var(MIGRATOR_URL_VAR) {
        Ok(url) if !url.is_empty() => url,
        _ => {
            eprintln!("ERROR set {MIGRATOR_URL_VAR}");
            return ExitCode::FAILURE;
        }
    };
    let Ok(config) = db_url.parse::<tokio_postgres::Config>() else {
        eprintln!("ERROR {MIGRATOR_URL_VAR} is not a valid PostgreSQL connection string");
        return ExitCode::FAILURE;
    };
    let (mut client, connection) = match config.connect(tokio_postgres::NoTls).await {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("ERROR postgres connect failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    tokio::spawn(async move {
        let _ = connection.await;
    });
    let opts = CutoverOptions {
        world_id,
        apply,
        provision_bots,
        ..CutoverOptions::default()
    };
    match run_cutover(&mut client, &catalog, &opts).await {
        Ok(report) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_else(|_| format!("{report:?}"))
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ERROR cutover failed: {e}");
            ExitCode::FAILURE
        }
    }
}

fn parse_slot(raw: &str) -> Result<WorkerSlot, String> {
    match raw {
        "a" | "A" | "worker-a" => Ok(WorkerSlot::A),
        "b" | "B" | "worker-b" => Ok(WorkerSlot::B),
        other => Err(format!(
            "invalid worker slot '{other}'; expected 'a' or 'b'"
        )),
    }
}

async fn cmd_rolling_deploy(args: &[String]) -> ExitCode {
    let db_url = match env::var("TBG_ORIGINS_DB_URL").or_else(|_| env::var(MIGRATOR_URL_VAR)) {
        Ok(url) if !url.is_empty() => url,
        _ => {
            eprintln!("ERROR set TBG_ORIGINS_DB_URL (or {MIGRATOR_URL_VAR})");
            return ExitCode::FAILURE;
        }
    };
    let world_id = find_flag(args, "--world-id")
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let uds_dir = find_flag(args, "--uds-dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run/tbg-origins"));

    if args.iter().any(|a| a == "--recover") {
        return match recover_rolling_deploy(&db_url, world_id, &uds_dir).await {
            Ok(Some(report)) => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).unwrap_or_else(|_| format!("{report:?}"))
                );
                ExitCode::SUCCESS
            }
            Ok(None) => {
                println!("{{\"recovered\":false,\"detail\":\"no open deployment journal\"}}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("ERROR rolling-deploy recover failed: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let from_raw = match find_flag(args, "--from") {
        Some(v) => v,
        None => {
            eprintln!("ERROR rolling-deploy requires --from a|b and --to a|b");
            return ExitCode::FAILURE;
        }
    };
    let to_raw = match find_flag(args, "--to") {
        Some(v) => v,
        None => {
            eprintln!("ERROR rolling-deploy requires --from a|b and --to a|b");
            return ExitCode::FAILURE;
        }
    };
    let (mut from_slot, mut to_slot) = match (parse_slot(&from_raw), parse_slot(&to_raw)) {
        (Ok(f), Ok(t)) => (f, t),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("ERROR {e}");
            return ExitCode::FAILURE;
        }
    };
    if args.iter().any(|a| a == "--rollback") {
        std::mem::swap(&mut from_slot, &mut to_slot);
    }
    let default_admin = match to_slot {
        WorkerSlot::A => "127.0.0.1:8790",
        WorkerSlot::B => "127.0.0.1:8791",
    };
    let candidate_admin_addr: SocketAddr = match find_flag(args, "--candidate-admin")
        .unwrap_or_else(|| default_admin.into())
        .parse()
    {
        Ok(addr) => addr,
        Err(e) => {
            eprintln!("ERROR invalid --candidate-admin: {e}");
            return ExitCode::FAILURE;
        }
    };
    let cfg = RollingControllerConfig {
        db_dsn: db_url,
        world_id,
        uds_dir,
        candidate_admin_addr,
        from_slot,
        to_slot,
        readiness_timeout: Duration::from_secs(30),
    };
    match run_rolling_deploy(&cfg).await {
        Ok(report) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_else(|_| format!("{report:?}"))
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ERROR rolling-deploy failed: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn cmd_publish_content(args: &[String]) -> ExitCode {
    let content_dir = find_flag(args, "--content")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("content/backend"));
    let assets_path = find_flag(args, "--assets")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("assets/registry.json"));
    let actor = find_flag(args, "--actor").unwrap_or_else(|| "admin_cli".into());
    let Some(reason) = find_flag(args, "--reason") else {
        eprintln!("ERROR publish-content requires --reason <text>");
        return ExitCode::FAILURE;
    };
    let worker_uds = find_all_flags(args, "--worker-uds");
    let mut client = match connect_migrator_env().await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ERROR {e}");
            return ExitCode::FAILURE;
        }
    };
    match publish_content_migrator(
        &mut client,
        &content_dir,
        &assets_path,
        &actor,
        &reason,
        &worker_uds,
    )
    .await
    {
        Ok(report) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_else(|_| format!("{report:?}"))
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ERROR publish-content failed: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn cmd_rollback_content(args: &[String]) -> ExitCode {
    let Some(target_rev) = find_flag(args, "--to-revision").and_then(|s| s.parse::<u32>().ok())
    else {
        eprintln!("ERROR rollback-content requires --to-revision <N>");
        return ExitCode::FAILURE;
    };
    let actor = find_flag(args, "--actor").unwrap_or_else(|| "admin_cli".into());
    let Some(reason) = find_flag(args, "--reason") else {
        eprintln!("ERROR rollback-content requires --reason <text>");
        return ExitCode::FAILURE;
    };
    let worker_uds = find_all_flags(args, "--worker-uds");
    let mut client = match connect_migrator_env().await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ERROR {e}");
            return ExitCode::FAILURE;
        }
    };
    match rollback_content_migrator(&mut client, target_rev, &actor, &reason, &worker_uds).await {
        Ok(report) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_else(|_| format!("{report:?}"))
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ERROR rollback-content failed: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_capacity_bench(args: &[String]) -> ExitCode {
    let content_dir = find_flag(args, "--content")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("content/backend"));
    let regions = find_flag(args, "--regions")
        .and_then(|s| s.parse().ok())
        .unwrap_or(20);
    let players_per_region = find_flag(args, "--players-per-region")
        .and_then(|s| s.parse().ok())
        .unwrap_or(50);
    let ticks = find_flag(args, "--ticks")
        .and_then(|s| s.parse().ok())
        .unwrap_or(100);
    let catalog = match BackendCatalog::load_from_dir(&content_dir) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ERROR load catalog: {e}");
            return ExitCode::FAILURE;
        }
    };
    let cfg = CapacityBenchConfig {
        region_count: regions,
        players_per_region,
        simulation_ticks: ticks,
        aoi_cell_size_cm: 800,
    };
    match run_local_capacity_benchmark(catalog, cfg) {
        Ok(report) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_else(|_| format!("{report:?}"))
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ERROR capacity benchmark failed: {e}");
            ExitCode::FAILURE
        }
    }
}
