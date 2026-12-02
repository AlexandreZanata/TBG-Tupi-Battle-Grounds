//! Enforce C008 traffic budgets and bounded C010/C024 admission tables.

use std::{collections::BTreeMap, time::Duration};

use tokio::time::Instant;

pub(crate) const PENDING_HANDSHAKES: usize = 16;
pub(crate) const ACTIVE_CONNECTIONS: usize = 128;
pub(crate) const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
pub(super) const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
pub(crate) const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
pub(super) const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(10);
pub(super) const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(10);
pub(super) const SNAPSHOT_INTERVAL: Duration = Duration::from_millis(100);
pub(super) const RESYNC_INTERVAL: Duration = Duration::from_secs(1);
pub(crate) const READ_BUFFER: usize = 4 * 1024;
pub(crate) const MAX_WRITE_BUFFER: usize = 16 * 1024;

const HANDSHAKE_ATTEMPTS: usize = PENDING_HANDSHAKES;
const ATTEMPT_KEYS: usize = PENDING_HANDSHAKES + ACTIVE_CONNECTIONS;
const SCALE: u128 = 1_000_000_000;

pub(crate) struct AttemptTable<Key> {
    entries: BTreeMap<Key, Attempts>,
}

struct Attempts {
    reset: Instant,
    count: usize,
}

impl<Key: Ord> Default for AttemptTable<Key> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }
}

impl<Key: Ord> AttemptTable<Key> {
    pub(crate) fn acquire(&mut self, key: Key, now: Instant) -> bool {
        if let Some(entry) = self.entries.get_mut(&key) {
            if now >= entry.reset {
                entry.reset = now + HANDSHAKE_TIMEOUT;
                entry.count = 0;
            }
            if entry.count >= HANDSHAKE_ATTEMPTS {
                return false;
            }
            entry.count += 1;
            return true;
        }
        if self.entries.len() == ATTEMPT_KEYS {
            self.entries.retain(|_, entry| entry.reset > now);
            if self.entries.len() == ATTEMPT_KEYS {
                return false;
            }
        }
        self.entries.insert(
            key,
            Attempts {
                reset: now + HANDSHAKE_TIMEOUT,
                count: 1,
            },
        );
        true
    }
}

/// Nanosecond-scale credits preserve fractional refill without rounding bursts up.
pub(super) struct Budget {
    instant: Instant,
    credits: u128,
    refill_per_second: u128,
    capacity: u128,
}

impl Budget {
    pub(super) fn inbound(now: Instant) -> Self {
        Self::new(now, 30, 40)
    }

    pub(super) fn reliable(now: Instant) -> Self {
        Self::new(now, 32 * 1024, 16 * 1024)
    }

    fn new(now: Instant, refill_per_second: u128, burst: u128) -> Self {
        Self {
            instant: now,
            credits: burst * SCALE,
            refill_per_second,
            capacity: burst * SCALE,
        }
    }

    pub(super) fn ready_at(&mut self, amount: usize, now: Instant) -> Instant {
        self.refill(now);
        let cost = amount as u128 * SCALE;
        let nanos = cost
            .saturating_sub(self.credits)
            .div_ceil(self.refill_per_second);
        // Frame and message bounds keep a wait within one burst's refill interval.
        now + Duration::from_nanos(nanos as u64)
    }

    pub(super) fn spend(&mut self, amount: usize, now: Instant) -> bool {
        self.refill(now);
        let cost = amount as u128 * SCALE;
        if cost > self.credits {
            return false;
        }
        self.credits -= cost;
        true
    }

    fn refill(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.instant).as_nanos();
        self.credits = self
            .credits
            .saturating_add(elapsed.saturating_mul(self.refill_per_second))
            .min(self.capacity);
        self.instant = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_refill_is_bounded_even_after_large_scheduler_gaps() {
        // C008-I06: processing many ticks at the same instant adds no send capacity.
        let now = Instant::now();
        let mut input = Budget::inbound(now);
        assert!(input.spend(40, now));
        assert!(!input.spend(1, now));
        assert_eq!(
            input.ready_at(1, now),
            now + Duration::from_nanos(33_333_334)
        );
        assert!(input.spend(1, now + Duration::from_nanos(33_333_334)));
        let delayed = now + Duration::from_secs(600);
        assert!(input.spend(40, delayed));
        assert!(!input.spend(1, delayed));

        let mut output = Budget::reliable(now);
        assert!(output.spend(16 * 1024, now));
        assert!(!output.spend(1, now));
        let next_control = now + Duration::from_micros(31_250);
        assert_eq!(output.ready_at(1024, now), next_control);
        assert!(output.spend(1024, next_control));
        assert!(!output.spend(1, next_control));
    }

    #[test]
    fn an_attempt_table_never_evicts_a_live_key_to_make_capacity() {
        // C023-I02: fixed per-key attempt windows and bounded table memory.
        let now = Instant::now();
        let mut table = AttemptTable::default();
        for key in 0..ATTEMPT_KEYS {
            assert!(table.acquire(key, now));
        }
        assert!(!table.acquire(ATTEMPT_KEYS, now));
        for _ in 1..HANDSHAKE_ATTEMPTS {
            assert!(table.acquire(0, now));
        }
        assert!(!table.acquire(0, now + HANDSHAKE_TIMEOUT - Duration::from_nanos(1)));
        assert!(table.acquire(ATTEMPT_KEYS, now + HANDSHAKE_TIMEOUT));
        assert!(table.acquire(0, now + HANDSHAKE_TIMEOUT));
    }
}
