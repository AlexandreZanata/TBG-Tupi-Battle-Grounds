//! Running pace and stamina: the per-tick rule the authority and the local prediction share (ADR-0062).
//!
//! A character holds a direction and a pace. Each tick the body that carries it (the explorer
//! on foot, the dinosaur when mounted) either runs, spending stamina, or recovers it. A body
//! that spends everything is winded and walks until it has recovered a set share. The rule is
//! integer and reads nothing but its arguments, so a client that replays the same held inputs
//! from an authoritative stamina value reaches the authority's answer.

use serde::{Deserialize, Serialize};

/// Basis points of one whole.
const WHOLE_BPS: u32 = 10_000;
/// Largest stamina pool content may author; leaves the wire's top bit for the winded flag.
pub const MAX_STAMINA: u16 = 10_000;
/// Wire bit that marks a winded body next to its stamina value.
const WINDED_BIT: u16 = 0x8000;

/// How a character asks to travel in its held direction.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Pace {
    #[default]
    Walk,
    Run,
}

/// Which body carries the character this tick.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Runner {
    /// The explorer on foot.
    Explorer,
    /// The ridden dinosaur.
    Mount,
}

/// One body's stamina. The default is a rested body, whatever the pool size.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Stamina {
    spent: u16,
    winded: bool,
}

impl Stamina {
    /// What is left of a pool of `max`.
    pub fn left(self, max: u16) -> u16 {
        max.saturating_sub(self.spent)
    }

    /// A winded body walks until it recovers the rule's share.
    pub fn winded(self) -> bool {
        self.winded
    }

    /// The value the owner's view carries: what is left, with the winded flag in the top bit.
    pub fn to_wire(self, max: u16) -> u16 {
        self.left(max) | if self.winded { WINDED_BIT } else { 0 }
    }

    /// The inverse of [`Self::to_wire`]; a value above the pool reads as a full pool.
    pub fn from_wire(wire: u16, max: u16) -> Self {
        Self {
            spent: max.saturating_sub(wire & !WINDED_BIT),
            winded: wire & WINDED_BIT != 0,
        }
    }
}

/// How one kind of body runs: how much faster, and what it costs and recovers per tick.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerRules {
    /// Running step as basis points of the walking step.
    pub step_bps: u32,
    pub drain_per_tick: u16,
    /// Recovery while walking.
    pub walk_regen_per_tick: u16,
    /// Recovery while standing, or while the other body carries the character.
    pub rest_regen_per_tick: u16,
}

impl RunnerRules {
    fn is_valid(self, max: u16) -> bool {
        (WHOLE_BPS + 1..=3 * WHOLE_BPS).contains(&self.step_bps)
            && (1..=max).contains(&self.drain_per_tick)
            && (1..=max).contains(&self.walk_regen_per_tick)
            && (self.walk_regen_per_tick..=max).contains(&self.rest_regen_per_tick)
    }
}

/// Running and stamina tuning, authored in content.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunRules {
    /// The size of every stamina pool.
    pub stamina_max: u16,
    /// A winded body runs again once it has this much.
    pub recover_at: u16,
    pub explorer: RunnerRules,
    pub mount: RunnerRules,
}

impl RunRules {
    pub fn is_valid(&self) -> bool {
        (1..=MAX_STAMINA).contains(&self.stamina_max)
            && (1..=self.stamina_max).contains(&self.recover_at)
            && self.explorer.is_valid(self.stamina_max)
            && self.mount.is_valid(self.stamina_max)
    }

    fn runner(&self, runner: Runner) -> RunnerRules {
        match runner {
            Runner::Explorer => self.explorer,
            Runner::Mount => self.mount,
        }
    }

    /// The running step of a body that walks `walk_step_cm` per tick, within the movement
    /// bound and never slower than the walk.
    pub fn run_step_cm(&self, runner: Runner, walk_step_cm: i32) -> i32 {
        let walk = u32::try_from(walk_step_cm.max(0)).unwrap_or(0);
        let run = (walk * self.runner(runner).step_bps + WHOLE_BPS / 2) / WHOLE_BPS;
        i32::try_from(run)
            .unwrap_or(crate::MAX_STEP_CM)
            .clamp(walk_step_cm, crate::MAX_STEP_CM)
    }

    /// Advance the carrying body one tick and say whether it runs. `moving` is whether a
    /// direction is held: a body pressed against a wall still spends.
    pub fn carry(&self, runner: Runner, stamina: &mut Stamina, moving: bool, pace: Pace) -> bool {
        let rules = self.runner(runner);
        let max = self.stamina_max;
        let runs = pace == Pace::Run && moving && !stamina.winded && stamina.spent < max;
        if runs {
            stamina.spent = stamina.spent.saturating_add(rules.drain_per_tick).min(max);
            stamina.winded = stamina.spent == max;
        } else {
            let regen = if moving {
                rules.walk_regen_per_tick
            } else {
                rules.rest_regen_per_tick
            };
            self.recover(stamina, regen);
        }
        runs
    }

    /// Advance a body that carries nobody this tick: it rests.
    pub fn rest(&self, runner: Runner, stamina: &mut Stamina) {
        self.recover(stamina, self.runner(runner).rest_regen_per_tick);
    }

