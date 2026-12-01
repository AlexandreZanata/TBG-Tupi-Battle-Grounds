//! Live operational metrics snapshots and transaction latency sampling (`BE025`).

use crate::ids::TimestampMs;
use crate::marketplace::ListingStatus;
use crate::observability::BackendMetrics;

use super::BackendEngine;

impl BackendEngine {
    /// Number of committed economic transaction latency samples currently in the rolling window.
    pub fn economic_tx_sample_count(&self) -> usize {
        self.economic_tx_latencies.len()
    }

    pub fn metrics_snapshot(&self) -> BackendMetrics {
        self.metrics_snapshot_at(self.last_observed_ms)
    }

    /// Builds a live operational metrics snapshot evaluated at `now_ms`.
    pub fn metrics_snapshot_at(&self, now_ms: TimestampMs) -> BackendMetrics {
        let mut m = self.metrics.clone();
        m.db_available = self.db_available;
        m.content_active_revision = self.content.active_revision();
        m.active_sessions = self.accounts.active_session_count(now_ms) as u64;
        m.active_players = self.characters.len() as u64;
        m.active_regions = self.deploy.ownership.len() as u64;
        m.economic_tx_duration_us_p95 = self.economic_tx_latencies.p95();
        m.economic_tx_duration_us_p99 = self.economic_tx_latencies.p99();
        m.outbox_pending = self.outbox.pending_count() as u64;
        m.market_active_listings = self
            .marketplace
            .listings
            .values()
            .filter(|l| l.status == ListingStatus::Active)
            .count() as u64;
        m.rolling_handoffs_total = self.deploy.handoffs_completed_total();
        m.rolling_handoff_pause_ms_max = self.deploy.handoff_pause_ms_max();
        m.fencing_rejections_total = self
            .metrics
            .fencing_rejections_total
            .saturating_add(self.deploy.fencing_rejections_total())
            .saturating_add(self.gateway.fencing_rejections_total());
        m.region_players.clear();
        for region_id in self.deploy.ownership.keys() {
            m.region_players.insert(region_id.clone(), 0);
        }
        for profile in self.characters.values() {
            *m.region_players
                .entry(profile.region_id.clone())
                .or_insert(0) += 1;
        }
        m
    }
}
