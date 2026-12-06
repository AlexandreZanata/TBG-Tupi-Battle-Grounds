//! The tick offset between local prediction steps and the server ticks that apply them.
//!
//! The authority keeps the last steering direction and integrates it once per server tick,
//! whatever rhythm the intents arrive in (C011-I02). Local prediction therefore runs on a
//! tick timeline: a move sampled at local step `s` is expected to take effect at server
//! tick `s + offset`. Every view that retires a move measures that offset. Jitter moves one
//! measurement by a tick either way, and a step that fires close to a server tick boundary
//! measures both neighbours about equally, so the estimate follows only a change that
//! persists: each move of the estimate shifts the predicted position by one stride.

/// Consecutive measurements on one side of the estimate before it moves (1.2 s of views).
/// With measurements split evenly between two ticks, four in a row moved the estimate every
/// few seconds; twelve in a row happen about once in 200 s.
const PERSISTENCE: usize = 12;

#[derive(Clone, Copy, Default)]
pub(super) struct TickLead {
    offset: Option<i64>,
    recent: [i64; PERSISTENCE],
    seen: usize,
}

impl TickLead {
    pub(super) const fn offset(&self) -> Option<i64> {
        self.offset
    }

    /// Take one measured offset. The first one sets the estimate; later ones move it only
    /// when a whole window of them lies above it, or below it, and then by the least amount.
    pub(super) fn observe(&mut self, measured: i64) {
        let Some(current) = self.offset else {
            self.offset = Some(measured);
            self.seen = 0;
            return;
        };
        self.recent[self.seen % PERSISTENCE] = measured;
        self.seen += 1;
        if self.seen < PERSISTENCE {
            return;
        }
        let (low, high) = self
            .recent
            .iter()
            .fold((i64::MAX, i64::MIN), |(low, high), &sample| {
                (low.min(sample), high.max(sample))
            });
        let next = if low > current {
            low
        } else if high < current {
            high
        } else {
            return;
        };
        self.offset = Some(next);
        self.seen = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::{PERSISTENCE, TickLead};

    #[test]
    fn c009_i04_jitter_around_the_estimate_never_moves_it() {
        let mut lead = TickLead::default();
        lead.observe(3);
        for sample in [4, 3, 2, 3, 4, 4, 3, 2, 2, 3, 4, 3] {
            lead.observe(sample);
            assert_eq!(lead.offset(), Some(3));
        }
    }

    #[test]
    fn c009_i04_a_persistent_shift_moves_the_estimate_by_the_least_amount() {
        let mut lead = TickLead::default();
        lead.observe(3);
        for round in 0..PERSISTENCE - 1 {
            lead.observe(5 + (round % 3) as i64);
            assert_eq!(lead.offset(), Some(3));
        }
        lead.observe(7);
        assert_eq!(lead.offset(), Some(5));
        for round in 0..PERSISTENCE {
            lead.observe(4 - i64::from(round == 2));
        }
        assert_eq!(lead.offset(), Some(4));
    }

    #[test]
    fn c009_i04_an_even_split_between_two_ticks_rarely_moves_the_estimate() {
        // A step that fires on a tick boundary: neighbours alternate with short runs.
        let mut lead = TickLead::default();
        lead.observe(3);
        let mut moves = 0;
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        for _ in 0..6_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let before = lead.offset();
            lead.observe(3 + (state >> 33 & 1) as i64);
            moves += u32::from(lead.offset() != before);
        }
        // Ten minutes of views; four in a row would move it more than a hundred times.
        assert!(moves <= 6, "moves {moves}");
    }
}
