//! Bounded-cardinality Prometheus metrics and `/health/live`, `/health/ready` diagnostics (`BE025`).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

/// Bounded-cardinality operational metrics snapshot matching §47 requirements.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct BackendMetrics {
    pub active_sessions: u64,
    pub active_players: u64,
    pub active_regions: u64,
    pub delayed_ticks_total: u64,
    pub tick_duration_us_p95: u64,
    pub tick_duration_us_p99: u64,
    pub economic_tx_total: u64,
    pub economic_tx_failures_total: u64,
    pub economic_tx_duration_us_p95: u64,
    pub economic_tx_duration_us_p99: u64,
    pub market_active_listings: u64,
    pub market_sales_total: u64,
    pub trades_completed_total: u64,
    pub trades_cancelled_total: u64,
    pub crafts_completed_total: u64,
    pub outbox_pending: u64,
    pub rolling_handoffs_total: u64,
    pub rolling_handoff_pause_ms_max: u64,
    pub content_active_revision: u32,
    pub auth_failures_total: u64,
    pub rate_limited_total: u64,
    pub fencing_rejections_total: u64,
    pub db_available: bool,
    /// Per-region player counts (bounded strictly to configured region IDs, never player IDs!).
    pub region_players: BTreeMap<String, u64>,
}

/// Structured readiness probe status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadinessStatus {
    pub live: bool,
    pub ready: bool,
    pub db_available: bool,
    pub content_revision: u32,
    pub detail: String,
}

impl BackendMetrics {
    /// Evaluates `/health/ready` without leaking secrets or unbounded cardinality.
    pub fn readiness(&self) -> ReadinessStatus {
        let ready = self.db_available && self.content_active_revision >= 1;
        ReadinessStatus {
            live: true,
            ready,
            db_available: self.db_available,
            content_revision: self.content_active_revision,
            detail: if ready {
                "ready".into()
            } else if !self.db_available {
                "database_unavailable".into()
            } else {
                "content_not_loaded".into()
            },
        }
    }

    /// Renders Prometheus text exposition format with strictly bounded label cardinality.
    pub fn render_prometheus(&self) -> String {
        let mut out = String::with_capacity(2_048);
        let _ = writeln!(out, "# TYPE tbg_backend_active_sessions gauge");
        let _ = writeln!(out, "tbg_backend_active_sessions {}", self.active_sessions);
        let _ = writeln!(out, "# TYPE tbg_backend_active_players gauge");
        let _ = writeln!(out, "tbg_backend_active_players {}", self.active_players);
        let _ = writeln!(out, "# TYPE tbg_backend_active_regions gauge");
        let _ = writeln!(out, "tbg_backend_active_regions {}", self.active_regions);
        let _ = writeln!(out, "# TYPE tbg_backend_delayed_ticks_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_delayed_ticks_total {}",
            self.delayed_ticks_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_tick_duration_micros_p95 gauge");
        let _ = writeln!(
            out,
            "tbg_backend_tick_duration_micros_p95 {}",
            self.tick_duration_us_p95
        );
        let _ = writeln!(out, "# TYPE tbg_backend_tick_duration_micros_p99 gauge");
        let _ = writeln!(
            out,
            "tbg_backend_tick_duration_micros_p99 {}",
            self.tick_duration_us_p99
        );
        let _ = writeln!(out, "# TYPE tbg_backend_economic_tx_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_economic_tx_total {}",
            self.economic_tx_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_economic_tx_failures_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_economic_tx_failures_total {}",
            self.economic_tx_failures_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_economic_tx_micros_p95 gauge");
        let _ = writeln!(
            out,
            "tbg_backend_economic_tx_micros_p95 {}",
            self.economic_tx_duration_us_p95
        );
        let _ = writeln!(out, "# TYPE tbg_backend_economic_tx_micros_p99 gauge");
        let _ = writeln!(
            out,
            "tbg_backend_economic_tx_micros_p99 {}",
            self.economic_tx_duration_us_p99
        );
        let _ = writeln!(out, "# TYPE tbg_backend_market_active_listings gauge");
        let _ = writeln!(
            out,
            "tbg_backend_market_active_listings {}",
            self.market_active_listings
        );
        let _ = writeln!(out, "# TYPE tbg_backend_market_sales_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_market_sales_total {}",
            self.market_sales_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_trades_completed_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_trades_completed_total {}",
            self.trades_completed_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_trades_cancelled_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_trades_cancelled_total {}",
            self.trades_cancelled_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_crafts_completed_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_crafts_completed_total {}",
            self.crafts_completed_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_outbox_pending gauge");
        let _ = writeln!(out, "tbg_backend_outbox_pending {}", self.outbox_pending);
        let _ = writeln!(out, "# TYPE tbg_backend_rolling_handoffs_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_rolling_handoffs_total {}",
            self.rolling_handoffs_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_rolling_handoff_pause_ms_max gauge");
        let _ = writeln!(
            out,
            "tbg_backend_rolling_handoff_pause_ms_max {}",
            self.rolling_handoff_pause_ms_max
        );
        let _ = writeln!(out, "# TYPE tbg_backend_content_active_revision gauge");
        let _ = writeln!(
            out,
            "tbg_backend_content_active_revision {}",
            self.content_active_revision
        );
        let _ = writeln!(out, "# TYPE tbg_backend_auth_failures_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_auth_failures_total {}",
            self.auth_failures_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_rate_limited_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_rate_limited_total {}",
            self.rate_limited_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_fencing_rejections_total counter");
        let _ = writeln!(
            out,
            "tbg_backend_fencing_rejections_total {}",
            self.fencing_rejections_total
        );
        let _ = writeln!(out, "# TYPE tbg_backend_db_available gauge");
        let _ = writeln!(
            out,
            "tbg_backend_db_available {}",
            u8::from(self.db_available)
        );
        for (region_id, count) in &self.region_players {
            let _ = writeln!(
                out,
                "tbg_backend_region_players{{region=\"{region_id}\"}} {count}"
            );
        }
        out
    }
}

/// Computes an exact nearest-rank percentile (`p` in `0..=100`) from unsorted microsecond samples.
pub fn percentile_u64(samples: &[u64], p: usize) -> u64 {
    if samples.is_empty() {
        return 0;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let idx = (sorted.len() * p).div_ceil(100).saturating_sub(1);
    sorted[idx.min(sorted.len() - 1)]
}
