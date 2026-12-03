//! Contextual idle scheduler: occasional weighted actions, chosen by time and state, never per frame.

use super::{
    gesture::{self, Pose},
    profile::Profile,
};

#[derive(Clone, Copy, Debug)]
struct Active {
    action: usize,
    elapsed: f32,
    seconds: f32,
    side: f32,
    clip: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Schedule {
    rng: u64,
    /// Seconds of rest left before the next action becomes eligible.
    wait: f32,
    active: Option<Active>,
    /// The previous action, so the same one is not chosen twice in a row.
    last: Option<usize>,
    /// 1 while an action plays freely; falls to 0 in a fifth of a second when gameplay interrupts.
    weight: f32,
    stance: (f32, f32),
}

/// Seconds for an interrupted action to hand the body back to gameplay.
const INTERRUPT_SECONDS: f32 = 0.2;

impl Schedule {
    /// The seed comes from the authoritative lifetime, so every client draws the same sequence.
    pub(super) fn new(profile: &Profile, seed: u64) -> Self {
        let mut schedule = Self {
            rng: seed ^ 0x9E37_79B9_7F4A_7C15,
            wait: 0.0,
            active: None,
            last: None,
            weight: 0.0,
            stance: (0.0, 0.0),
        };
        schedule.unit();
        // The first action lands anywhere inside one interval, which spreads a herd out.
        schedule.wait = profile.interval_seconds[1] * schedule.unit();
        schedule
    }

    /// SplitMix64: small, seedable and identical on every target.
    pub(super) fn unit(&mut self) -> f32 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn between(&mut self, range: [f32; 2]) -> f32 {
        range[0] + (range[1] - range[0]) * self.unit()
    }

    pub(super) fn step(
        &mut self,
        profile: &Profile,
        resting: bool,
        mounted: bool,
        has_clip: &dyn Fn(&str) -> bool,
        dt: f32,
    ) {
        let dt = dt.clamp(0.0, 0.25);
        if !resting {
            self.weight = (self.weight - dt / INTERRUPT_SECONDS).max(0.0);
            if let Some(active) = self.active {
                // A half-made weight shift stops where it is instead of snapping to either side.
                let lean = gesture::lean(
                    self.stance.0,
                    self.stance.1,
                    active.elapsed / active.seconds,
                );
                if profile.actions[active.action].gesture.shifts_stance() {
                    self.stance = (lean, lean);
                }
                if self.weight == 0.0 {
                    self.active = None;
                    // Part of a new interval must pass before the body fidgets again.
                    self.wait = self.between(profile.interval_seconds) * 0.5;
                }
            }
            // Travel and action straighten the torso again.
            let upright = self.stance.1 * (-dt / 0.35).exp();
            self.stance = (upright, upright);
            return;
        }
        if let Some(active) = &mut self.active {
            self.weight = (self.weight + dt / INTERRUPT_SECONDS).min(1.0);
            active.elapsed += dt;
            if active.elapsed >= active.seconds {
                let action = &profile.actions[active.action];
                if action.gesture.shifts_stance() {
                    self.stance = (active.side, active.side);
                }
                self.last = Some(active.action);
                self.active = None;
                self.wait = self.between(profile.interval_seconds);
            }
            return;
        }
        self.wait -= dt;
        if self.wait > 0.0 {
            return;
        }
        let Some(action) = self.choose(profile, mounted) else {
            self.wait = self.between(profile.interval_seconds);
            return;
        };
        let chosen = &profile.actions[action];
        let side = if chosen.gesture.shifts_stance() && self.stance.1 != 0.0 {
            -self.stance.1
        } else if self.unit() < 0.5 {
            -1.0
        } else {
            1.0
        };
        if chosen.gesture.shifts_stance() {
            self.stance = (self.stance.1, side);
        }
        self.active = Some(Active {
            action,
            elapsed: 0.0,
            seconds: self.between(chosen.seconds),
            side,
            clip: chosen.clip.as_deref().is_some_and(has_clip),
        });
        self.weight = 1.0;
    }

    /// A weighted draw over the actions this context allows, skipping the previous one.
    fn choose(&mut self, profile: &Profile, mounted: bool) -> Option<usize> {
        let allowed = |index: usize| !mounted || profile.actions[index].mounted;
        let options = (0..profile.actions.len()).filter(|i| allowed(*i)).count();
        let last = self.last;
        let open = |index: usize| allowed(index) && (options < 2 || last != Some(index));
        let total: u32 = (0..profile.actions.len())
            .filter(|i| open(*i))
            .map(|i| profile.actions[i].weight)
            .sum();
        if total == 0 {
            return None;
        }
        let mut ticket = (self.unit() * total as f32) as u32;
        for index in (0..profile.actions.len()).filter(|i| open(*i)) {
            let weight = profile.actions[index].weight;
            if ticket < weight {
                return Some(index);
            }
            ticket -= weight;
        }
        None
    }

