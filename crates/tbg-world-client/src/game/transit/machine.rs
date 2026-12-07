//! The pure visual state machine of an Ancestral Materialization (ADR-0061).
//!
//! It watches what the authority already tells the client — the `Pending`, `Rejected` and
//! `Aborted` passage notices, the region the session now views and the local avatar — and
//! answers two questions each frame: how dissolved the traveller is, and whether the scene must
//! still show the region being left. It never decides anything; a crossing, a refusal and an
//! admission are all committed before the first byte reaches it.

use super::super::{Arrival, ClientStatus};
use tbg_world_protocol::TransferPhase;

/// Gateway charges, the jewels flare and a cyan energy scan climbs the traveller's silhouette.
pub(crate) const PREPARE_S: f32 = 0.25;
/// The traveller, mount and gear break into light and are drawn into the veil.
pub(crate) const DISSOLVE_S: f32 = 0.85;
/// The traveller condenses out of the destination's light.
pub(crate) const MATERIALIZE_S: f32 = 0.95;
/// A refused or aborted crossing runs the dissolve backwards.
pub(crate) const ABORT_S: f32 = 0.50;
/// Longest wait in `AwaitingDestination` for optional attachments/garments before materializing anyway.
const READY_FALLBACK_S: f32 = 1.10;
/// Longest wait for a destination after the dissolve before the machine reverses. The
/// authority's abort path can take several seconds, so this is generous.
pub(crate) const AWAIT_MAX_S: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Idle,
    Preparing,
    Dissolving,
    AwaitingDestination,
    Materializing,
    Complete,
    Aborted,
}

/// Why the effect plays: a committed crossing or the session's own admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Crossing,
    Admission,
}

