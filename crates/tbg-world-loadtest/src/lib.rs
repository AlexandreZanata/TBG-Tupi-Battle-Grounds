//! Local closed-scope workload delivered through the real Origins protocol.

#![forbid(unsafe_code)]

mod catalog;
mod config;
mod measure;
pub mod profiles;
mod route;
mod wire;

use std::{fmt, sync::Arc, time::Duration};

use tbg_world_core::content::Catalog;
use tokio::{
    task::JoinSet,
    time::{Instant, sleep_until},
};

pub use config::{Config, Credentials, Distribution, MAX_CLIENTS, MAX_SECONDS, Scenario};
pub use measure::{Report, Throughput, Totals};

use config::{RECONNECT_PAUSE, reconnect_offset};
use route::Route;
use wire::{Fault, Wire};

/// A single numeric loopback address shares 16 admissions per five seconds.
/// This pacing leaves room within the baseline policy without changing it.
pub(crate) const JOIN_INTERVAL: Duration = Duration::from_millis(350);
const ACTION_INTERVAL: Duration = Duration::from_millis(200);
const SLOW_READ_INTERVAL: Duration = Duration::from_millis(750);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RunError {
    Endpoint,
    Workload,
    Credential,
    Catalog,
    Task,
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Endpoint => "The endpoint requires a literal loopback IP and nonzero port.",
            Self::Workload => "Configure 1–25 clients and 1–60 seconds with sufficient time for paced admission. Split distribution requires spread.",
            Self::Credential => "Provide one distinct private file from issue --dev per client.",
            Self::Catalog => "The embedded gameplay catalog is invalid.",
            Self::Task => "A local workload worker stopped unexpectedly.",
        })
    }
}

impl std::error::Error for RunError {}

pub async fn run(config: Config, credentials: Credentials) -> Result<Report, RunError> {
    if credentials.0.len() != config.clients {
        return Err(RunError::Credential);
    }
    let catalog = Arc::new(catalog::load()?);
    let config = Arc::new(config);
    let start = Instant::now();
    let end = start + config.duration;
    let mut tasks = JoinSet::new();
    for (index, credential) in credentials.0.into_iter().enumerate() {
        let config = Arc::clone(&config);
        let catalog = Arc::clone(&catalog);
        tasks.spawn(async move { bot(&config, &catalog, index, credential, start, end).await });
    }
    let mut total = Totals::default();
    let mut windows = Vec::new();
    while let Some(result) = tasks.join_next().await {
        let (observations, mut bot_windows) = result.map_err(|_| RunError::Task)?;
        total.merge(&observations);
        windows.append(&mut bot_windows);
    }
    Ok(Report::finish(&config, total, windows))
}

async fn bot(
    config: &Config,
    catalog: &Catalog,
    index: usize,
    credential: [u8; 32],
    start: Instant,
    end: Instant,
) -> (Totals, Vec<u64>) {
    let mut totals = Totals::default();
    let mut windows = Vec::new();
    let offset = JOIN_INTERVAL * index as u32;
    let (departure, rejoin) = reconnect_times(config, start, end, offset);
    sleep_until(start + offset).await;
    let Some(mut wire) = join(config, catalog, credential, end, &mut totals).await else {
        return (totals, windows);
    };
    let welcome = wire.welcome;
    let mut route = Route::new(config.scenario, config.distribution, index, config.seed);
    let slow = config.scenario == Scenario::SlowReader && index.is_multiple_of(4);
    play(
        &mut wire,
        catalog,
        &mut route,
        slow,
        departure,
        &mut totals,
        &mut windows,
    )
    .await;
    if let Some(rejoin) = rejoin {
        sleep_until(rejoin).await;
        if let Some(mut wire) = join(config, catalog, credential, end, &mut totals).await {
            if welcome.zip(wire.welcome).is_some_and(|(old, new)| {
                old.character_id == new.character_id
                    && old.world_id == new.world_id
                    && old.session_generation < new.session_generation
            }) {
                totals.reconnects += 1;
                play(
                    &mut wire,
                    catalog,
                    &mut route,
                    slow,
                    end,
                    &mut totals,
                    &mut windows,
                )
                .await;
            } else {
                totals.protocol_failures += 1;
                wire.close().await;
            }
        }
    }
    (totals, windows)
}

fn reconnect_times(
    config: &Config,
    start: Instant,
    end: Instant,
    offset: Duration,
) -> (Instant, Option<Instant>) {
    // Finish the initial admission round before starting a second paced round.
    // Keep a full reset window even when most clients join quickly.
    if config.scenario == Scenario::Reconnect {
        let rejoin = start + reconnect_offset(config.clients) + offset;
        (rejoin - RECONNECT_PAUSE, Some(rejoin))
    } else {
        (end, None)
    }
}

async fn join(
    config: &Config,
    catalog: &Catalog,
    credential: [u8; 32],
    end: Instant,
    totals: &mut Totals,
) -> Option<Wire> {
    totals.connection_attempts += 1;
    match Wire::connect(config.endpoint, catalog, credential, end, totals).await {
        Ok(wire) => {
            totals.admitted += 1;
            Some(wire)
        }
        Err(error) => {
            error.count(totals);
            None
        }
    }
}

async fn play(
    wire: &mut Wire,
    catalog: &Catalog,
    route: &mut Route,
    slow: bool,
    end: Instant,
    totals: &mut Totals,
    windows: &mut Vec<u64>,
) {
    let result = active(wire, catalog, route, slow, end, totals).await;
    std::mem::take(&mut wire.traffic).finish(Instant::now(), windows);
    if let Err(error) = result {
        if slow && error == Fault::Transport {
            totals.slow_disconnects += 1;
        } else {
            error.count(totals);
        }
    }
    wire.close().await;
}

async fn active(
    wire: &mut Wire,
    catalog: &Catalog,
    route: &mut Route,
    slow: bool,
    end: Instant,
    totals: &mut Totals,
) -> Result<(), Fault> {
    let mut action_at = Instant::now();
    loop {
        if Instant::now() >= end {
            return Ok(());
        }
        if slow {
            // Read a single bounded frame per interval. Healthy peers in this
            // scenario continue normal draining and sending movement.
            sleep_until((Instant::now() + SLOW_READ_INTERVAL).min(end)).await;
        }
        tokio::select! {
            biased;
            _ = sleep_until(end) => return Ok(()),
            packet = wire.read() => wire.accept(packet?, catalog, end, totals).await?,
            _ = sleep_until(action_at), if !slow => {
                wire.act(route, catalog, end, totals).await?;
                action_at = Instant::now() + ACTION_INTERVAL;
            }
        }
    }
}
