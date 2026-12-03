//! One xorshift stream for variant choice without immediate repeats and for per-play variation.

use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
};

/// Client-only randomness: which sample plays is never replicated or simulated.
pub struct Variation {
    state: u32,
    last: HashMap<u64, usize>,
}

impl Default for Variation {
    fn default() -> Self {
        Self {
            state: 0x5A17_C0DE,
            last: HashMap::new(),
        }
    }
}

impl Variation {
    /// A uniform sample in `[0, 1)`.
    pub fn unit(&mut self) -> f32 {
        // 32-bit xorshift keeps cadence lively without a nondeterministic RNG crate.
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x.max(1);
        (self.state >> 8) as f32 / (1_u32 << 24) as f32
    }

    /// Choose one of `count` variants of `group`, never the one this group played last.
    pub fn pick(&mut self, group: (&str, &str, &str), count: usize) -> usize {
        if count <= 1 {
            return 0;
        }
        let mut hasher = DefaultHasher::new();
        group.hash(&mut hasher);
        let key = hasher.finish();
        let choice = match self.last.get(&key).copied().filter(|last| *last < count) {
            Some(last) => {
                let other = ((self.unit() * (count - 1) as f32) as usize).min(count - 2);
                other + usize::from(other >= last)
            }
            None => ((self.unit() * count as f32) as usize).min(count - 1),
        };
        self.last.insert(key, choice);
        choice
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants_never_repeat_back_to_back_and_every_one_is_used() {
        let mut variation = Variation::default();
        for count in [2_usize, 3, 4] {
            let group = ("raptor", "call", "");
            let mut used = vec![0_u32; count];
            let mut previous = variation.pick(group, count);
            for _ in 0..400 {
                let next = variation.pick(group, count);
                assert_ne!(next, previous);
                assert!(next < count);
                used[next] += 1;
                previous = next;
            }
            assert!(used.iter().all(|plays| *plays > 400 / (count as u32 * 3)));
        }
        // Groups keep separate memories and a single variant simply replays.
        let shot = variation.pick(("mosquete-cacador-alfa", "shot", ""), 4);
        let step = variation.pick(("human", "step", "grass"), 4);
        assert!(shot < 4 && step < 4);
        assert_eq!(variation.pick(("capybara", "call", ""), 1), 0);
        for _ in 0..1000 {
            let sample = variation.unit();
            assert!((0.0..1.0).contains(&sample));
        }
    }
}
