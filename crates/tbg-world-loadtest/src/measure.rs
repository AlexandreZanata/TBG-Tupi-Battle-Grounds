//! Aggregate bounded observations without publishing connection identities.

use serde::Serialize;
use tokio::time::Instant;

use crate::{Config, Distribution, MAX_SECONDS, Scenario};

#[derive(Debug, Default, Serialize)]
pub struct Totals {
    pub connection_attempts: u64,
    pub admitted: u64,
    pub reconnects: u64,
    pub admission_failures: u64,
    pub protocol_failures: u64,
    pub transport_failures: u64,
    pub timeout_failures: u64,
    pub slow_disconnects: u64,
    pub sent_application_bytes: u64,
    pub received_application_bytes: u64,
    /// ADR-0048: snapshot frames as received (mostly deltas) and the same views as full frames.
    pub snapshot_bytes: u64,
    pub full_snapshot_bytes: u64,
    pub snapshots: u64,
    pub capital_views: u64,
    pub forest_views: u64,
    pub moving_snapshots: u64,
    pub view_rows_max: usize,
    pub intents_sent: u64,
    pub intents_accepted: u64,
    pub intents_rejected: u64,
    pub passages: u64,
    pub confirmed_rewards: u64,
}

impl Totals {
    pub(crate) fn merge(&mut self, other: &Self) {
        self.connection_attempts += other.connection_attempts;
        self.admitted += other.admitted;
        self.reconnects += other.reconnects;
        self.admission_failures += other.admission_failures;
        self.protocol_failures += other.protocol_failures;
        self.transport_failures += other.transport_failures;
        self.timeout_failures += other.timeout_failures;
        self.slow_disconnects += other.slow_disconnects;
        self.sent_application_bytes += other.sent_application_bytes;
        self.received_application_bytes += other.received_application_bytes;
        self.snapshot_bytes += other.snapshot_bytes;
        self.full_snapshot_bytes += other.full_snapshot_bytes;
        self.snapshots += other.snapshots;
        self.capital_views += other.capital_views;
        self.forest_views += other.forest_views;
        self.moving_snapshots += other.moving_snapshots;
        self.view_rows_max = self.view_rows_max.max(other.view_rows_max);
        self.intents_sent += other.intents_sent;
        self.intents_accepted += other.intents_accepted;
        self.intents_rejected += other.intents_rejected;
        self.passages += other.passages;
        self.confirmed_rewards += other.confirmed_rewards;
    }
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub offered_clients: usize,
    pub requested_seconds: u64,
    pub seed: u64,
    pub scenario: Scenario,
    pub distribution: Distribution,
    pub measurements: Totals,
    pub downstream_application_bytes_per_second: Throughput,
}

impl Report {
    pub(crate) fn finish(config: &Config, measurements: Totals, mut windows: Vec<u64>) -> Self {
        windows.sort_unstable();
        let rank = |percentile: usize| {
            let index = (windows.len() * percentile).div_ceil(100).saturating_sub(1);
            windows.get(index).copied()
        };
        let throughput = Throughput {
            samples: windows.len(),
            p50: rank(50),
            p95: rank(95),
            p99: rank(99),
        };
        Self {
            offered_clients: config.clients,
            requested_seconds: config.duration.as_secs(),
            seed: config.seed,
            scenario: config.scenario,
            distribution: config.distribution,
            measurements,
            downstream_application_bytes_per_second: throughput,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Throughput {
    pub samples: usize,
    pub p50: Option<u64>,
    pub p95: Option<u64>,
    pub p99: Option<u64>,
}

#[derive(Default)]
pub(crate) struct Traffic {
    // At most MAX_SECONDS windows per connection. Start at the first complete
    // ready view, and include only entire windows inside the observed session.
    first: Option<Instant>,
    one_second_windows: Vec<u64>,
}

impl Traffic {
    pub fn begin(&mut self, time: Instant) {
        if self.first.is_none() {
            self.first = Some(time);
            self.one_second_windows.resize(MAX_SECONDS as usize, 0);
        }
    }

    pub fn observe(&mut self, time: Instant, bytes: u64) {
        if let Some(first) = self.first
            && let Some(total) = self
                .one_second_windows
                .get_mut(time.duration_since(first).as_secs() as usize)
        {
            *total += bytes;
        }
    }

    pub fn finish(self, time: Instant, samples: &mut Vec<u64>) {
        if let Some(first) = self.first {
            samples.extend(
                self.one_second_windows
                    .into_iter()
                    .take(time.duration_since(first).as_secs() as usize),
            );
        }
    }
}
