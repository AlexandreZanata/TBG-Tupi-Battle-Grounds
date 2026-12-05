//! ECO07 regional production: the elapsed-time rule that refills (or drains) an establishment's
//! shared stock between sparse reads, and the cycle of its supply orders. Integer arithmetic
//! only: a stock never passes its capacity, never accumulates while full and never goes below 0.

/// The fractional production balance is kept in unit-milliseconds: one unit is one hour of
/// one unit per hour.
pub const UNIT_MS: i64 = 3_600_000;

/// How one stock row changes with time, as stored with the row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rate {
    /// Units per hour: positive produces up to `capacity`, negative consumes down to zero.
    pub per_hour: i32,
    /// The level production stops at. Unused when consuming.
    pub capacity: i32,
    /// A paused row neither produces nor consumes; its elapsed time is dropped.
    pub enabled: bool,
}

impl Rate {
    pub const NONE: Self = Self {
        per_hour: 0,
        capacity: 0,
        enabled: false,
    };

    pub fn active(self) -> bool {
        self.enabled && self.per_hour != 0
    }
}

/// A stock level and its fractional balance (`0 <= remainder < UNIT_MS`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Level {
    pub remaining: i32,
    pub remainder: i64,
}

/// The level after some elapsed time and the units production added (+) or consumed (-).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Advance {
    pub level: Level,
    pub delta: i32,
}

/// Apply `elapsed_ms` of production to a level. Advancing twice equals advancing once by the
/// sum, so a read that materializes production never changes what a later read sees.
pub fn advance(level: Level, rate: Rate, elapsed_ms: i64) -> Advance {
    let unchanged = Advance { level, delta: 0 };
    if !rate.active() || elapsed_ms <= 0 {
        return unchanged;
    }
    let speed = i128::from(rate.per_hour.unsigned_abs());
    let pending =
        i128::from(level.remainder.clamp(0, UNIT_MS - 1)) + speed * i128::from(elapsed_ms);
    let units = pending / i128::from(UNIT_MS);
    let remainder = (pending % i128::from(UNIT_MS)) as i64;
    if rate.per_hour > 0 {
        produce(level.remaining, rate.capacity, units, remainder)
    } else {
        consume(level.remaining, units, remainder)
    }
}

fn produce(remaining: i32, capacity: i32, units: i128, remainder: i64) -> Advance {
    // A full shelf drops the elapsed time instead of banking it for later.
    if remaining >= capacity {
        return Advance {
            level: Level {
                remaining,
                remainder: 0,
            },
            delta: 0,
        };
    }
    let room = i128::from(capacity - remaining);
    if units >= room {
        return Advance {
            level: Level {
                remaining: capacity,
                remainder: 0,
            },
            delta: capacity - remaining,
        };
    }
    let units = units as i32;
    Advance {
        level: Level {
            remaining: remaining + units,
            remainder,
        },
        delta: units,
    }
}

fn consume(remaining: i32, units: i128, remainder: i64) -> Advance {
    if units >= i128::from(remaining.max(0)) {
        return Advance {
            level: Level {
                remaining: remaining.min(0),
                remainder: 0,
            },
            delta: -remaining.max(0),
        };
    }
    let units = units as i32;
    Advance {
        level: Level {
            remaining: remaining - units,
            remainder,
        },
        delta: -units,
    }
}

