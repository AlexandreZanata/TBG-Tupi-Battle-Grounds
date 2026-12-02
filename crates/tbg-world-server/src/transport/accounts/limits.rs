//! Bound attempts independently by trusted address and canonical identity.

use std::{collections::BTreeMap, time::Duration};
use tokio::time::Instant;
pub(super) struct Window<K> {
    entries: BTreeMap<K, (Instant, u16)>,
    limit: u16,
}
impl<K: Ord> Window<K> {
    pub(super) fn new(limit: u16) -> Self {
        Self {
            entries: BTreeMap::new(),
            limit,
        }
    }
    pub(super) fn allow(&mut self, key: K, now: Instant) -> bool {
        if self.entries.len() >= 4096 && !self.entries.contains_key(&key) {
            self.entries.retain(|_, v| v.0 > now);
            if self.entries.len() >= 4096 {
                return false;
            }
        }
        let row = self.entries.entry(key).or_insert((now, 0));
        if row.0 <= now {
            *row = (now + Duration::from_secs(60), 0)
        }
        if row.1 >= self.limit {
            return false;
        }
        row.1 += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn account_budget_is_shared_across_addresses_and_recovers_after_a_minute() {
        let now = Instant::now();
        let mut accounts = Window::new(10);
        let mut ips = Window::new(30);
        for remote in 0..10 {
            assert!(ips.allow(remote, now));
            assert!(accounts.allow("one account", now));
        }
        assert!(ips.allow(11, now));
        assert!(!accounts.allow("one account", now));
        assert!(accounts.allow("another account", now));
        assert!(accounts.allow("one account", now + Duration::from_secs(60)));
        for _ in 0..30 {
            assert!(ips.allow(12, now));
        }
        assert!(!ips.allow(12, now));
    }
}
