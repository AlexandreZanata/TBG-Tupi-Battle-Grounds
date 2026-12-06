//! Count bounded transport outcomes at application message boundaries.

use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering::Relaxed},
};

use crate::metrics::Latency;

pub const END_REASONS: usize = 17;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TransportMetrics {
    pub pending_handshakes: usize,
    pub active_connections: usize,
    pub rejected_upgrades: u64,
    pub rejected_handshakes: u64,
    pub admitted_connections: u64,
    pub ingress_messages: u64,
    pub ingress_bytes: u64,
    pub egress_messages: u64,
    pub egress_bytes: u64,
    pub snapshots_sent: u64,
    pub snapshots_replaced: u64,
    pub snapshot_bytes: u64,
    pub largest_snapshot_bytes: u64,
    pub climate_frames: u64,
    pub largest_climate_payload_bytes: u64,
    pub queue_pressure: u64,
    pub protocol_errors: u64,
    pub rate_limited: u64,
    pub timeouts: u64,
    pub rtt_samples: u64,
    pub rtt_total_micros: u64,
    pub(crate) rtt: Latency,
    pub ends: [(&'static str, u64); END_REASONS],
}

#[derive(Default)]
pub(super) struct Counters {
    pub(super) rejected_upgrades: AtomicU64,
    pub(super) rejected_handshakes: AtomicU64,
    pub(super) admitted_connections: AtomicU64,
    pub(super) ingress_messages: AtomicU64,
    pub(super) ingress_bytes: AtomicU64,
    pub(super) egress_messages: AtomicU64,
    pub(super) egress_bytes: AtomicU64,
    pub(super) snapshots_sent: AtomicU64,
    pub(super) snapshots_replaced: AtomicU64,
    snapshot_bytes: AtomicU64,
    largest_snapshot_bytes: AtomicU64,
    climate_frames: AtomicU64,
    largest_climate_payload_bytes: AtomicU64,
    pub(super) queue_pressure: AtomicU64,
    pub(super) protocol_errors: AtomicU64,
    pub(super) rate_limited: AtomicU64,
    pub(super) timeouts: AtomicU64,
    pub(super) rtt_samples: AtomicU64,
    pub(super) rtt_total_micros: AtomicU64,
    pub(super) rtt: Mutex<Latency>,
    pub(super) ends: [AtomicU64; END_REASONS],
}

impl Counters {
    pub(super) fn snapshot(
        &self,
        pending: usize,
        active: usize,
        labels: [&'static str; END_REASONS],
    ) -> TransportMetrics {
        TransportMetrics {
            pending_handshakes: pending,
            active_connections: active,
            rejected_upgrades: self.rejected_upgrades.load(Relaxed),
            rejected_handshakes: self.rejected_handshakes.load(Relaxed),
            admitted_connections: self.admitted_connections.load(Relaxed),
            ingress_messages: self.ingress_messages.load(Relaxed),
            ingress_bytes: self.ingress_bytes.load(Relaxed),
            egress_messages: self.egress_messages.load(Relaxed),
            egress_bytes: self.egress_bytes.load(Relaxed),
            snapshots_sent: self.snapshots_sent.load(Relaxed),
            snapshots_replaced: self.snapshots_replaced.load(Relaxed),
            snapshot_bytes: self.snapshot_bytes.load(Relaxed),
            largest_snapshot_bytes: self.largest_snapshot_bytes.load(Relaxed),
            climate_frames: self.climate_frames.load(Relaxed),
            largest_climate_payload_bytes: self.largest_climate_payload_bytes.load(Relaxed),
            queue_pressure: self.queue_pressure.load(Relaxed),
            protocol_errors: self.protocol_errors.load(Relaxed),
            rate_limited: self.rate_limited.load(Relaxed),
            timeouts: self.timeouts.load(Relaxed),
            rtt_samples: self.rtt_samples.load(Relaxed),
            rtt_total_micros: self.rtt_total_micros.load(Relaxed),
            rtt: self.rtt.lock().map(|latency| *latency).unwrap_or_default(),
            ends: std::array::from_fn(|index| (labels[index], self.ends[index].load(Relaxed))),
        }
    }

    pub(super) fn read(&self, bytes: usize) {
        self.ingress_messages.fetch_add(1, Relaxed);
        self.ingress_bytes.fetch_add(bytes as u64, Relaxed);
    }

    pub(super) fn sent(&self, bytes: usize) {
        self.egress_messages.fetch_add(1, Relaxed);
        self.egress_bytes.fetch_add(bytes as u64, Relaxed);
    }

    pub(super) fn sent_climate(&self, payload: usize) {
        self.climate_frames.fetch_add(1, Relaxed);
        self.largest_climate_payload_bytes
            .fetch_max(payload as u64, Relaxed);
    }

    pub(super) fn sent_snapshot(&self, bytes: usize) {
        self.snapshots_sent.fetch_add(1, Relaxed);
        self.snapshot_bytes.fetch_add(bytes as u64, Relaxed);
        self.largest_snapshot_bytes.fetch_max(bytes as u64, Relaxed);
    }
}
