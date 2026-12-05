//! Client-side share of the C008 inbound message budget, so no intent loop ends the session.

use std::time::Duration;

/// C008 "Inbound wall-clock rate": the server refills 30 application messages/s with a burst
/// of 40 and closes the connection as `RateLimited` when a message finds the bucket empty.
/// The client spends from a smaller bucket on its own clock, which leaves room for heartbeat
/// replies (one per 10 s) and for messages that arrive bunched by network jitter.
const REFILL_PER_SECOND: u128 = 27;
const BURST: u128 = 36;
/// Held steering needs one intent per 50 ms tick to move. Other intents leave it these
/// messages so a busy combat or panel loop never stalls movement.
pub(super) const STEERING_RESERVE: u128 = 4;
const NANOS: u128 = 1_000_000_000;
const CAPACITY: u128 = BURST * NANOS;

/// Message credits in nanosecond units, so the refill keeps fractions without rounding up.
#[derive(Clone, Copy, Debug)]
pub(super) struct SendBudget {
    credits: u128,
    at: Option<Duration>,
}

impl Default for SendBudget {
    fn default() -> Self {
        Self {
            credits: CAPACITY,
            at: None,
        }
    }
}

impl SendBudget {
    fn credits(&self, now: Duration) -> u128 {
        let elapsed = self.at.map_or(0, |at| now.saturating_sub(at).as_nanos());
        self.credits
            .saturating_add(elapsed.saturating_mul(REFILL_PER_SECOND))
            .min(CAPACITY)
    }

    /// One message can go now while `reserve` further messages stay available.
    pub(super) fn allows(&self, now: Duration, reserve: u128) -> bool {
        self.credits(now) >= (1 + reserve) * NANOS
    }

    pub(super) fn spend(&mut self, now: Duration) {
        self.credits = self.credits(now).saturating_sub(NANOS);
        self.at = Some(self.at.map_or(now, |at| at.max(now)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c008_the_client_never_spends_faster_than_its_share_of_the_server_rate() {
        let mut budget = SendBudget::default();
        let mut sent = 0;
        // A loop that tries to send every millisecond for ten seconds.
        for ms in 0..10_000 {
            let now = Duration::from_millis(ms);
            if budget.allows(now, 0) {
                budget.spend(now);
                sent += 1;
            }
        }
        // The burst, then 27/s: below the server's 30/s refill and 40-message burst.
        assert_eq!(sent, 36 + 27 * 10 - 1);
    }

    #[test]
    fn c008_other_intents_leave_steering_its_reserve() {
        let mut budget = SendBudget::default();
        let now = Duration::ZERO;
        while budget.allows(now, STEERING_RESERVE) {
            budget.spend(now);
        }
        for _ in 0..STEERING_RESERVE {
            assert!(budget.allows(now, 0), "steering keeps its reserve");
            budget.spend(now);
        }
        assert!(!budget.allows(now, 0));
        assert!(
            budget.allows(Duration::from_millis(40), 0),
            "refills on time"
        );
    }
}
