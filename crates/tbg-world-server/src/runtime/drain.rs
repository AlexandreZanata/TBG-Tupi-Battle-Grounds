//! Distinct monotonic drain windows for admitted input and final checkpoints.

use std::time::Duration;
use tokio::time::Instant;

const PHASE_LIMIT: Duration = Duration::from_secs(5);

pub(super) enum Drain {
    Running,
    Ingress {
        until: Instant,
    },
    Checkpoints {
        until: Instant,
        ingress_complete: bool,
    },
}

impl Drain {
    pub fn start(now: Instant) -> Self {
        Self::Ingress {
            until: now + PHASE_LIMIT,
        }
    }

    pub fn running(&self) -> bool {
        matches!(self, Self::Running)
    }

    pub fn checkpointing(&self) -> bool {
        matches!(self, Self::Checkpoints { .. })
    }

    pub fn checkpoints_expired(&self, now: Instant) -> bool {
        matches!(self, Self::Checkpoints { until, .. } if now >= *until)
    }

    pub fn begin_checkpoints(&mut self, now: Instant, ingress_complete: bool) -> bool {
        if !matches!(self, Self::Ingress { until } if ingress_complete || now >= *until) {
            return false;
        }
        *self = Self::Checkpoints {
            until: now + PHASE_LIMIT,
            ingress_complete,
        };
        true
    }

    pub fn outcome(&self, now: Instant, all_confirmed: bool, can_progress: bool) -> Option<bool> {
        let Self::Checkpoints {
            until,
            ingress_complete,
        } = self
        else {
            return None;
        };
        (all_confirmed || !can_progress || now >= *until)
            .then_some(*ingress_complete && all_confirmed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c025_i07_final_writes_have_their_own_window_after_ingress() {
        let opened = Instant::now();
        let mut drain = Drain::start(opened);
        let ingress_settled = opened + Duration::from_secs(4);
        assert!(!drain.begin_checkpoints(ingress_settled, false));
        assert!(drain.begin_checkpoints(ingress_settled, true));
        assert_eq!(drain.outcome(opened + PHASE_LIMIT, false, true), None);
        let checkpoint_deadline = ingress_settled + PHASE_LIMIT;
        assert_eq!(drain.outcome(checkpoint_deadline, false, true), Some(false));
        assert_eq!(drain.outcome(checkpoint_deadline, true, false), Some(true));
    }

    #[test]
    fn c018_i06_impossible_storage_or_unsettled_ingress_produces_degraded_stop() {
        let opened = Instant::now();
        let mut drain = Drain::start(opened);
        assert!(drain.begin_checkpoints(opened, true));
        assert_eq!(drain.outcome(opened, false, false), Some(false));

        let mut drain = Drain::start(opened);
        let expired = opened + PHASE_LIMIT;
        assert!(drain.begin_checkpoints(expired, false));
        assert_eq!(drain.outcome(expired, true, false), Some(false));
    }
}
