//! Command line for migrations, operator-issued credentials and gameplay.
//!
//! `--dev` is the local development mode; `--preview` is the protected
//! preview behind the host's TLS proxy (ADR-0023). Both admit only holders
//! of a credential the operator issued on the host.

mod roles_cli;

use std::{
    env,
    error::Error,
    ffi::{OsStr, OsString},
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};

use tbg_world_core::content::CatalogDigest;
use tbg_world_server::{
    ServerConfig, load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose},
    start,
};

const USAGE: &str = "Usage: tbg-world-server migrate | rebind-catalog OLD_DIGEST_HEX | economy 24h|7d|all | merchants 24h|7d|all | merchant-fund MERCHANT COINS KEY REASON | merchant-restock MERCHANT ITEM QUANTITY KEY | serve [--dev | --preview] | issue --dev|--preview TOKEN_FILE | --role gateway|worker [OPTIONS]";
const CREDENTIAL_LIFETIME: Duration = Duration::from_secs(24 * 60 * 60);
type CommandResult = Result<(), Box<dyn Error>>;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_target(false)
        .with_max_level(tracing::Level::INFO)
        .with_writer(io::stderr)
        .init();
    let args: Vec<_> = env::args_os().skip(1).collect();
    match command(&args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn command(args: &[OsString]) -> CommandResult {
    if args.first().is_some_and(|a| a == "--role") {
        return roles_cli::run_role_command(args).await;
    }
    match args {
        [command] if command == "migrate" => migrate().await,
        [command, expected] if command == "rebind-catalog" => rebind_catalog(expected).await,
        [command, period] if command == "economy" => economy(period).await,
        [command, period] if command == "merchants" => merchants(period).await,
        [command, merchant, coins, key, reason] if command == "merchant-fund" => {
            merchant_fund([merchant, coins, key, reason]).await
        }
        [command, merchant, item, quantity, key] if command == "merchant-restock" => {
            merchant_restock([merchant, item, quantity, key]).await
        }
        [command] if command == "serve" => serve(Mode::Closed).await,
        [command, mode] if command == "serve" && mode == "--dev" => serve(Mode::Development).await,
        [command, mode] if command == "serve" && mode == "--preview" => serve(Mode::Preview).await,
        [command, mode, path] if command == "issue" && (mode == "--dev" || mode == "--preview") => {
            issue(Path::new(path)).await
        }
        [help] if help == "--help" => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

async fn migrate() -> CommandResult {
    let database = database_config("TBG_ORIGINS_MIGRATOR_URL", DatabasePurpose::Migrate)?;
    let root = content_root();
    let catalog = tbg_world_server::load_catalog_for_migration(&root)?;
    Database::migrate(&database, &catalog).await?;
    // The rollout first migrates against the previous digest, before rebinding the world.
    // Revision 12 introduced physical loot and is the first bundle to have hunting rules.
    if catalog.revision() >= 12 {
        Database::prepare_hunting(&database, &root).await?;
    }
    tracing::info!("Origins migrations and catalog mapping confirmed");
    Ok(())
}

/// ADR-0036: print the operator's Tupi Coins report for `24h`, `7d` or `all`.
async fn economy(period: &OsStr) -> CommandResult {
    let window = period
        .to_str()
        .and_then(tbg_world_server::persistence::report_window)
        .ok_or("economy expects 24h, 7d or all")?;
    let database = database_config("TBG_ORIGINS_MIGRATOR_URL", DatabasePurpose::Migrate)?;
    let report = Database::economy_report(&database, window).await?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

/// ECO02: the operator's merchant report for `24h`, `7d` or `all`.
async fn merchants(period: &OsStr) -> CommandResult {
    let window = period
        .to_str()
        .and_then(tbg_world_server::persistence::report_window)
        .ok_or("merchants expects 24h, 7d or all")?;
    let database = database_config("TBG_ORIGINS_MIGRATOR_URL", DatabasePurpose::Migrate)?;
    let report = Database::merchant_report(&database, window).await?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn text(value: &OsString) -> Result<&str, &'static str> {
    value.to_str().ok_or("arguments must be UTF-8")
}

/// ECO02: fund a merchant treasury once per key, within the `merchant_funding` cap.
async fn merchant_fund([merchant, coins, key, reason]: [&OsString; 4]) -> CommandResult {
    let coins: i64 = text(coins)?.parse()?;
    let database = database_config("TBG_ORIGINS_MIGRATOR_URL", DatabasePurpose::Migrate)?;
    let applied =
        Database::fund_merchant(&database, text(merchant)?, coins, text(key)?, text(reason)?)
            .await?;
    println!("{}", if applied { "funded" } else { "already funded" });
    Ok(())
}

/// ECO02: add goods to a merchant stock once per key, never above its maximum.
async fn merchant_restock([merchant, item, quantity, key]: [&OsString; 4]) -> CommandResult {
    let quantity: i32 = text(quantity)?.parse()?;
    let database = database_config("TBG_ORIGINS_MIGRATOR_URL", DatabasePurpose::Migrate)?;
    let applied = Database::restock_merchant(
        &database,
        text(merchant)?,
        text(item)?,
        quantity,
        text(key)?,
    )
    .await?;
    println!(
        "{}",
        if applied {
            "restocked"
        } else {
            "already restocked"
        }
    );
    Ok(())
}

async fn rebind_catalog(expected: &OsStr) -> CommandResult {
    let expected = parse_catalog_digest(expected)?;
    let database = database_config("TBG_ORIGINS_MIGRATOR_URL", DatabasePurpose::Migrate)?;
    let replacement = load_catalog(&content_root())?;
    Database::rebind_catalog(&database, expected, &replacement).await?;
    tracing::info!("Stored Origins catalog mapping rebind confirmed");
    Ok(())
}

fn parse_catalog_digest(value: &OsStr) -> Result<CatalogDigest, Box<dyn Error>> {
    let text = value
        .to_str()
        .filter(|text| text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or("OLD_DIGEST_HEX must contain exactly 64 hexadecimal characters")?;
    let mut digest = [0; 32];
    for (index, byte) in digest.iter_mut().enumerate() {
        let digit = index * 2;
        *byte = u8::from_str_radix(&text[digit..digit + 2], 16)?;
    }
    Ok(digest)
}

#[derive(Clone, Copy, Debug)]
enum Mode {
    Closed,
    Development,
    Preview,
}

async fn serve(mode: Mode) -> CommandResult {
    let config = server_config(!matches!(mode, Mode::Closed))?;
    let config = if matches!(mode, Mode::Preview) {
        config.with_preview()
    } else {
        config
    };
    #[cfg(unix)]
    let config = match (
        std::env::var_os("TBG_EDGE_RUNTIME_SOCKET"),
        std::env::var_os("TBG_HANDOFF_IMAGE"),
        std::env::var("TBG_HANDOFF_RESTORE").ok().as_deref(),
    ) {
        (None, None, None) => config,
        (Some(socket), Some(image), flag @ (None | Some("0") | Some("1"))) => {
            config.with_handoff(socket.into(), image.into(), flag == Some("1"))?
        }
        _ => return Err("incomplete hot handoff configuration".into()),
    };
    let database = database_config("TBG_ORIGINS_DB_URL", DatabasePurpose::Runtime)?;
    let catalog = load_catalog(&content_root())?;
    let service = start(config, &database, catalog).await?;
    tracing::info!(mode = ?mode, "Origins service ready");
    let report = service.run_until(shutdown_signal()).await?;
    tracing::info!(
        clean = report.clean,
        unconfirmed_checkpoints = ?report.unconfirmed_checkpoints,
        unconfirmed_transfers = ?report.unconfirmed_transfers,
        unconfirmed_rewards = ?report.unconfirmed_rewards,
        "Origins shutdown finished"
    );
    if !report.clean {
        return Err("Origins shutdown did not confirm all pending work".into());
    }
    Ok(())
}

async fn issue(path: &Path) -> CommandResult {
    server_config(true)?;
    let config = database_config("TBG_ORIGINS_DB_URL", DatabasePurpose::Runtime)?;
    let catalog = load_catalog(&content_root())?;
    let database = Database::open(&config, &catalog).await?;
    let mut token = [0; 32];
    getrandom::fill(&mut token).map_err(|_| "OS credential randomness unavailable")?;

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut output = options
        .open(path)
        .map_err(|_| "credential file could not be created")?;
    if let Err(error) = database.issue_credential(&token, CREDENTIAL_LIFETIME).await {
        drop(output);
        let _ = fs::remove_file(path);
        return Err(error.into());
    }
    if write_token(&mut output, &token).is_err() {
        drop(output);
        let _ = fs::remove_file(path);
        if database.revoke_credential(&token).await.is_err() {
            return Err("credential file write and revocation could not be confirmed".into());
        }
        return Err("credential file write failed and the credential was revoked".into());
    }
    tracing::info!("Credential written to the requested local file");
    Ok(())
}

fn write_token(output: &mut fs::File, token: &[u8; 32]) -> io::Result<()> {
    for byte in token {
        write!(output, "{byte:02x}")?;
    }
    writeln!(output)?;
    output.sync_all()
}

fn server_config(dev: bool) -> Result<ServerConfig, Box<dyn Error>> {
    let gameplay = variable("TBG_ORIGINS_GAME_BIND")?.unwrap_or_else(|| "127.0.0.1:8787".into());
    let operations = variable("TBG_ORIGINS_OPS_BIND")?.unwrap_or_else(|| "127.0.0.1:8788".into());
    let origin = variable("TBG_ORIGINS_BROWSER_ORIGIN")?.filter(|value| !value.is_empty());
    Ok(ServerConfig::new(
        gameplay.parse()?,
        operations.parse()?,
        dev,
        origin,
    )?)
}

fn database_config(
    variable_name: &'static str,
    purpose: DatabasePurpose,
) -> Result<DatabaseConfig, Box<dyn Error>> {
    let url = variable(variable_name)?.ok_or_else(|| format!("Set {variable_name}"))?;
    Ok(DatabaseConfig::parse(&url, purpose)?)
}

fn variable(name: &'static str) -> Result<Option<String>, Box<dyn Error>> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => Err(format!("{name} must be UTF-8").into()),
    }
}

fn content_root() -> PathBuf {
    env::var_os("TBG_ORIGINS_CONTENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("content"))
}

async fn shutdown_signal() {
    #[cfg(unix)]
    if let Ok(mut terminate) =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
    {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {},
            _ = terminate.recv() => {},
        }
        return;
    }
    let _ = tokio::signal::ctrl_c().await;
}