/// What the machine reads each frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Observed {
    pub status: ClientStatus,
    /// The newest passage notice: its phase, the destination region and the notice counter.
    pub notice: Option<(TransferPhase, u64, u64)>,
    pub arrival: Option<Arrival>,
    /// The scene still shows an avatar of the local explorer.
    pub local_in_scene: bool,
    /// The local avatar of the region now viewed exists and its model is dressed.
    pub local_ready: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Machine {
    phase: Phase,
    kind: Kind,
    clock: f32,
    amount: f32,
    /// Amount when the current reverse ramp began.
    from: f32,
    /// The authority committed the crossing: the new region began.
    committed: bool,
    seen_notice: u64,
    seen_arrival: u64,
    /// Bumps at each new effect: the seed of its noise and particles.
    runs: u32,
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            kind: Kind::Crossing,
            clock: 0.0,
            amount: 0.0,
            from: 0.0,
            committed: false,
            seen_notice: 0,
            seen_arrival: 0,
            runs: 0,
        }
    }
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Machine {
    pub(crate) fn phase(&self) -> Phase {
        self.phase
    }

    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub(crate) fn kind(&self) -> Kind {
        self.kind
    }

    /// 0 is a whole traveller, 1 is fully dissolved.
    pub(crate) fn amount(&self) -> f32 {
        self.amount
    }

    /// 0..1 energy activation sweep while `Preparing`; 0 in every other phase.
    pub(crate) fn charge(&self) -> f32 {
        if self.phase == Phase::Preparing {
            (self.clock / PREPARE_S).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Seconds spent in the current phase.
    pub(crate) fn clock(&self) -> f32 {
        self.clock
    }

    /// Distinguishes one effect from the next (the seed of its noise).
    pub(crate) fn runs(&self) -> u32 {
        self.runs
    }

    pub(crate) fn active(&self) -> bool {
        self.phase != Phase::Idle
    }

    /// Nothing plays and nothing new has reached the client: a step would change nothing, so
    /// the driver skips its work. `notice` and `arrival` are the newest counters on the wire.
    pub(crate) fn rests(
        &self,
        status: ClientStatus,
        notice: Option<u64>,
        arrival: Option<u64>,
    ) -> bool {
        if self.phase != Phase::Idle {
            return false;
        }
        if matches!(status, ClientStatus::Connecting | ClientStatus::Closed(_)) {
            // A new connection still owes the counters their reset.
            return self.seen_notice == 0 && self.seen_arrival == 0;
        }
        notice.is_none_or(|seq| seq == self.seen_notice)
            && arrival.is_none_or(|seq| seq == self.seen_arrival)
    }

    /// While the traveller is still leaving, the scene keeps the region being left, even if
    /// the authority has already begun the next one.
    pub(crate) fn holds_scene(&self) -> bool {
        matches!(self.phase, Phase::Preparing | Phase::Dissolving)
    }

    /// The destination has begun and nothing but the traveller is missing.
    #[cfg(test)]
    pub(crate) fn committed(&self) -> bool {
        self.committed
    }

    fn start(&mut self, phase: Phase, kind: Kind, amount: f32) {
        self.phase = phase;
        self.kind = kind;
        self.clock = 0.0;
        self.amount = amount;
        self.runs = self.runs.wrapping_add(1);
    }

    fn reverse(&mut self) {
        self.phase = Phase::Aborted;
        self.clock = 0.0;
        self.from = self.amount;
    }

    pub(crate) fn step(&mut self, seen: &Observed, dt: f32) {
        if matches!(
            seen.status,
            ClientStatus::Connecting | ClientStatus::Closed(_)
        ) {
            // A new connection counts its notices and arrivals from the start again.
            *self = Self {
                runs: self.runs,
                ..Self::default()
            };
            return;
        }
        let dt = dt.clamp(0.0, 0.25);
        if let Some(arrival) = seen.arrival.filter(|a| a.seq != self.seen_arrival) {
            self.seen_arrival = arrival.seq;
            if arrival.from.is_none() {
                // The session's admission: the explorer condenses out of the light.
                self.start(Phase::AwaitingDestination, Kind::Admission, 1.0);
                self.committed = true;
            } else if arrival.after_pending {
                self.committed = true;
                match self.phase {
                    Phase::Preparing | Phase::Dissolving | Phase::AwaitingDestination => {}
                    // The notice and the new region landed together: leave through the veil
                    // anyway while the scene still shows the old region.
                    _ if seen.local_in_scene => self.start(Phase::Preparing, Kind::Crossing, 0.0),
                    _ => self.start(Phase::AwaitingDestination, Kind::Crossing, 1.0),
                }
            }
        }
        if let Some((phase, _, seq)) = seen.notice.filter(|n| n.2 != self.seen_notice) {
            self.seen_notice = seq;
            match phase {
                TransferPhase::Pending
                    if seen.status == ClientStatus::Active
                        && matches!(self.phase, Phase::Idle | Phase::Complete | Phase::Aborted) =>
                {
                    self.committed = false;
                    self.start(Phase::Preparing, Kind::Crossing, 0.0);
                }
                TransferPhase::Rejected | TransferPhase::Aborted
                    if !self.committed
                        && matches!(
                            self.phase,
                            Phase::Preparing | Phase::Dissolving | Phase::AwaitingDestination
                        ) =>
                {
                    self.reverse();
                }
                _ => {}
            }
        }
        self.clock += dt;
        match self.phase {
            Phase::Idle => self.amount = 0.0,
            Phase::Preparing => {
                self.amount = 0.0;
                if self.clock >= PREPARE_S {
                    self.phase = Phase::Dissolving;
                    self.clock -= PREPARE_S;
                }
            }
            Phase::Dissolving => {
                self.amount = ease(self.clock / DISSOLVE_S);
                if self.clock >= DISSOLVE_S {
                    self.phase = Phase::AwaitingDestination;
                    self.clock = 0.0;
                    self.amount = 1.0;
                }
            }
            Phase::AwaitingDestination => {
                self.amount = 1.0;
                let ready =
                    seen.local_ready || (seen.local_in_scene && self.clock >= READY_FALLBACK_S);
                if self.committed && ready && seen.status == ClientStatus::Active {
                    self.phase = Phase::Materializing;
                    self.clock = 0.0;
                } else if !self.committed
                    && self.kind == Kind::Crossing
                    && self.clock >= AWAIT_MAX_S
                {
                    self.reverse();
                }
            }
            Phase::Materializing => {
                self.amount = 1.0 - ease(self.clock / MATERIALIZE_S);
                if self.clock >= MATERIALIZE_S {
                    self.phase = Phase::Complete;
                    self.clock = 0.0;
                    self.amount = 0.0;
                }
            }
            Phase::Complete => {
                self.phase = Phase::Idle;
                self.committed = false;
            }
            Phase::Aborted => {
                self.amount = self.from * (1.0 - ease(self.clock / ABORT_S));
                if self.clock >= ABORT_S {
                    self.phase = Phase::Idle;
                    self.amount = 0.0;
                    self.committed = false;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
