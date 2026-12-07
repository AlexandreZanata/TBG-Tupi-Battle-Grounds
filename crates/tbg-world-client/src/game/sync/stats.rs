//! Passive counters of the client synchronization, read by the opt-in frame timeline.

/// Running totals since the connection opened. Nothing in the game reads them back.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct SyncStats {
    /// Server messages accepted by `ClientSync::receive`.
    pub messages: u64,
    /// Snapshots that advanced the view.
    pub snapshots: u64,
    /// Client-clock gap between the last two snapshot arrivals.
    pub snapshot_gap_ms: f32,
    /// Steering intents sent and predicted.
    pub moves_sent: u64,
    /// Fixed steps that wanted to steer but were refused by the client's own gates.
    pub moves_gated: u64,
    /// Snapshots whose replay moved the predicted position.
    pub corrections: u64,
    /// Size of the latest such correction.
    pub correction_cm: f32,
}