    /// The offsets of the running action and of the lasting stance.
    pub(super) fn pose(&self, profile: &Profile) -> Pose {
        let Some(active) = self.active else {
            return gesture::stance(self.stance.1, self.stance.1, 1.0);
        };
        let action = &profile.actions[active.action];
        let t = (active.elapsed / active.seconds).clamp(0.0, 1.0);
        let lasting = if action.gesture.shifts_stance() {
            gesture::stance(self.stance.0, self.stance.1, t)
        } else {
            gesture::stance(self.stance.1, self.stance.1, 1.0)
        };
        if active.clip {
            return lasting;
        }
        let transient = action
            .gesture
            .sample(t, active.seconds, action.amount, active.side);
        lasting.plus(transient.scaled(self.weight))
    }

    /// The authored state to blend over idle, with its weight and running time.
    pub(super) fn clip<'a>(&self, profile: &'a Profile) -> Option<(&'a str, f32, f32)> {
        let active = self.active.filter(|active| active.clip)?;
        let state = profile.actions[active.action].clip.as_deref()?;
        let t = active.elapsed / active.seconds;
        // Half a second in and out keeps the head from snapping to the ground and back.
        let edge = (0.5 / active.seconds).min(0.4);
        let fade = (t / edge).min((1.0 - t) / edge).clamp(0.0, 1.0);
        Some((
            state,
            self.weight * fade * fade * (3.0 - 2.0 * fade),
            active.elapsed,
        ))
    }

    #[cfg(test)]
    fn running(&self) -> Option<usize> {
        self.active.map(|active| active.action)
    }
}

#[cfg(test)]
mod tests {
    use super::super::profile::BOOK;
    use super::*;

    fn raptor() -> &'static Profile {
        BOOK.profile(
            BOOK.select("raptor_forest", Some("theropod_light_v1"))
                .unwrap(),
        )
    }

    /// Run for `seconds` at rest and return each started action in order.
    fn history(
        schedule: &mut Schedule,
        profile: &Profile,
        mounted: bool,
        seconds: f32,
    ) -> Vec<usize> {
        let (mut started, mut previous) = (Vec::new(), None);
        for _ in 0..(seconds * 30.0) as usize {
            schedule.step(profile, true, mounted, &|_| false, 1.0 / 30.0);
            let running = schedule.running();
            if running.is_some() && running != previous {
                started.push(running.unwrap());
            }
            previous = running;
        }
        started
    }

    #[test]
    fn actions_are_occasional_varied_and_never_repeat_back_to_back() {
        let profile = raptor();
        let mut schedule = Schedule::new(profile, 42);
        let started = history(&mut schedule, profile, false, 1800.0);
        // Thirty minutes at a 6..16 s interval plus the action itself: roughly one per 14 s.
        assert!((90..=180).contains(&started.len()), "{}", started.len());
        assert!(started.windows(2).all(|pair| pair[0] != pair[1]));
        let distinct: std::collections::BTreeSet<_> = started.iter().collect();
        assert_eq!(distinct.len(), profile.actions.len());
    }

    #[test]
    fn the_same_lifetime_draws_the_same_sequence_and_others_differ() {
        let profile = raptor();
        let a = history(&mut Schedule::new(profile, 7), profile, false, 300.0);
        let b = history(&mut Schedule::new(profile, 7), profile, false, 300.0);
        let c = history(&mut Schedule::new(profile, 8), profile, false, 300.0);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn a_ridden_mount_only_starts_actions_that_allow_it() {
        let profile = raptor();
        let started = history(&mut Schedule::new(profile, 3), profile, true, 900.0);
        assert!(!started.is_empty());
        assert!(started.iter().all(|index| profile.actions[*index].mounted));
    }

    #[test]
    fn gameplay_interrupts_within_a_fifth_of_a_second() {
        let profile = raptor();
        let mut schedule = Schedule::new(profile, 11);
        while schedule.running().is_none() {
            schedule.step(profile, true, false, &|_| false, 1.0 / 60.0);
        }
        for _ in 0..30 {
            schedule.step(profile, true, false, &|_| false, 1.0 / 60.0);
        }
        for _ in 0..13 {
            schedule.step(profile, false, false, &|_| false, 1.0 / 60.0);
        }
        assert!(schedule.running().is_none());
        assert_eq!(schedule.pose(profile), gesture::stance(0.0, 0.0, 1.0));
        // Rest does not restart an action at once.
        schedule.step(profile, true, false, &|_| false, 1.0 / 60.0);
        assert!(schedule.running().is_none());
    }

    #[test]
    fn an_authored_clip_replaces_the_procedural_gesture() {
        let capybara = BOOK.profile(
            BOOK.select("capybara", Some("rodent_quadruped_v1"))
                .unwrap(),
        );
        let mut schedule = Schedule::new(capybara, 5);
        let graze = capybara
            .actions
            .iter()
            .position(|a| a.clip.is_some())
            .unwrap();
        for _ in 0..(600 * 30) {
            schedule.step(capybara, true, false, &|state| state == "graze", 1.0 / 30.0);
            if schedule.running() == Some(graze) {
                break;
            }
        }
        assert_eq!(schedule.running(), Some(graze));
        for _ in 0..60 {
            schedule.step(capybara, true, false, &|state| state == "graze", 1.0 / 30.0);
        }
        let (state, weight, _) = schedule.clip(capybara).unwrap();
        assert_eq!(state, "graze");
        assert!(weight > 0.9);
        assert_eq!(schedule.pose(capybara), gesture::stance(0.0, 0.0, 1.0));
    }
}