    fn recover(&self, stamina: &mut Stamina, regen: u16) {
        stamina.spent = stamina.spent.min(self.stamina_max).saturating_sub(regen);
        if stamina.winded && stamina.left(self.stamina_max) >= self.recover_at {
            stamina.winded = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> RunRules {
        RunRules {
            stamina_max: 1000,
            recover_at: 250,
            explorer: RunnerRules {
                step_bps: 16_400,
                drain_per_tick: 5,
                walk_regen_per_tick: 2,
                rest_regen_per_tick: 4,
            },
            mount: RunnerRules {
                step_bps: 14_000,
                drain_per_tick: 4,
                walk_regen_per_tick: 2,
                rest_regen_per_tick: 4,
            },
        }
    }

    /// C011-I09: a held run spends the pool at the authored rate, then the body is winded
    /// and walks until it has recovered the authored share.
    #[test]
    fn adr0062_a_run_spends_the_pool_then_the_body_walks_until_it_recovers() {
        let rules = rules();
        assert!(rules.is_valid());
        let mut stamina = Stamina::default();
        for tick in 0..200 {
            assert!(
                rules.carry(Runner::Explorer, &mut stamina, true, Pace::Run),
                "tick {tick} should run"
            );
        }
        assert!(stamina.winded());
        assert_eq!(stamina.left(1000), 0);
        // Still holding run: it walks and recovers at the walking rate, 250 at 2 a tick.
        for tick in 0..125 {
            assert!(
                !rules.carry(Runner::Explorer, &mut stamina, true, Pace::Run),
                "recovery tick {tick} must walk while winded"
            );
        }
        assert!(!stamina.winded());
        assert_eq!(stamina.left(1000), 250);
        assert!(rules.carry(Runner::Explorer, &mut stamina, true, Pace::Run));
    }

    /// C011-I09: standing recovers faster than walking, and a pool never overfills.
    #[test]
    fn adr0062_rest_recovers_faster_than_a_walk_and_stops_at_the_pool() {
        let rules = rules();
        let spent = |ticks: usize| {
            let mut stamina = Stamina::default();
            for _ in 0..ticks {
                rules.carry(Runner::Mount, &mut stamina, true, Pace::Run);
            }
            stamina
        };
        let (mut walking, mut resting) = (spent(100), spent(100));
        assert_eq!(walking.left(1000), 600);
        for _ in 0..50 {
            rules.carry(Runner::Mount, &mut walking, true, Pace::Walk);
            rules.rest(Runner::Mount, &mut resting);
        }
        assert_eq!((walking.left(1000), resting.left(1000)), (700, 800));
        for _ in 0..1000 {
            rules.rest(Runner::Mount, &mut resting);
        }
        assert_eq!(resting, Stamina::default());
    }

    /// C011-I09, C011-I02: neither a neutral direction nor a walking pace runs or spends.
    #[test]
    fn adr0062_only_a_held_direction_at_a_running_pace_runs() {
        let rules = rules();
        let mut stamina = Stamina::default();
        assert!(!rules.carry(Runner::Explorer, &mut stamina, false, Pace::Run));
        assert!(!rules.carry(Runner::Explorer, &mut stamina, true, Pace::Walk));
        assert_eq!(stamina, Stamina::default());
        assert!(rules.carry(Runner::Explorer, &mut stamina, true, Pace::Run));
    }

    /// C011-I09, C011-I03: the running step scales the walking step inside the movement bound.
    #[test]
    fn adr0062_the_running_step_scales_the_walk_within_the_movement_bound() {
        let rules = rules();
        assert_eq!(rules.run_step_cm(Runner::Explorer, 11), 18);
        assert_eq!(rules.run_step_cm(Runner::Mount, 15), 21);
        assert_eq!(rules.run_step_cm(Runner::Mount, 90), crate::MAX_STEP_CM);
        assert_eq!(rules.run_step_cm(Runner::Mount, 2), 3);
    }

    /// C011-I09, C009-I04: the owner's view carries what is left and the winded flag in one
    /// bounded value, which prediction starts from.
    #[test]
    fn adr0062_the_wire_value_round_trips_stamina() {
        let rules = rules();
        let mut stamina = Stamina::default();
        for _ in 0..200 {
            rules.carry(Runner::Explorer, &mut stamina, true, Pace::Run);
        }
        for _ in 0..10 {
            rules.carry(Runner::Explorer, &mut stamina, true, Pace::Run);
        }
        let wire = stamina.to_wire(1000);
        assert_eq!(wire, 20 | 0x8000);
        assert_eq!(Stamina::from_wire(wire, 1000), stamina);
        assert_eq!(Stamina::from_wire(1000, 1000), Stamina::default());
        assert_eq!(Stamina::from_wire(4000, 1000), Stamina::default());
    }

    /// C011-I09, C011-I07: tuning outside its bounds is invalid.
    #[test]
    fn adr0062_tuning_outside_its_bounds_is_invalid() {
        let mut slow = rules();
        slow.explorer.step_bps = 10_000;
        assert!(!slow.is_valid());
        let mut never = rules();
        never.recover_at = 1001;
        assert!(!never.is_valid());
        let mut backwards = rules();
        backwards.mount.rest_regen_per_tick = 1;
        assert!(!backwards.is_valid());
    }
}
