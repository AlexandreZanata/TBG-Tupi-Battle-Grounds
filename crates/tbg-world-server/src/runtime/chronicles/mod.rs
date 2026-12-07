//! Chronicles of the Frontier runtime (`ADR-0067`): resident journals driven by the shared
//! `tbg_world_backend::quests` engine (P-01), intents at the trust boundary, event hooks at the
//! authoritative sites, durable claims and deliveries, contracts, markers and private views.

mod catalog;
mod events;
mod hooks;
mod intents;
mod metrics;
mod resident;
mod settle;
mod tick;
mod view;

#[cfg(test)]
mod tests;

pub(crate) use catalog::ChroniclesRuntime;
pub(crate) use hooks::{market_events, operation_events, vault_events, workshop_events};
pub(crate) use metrics::ChronicleTotals;
pub(crate) use resident::ResidentChronicles;

use std::time::{SystemTime, UNIX_EPOCH};

/// Server wall-clock milliseconds; the engine never reads a clock itself (P-03).
pub(super) fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Server wall-clock seconds for contract periods (P-04).
pub(super) fn unix_s() -> u64 {
    unix_ms() / 1_000
}