/// The supply-order cycle containing `now_unix_seconds`: its index and when it ends.
/// Cycles are aligned to the Unix epoch, so every server agrees without stored state.
pub fn order_cycle(now_unix_seconds: i64, cycle_hours: u32) -> (i64, i64) {
    let length = i64::from(cycle_hours.max(1)) * 3_600;
    let index = now_unix_seconds.max(0) / length;
    (index, (index + 1) * length)
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUARRY_STONE: Rate = Rate {
        per_hour: 120,
        capacity: 600,
        enabled: true,
    };
    const MINUTE: i64 = 60_000;

    fn level(remaining: i32) -> Level {
        Level {
            remaining,
            remainder: 0,
        }
    }

    #[test]
    fn eco07_p1_production_follows_elapsed_time() {
        let after = advance(level(0), QUARRY_STONE, 30 * MINUTE);
        assert_eq!(after.level.remaining, 60);
        assert_eq!(after.delta, 60);
        assert_eq!(after.level.remainder, 0);
    }

    #[test]
    fn eco07_p2_fractions_carry_between_reads() {
        let flint = Rate {
            per_hour: 40,
            capacity: 200,
            enabled: true,
        };
        // 40/h is one unit every 90 s: one minute yields nothing yet, two minutes yield one.
        let first = advance(level(5), flint, MINUTE);
        assert_eq!(first.level.remaining, 5);
        let second = advance(first.level, flint, MINUTE);
        assert_eq!(second.level.remaining, 6);
        assert_eq!(advance(level(5), flint, 2 * MINUTE), second);
    }

    #[test]
    fn eco07_p3_split_reads_equal_one_read() {
        let mut split = level(17);
        for step in [7_001, 59_999, 1, 123_456, 3_600_000] {
            split = advance(split, QUARRY_STONE, step).level;
        }
        let whole = advance(
            level(17),
            QUARRY_STONE,
            7_001 + 59_999 + 1 + 123_456 + 3_600_000,
        );
        assert_eq!(split, whole.level);
    }

    #[test]
    fn eco07_p4_capacity_caps_and_full_banks_nothing() {
        let full = advance(level(590), QUARRY_STONE, 24 * 60 * MINUTE);
        assert_eq!(full.level, level(600));
        assert_eq!(full.delta, 10);
        // A week offline at capacity, then one unit sold: refill restarts from zero.
        let idle = advance(level(600), QUARRY_STONE, 7 * 24 * 60 * MINUTE);
        assert_eq!(idle.level, level(600));
        let after_sale = advance(level(599), QUARRY_STONE, 29_999);
        assert_eq!(after_sale.level.remaining, 599);
        assert_eq!(advance(after_sale.level, QUARRY_STONE, 1).level, level(600));
    }

    #[test]
    fn eco07_p5_stock_above_capacity_stays() {
        // Players may sell past the production capacity, up to the buying maximum.
        let above = advance(level(650), QUARRY_STONE, 60 * MINUTE);
        assert_eq!(above.level, level(650));
        assert_eq!(above.delta, 0);
    }

    #[test]
    fn eco07_p6_consumption_floors_at_zero() {
        let shoring = Rate {
            per_hour: -20,
            capacity: 0,
            enabled: true,
        };
        assert_eq!(advance(level(30), shoring, 30 * MINUTE).level.remaining, 20);
        let empty = advance(level(30), shoring, 10 * 60 * MINUTE);
        assert_eq!(empty.level, level(0));
        assert_eq!(empty.delta, -30);
    }

    #[test]
    fn eco07_p7_paused_or_backwards_time_changes_nothing() {
        let paused = Rate {
            enabled: false,
            ..QUARRY_STONE
        };
        assert_eq!(advance(level(3), paused, 60 * MINUTE).level, level(3));
        assert_eq!(advance(level(3), QUARRY_STONE, -MINUTE).level, level(3));
        // Centuries of elapsed time cannot overflow.
        assert_eq!(advance(level(0), QUARRY_STONE, i64::MAX).level, level(600));
    }

    #[test]
    fn eco07_o1_order_cycles_align_to_the_epoch() {
        assert_eq!(order_cycle(0, 24), (0, 86_400));
        assert_eq!(order_cycle(86_399, 24), (0, 86_400));
        assert_eq!(order_cycle(86_400, 24), (1, 172_800));
        assert_eq!(order_cycle(7_200, 1), (2, 10_800));
    }
}
