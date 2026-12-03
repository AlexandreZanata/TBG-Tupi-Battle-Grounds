//! Continuous breathing: an effort level that rises with work and recovers slowly, and its cycle.

use super::profile::Breathing;

/// What the body is doing, as far as breathing is concerned.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Effort {
    #[default]
    Rest,
    Walk,
    Run,
    Combat,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Breath {
    /// Position in the cycle, 0..1. It never restarts, so a snapshot cannot reset a breath.
    phase: f32,
    /// 0 at rest, 1 at full effort. Rises in about two seconds, falls over the recovery time.
    exertion: f32,
    /// This individual's resting cycle length, fixed inside the profile's range.
    cycle_seconds: f32,
}

impl Breath {
    /// `unit` values in 0..1 place the individual inside the range and in its own phase.
    pub(super) fn new(profile: &Breathing, length_unit: f32, phase_unit: f32) -> Self {
        let [low, high] = profile.cycle_seconds;
        Self {
            phase: phase_unit.fract(),
            exertion: 0.0,
            cycle_seconds: low + (high - low) * length_unit.clamp(0.0, 1.0),
        }
    }

    pub(super) fn step(&mut self, profile: &Breathing, effort: Effort, dt: f32) {
        let dt = dt.clamp(0.0, 0.25);
        let goal = match effort {
            Effort::Rest => 0.0,
            Effort::Walk => 0.35,
            Effort::Run => 1.0,
            Effort::Combat => 0.8,
        };
        let seconds = if goal > self.exertion {
            2.0
        } else {
            profile.recovery_seconds
        };
        self.exertion += (goal - self.exertion) * (1.0 - (-dt * 3.0 / seconds).exp());
        // Hard work more than doubles the rate; the phase stays continuous through the change.
        let rate = (1.0 + 1.4 * self.exertion) / self.cycle_seconds;
        self.phase = (self.phase + dt * rate).fract();
    }

    /// Breathing depth for the current effort, from the profile's four levels.
    pub(super) fn intensity(&self, profile: &Breathing, effort: Effort) -> f32 {
        let e = self.exertion.clamp(0.0, 1.0);
        // Rest, a steady walk and a full run sit at exertion 0, 0.35 and 1.
        let level = if e < 0.35 {
            profile.rest + (profile.walk - profile.rest) * (e / 0.35)
        } else {
            profile.walk + (profile.run - profile.walk) * ((e - 0.35) / 0.65)
        };
        if effort == Effort::Combat {
            level.max(profile.combat * (e / 0.8).min(1.0))
        } else {
            level
        }
    }

    /// How full the chest is, 0..1: a quick intake, a slower release and a pause that effort removes.
    pub(super) fn fill(&self) -> f32 {
        wave(self.phase, self.exertion)
    }

    /// The same curve a moment earlier, for the belly that leads the chest.
    pub(super) fn belly_fill(&self) -> f32 {
        wave((self.phase + 0.06).fract(), self.exertion)
    }
}

fn ease(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn wave(phase: f32, exertion: f32) -> f32 {
    let pause = 0.18 * (1.0 - exertion.clamp(0.0, 1.0));
    let inhale = 0.36;
    let release = 1.0 - pause;
    if phase < inhale {
        ease(phase / inhale)
    } else if phase < release {
        1.0 - ease((phase - inhale) / (release - inhale))
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HUMAN: Breathing = Breathing {
        cycle_seconds: [3.4, 5.2],
        rest: 0.55,
        walk: 0.7,
        run: 1.0,
        combat: 0.9,
        recovery_seconds: 9.0,
        chest: 0.04,
        lift: 0.03,
    };

    #[test]
    fn resting_cycle_stays_in_range_and_never_jumps() {
        let mut breath = Breath::new(&HUMAN, 0.5, 0.0);
        let (mut cycles, mut last, mut previous) = (0, 0.0, breath.fill());
        for _ in 0..(60 * 120) {
            breath.step(&HUMAN, Effort::Rest, 1.0 / 120.0);
            let fill = breath.fill();
            assert!((0.0..=1.0).contains(&fill));
            assert!((fill - previous).abs() < 0.03, "breathing must not pop");
            if breath.phase < last {
                cycles += 1;
            }
            last = breath.phase;
            previous = fill;
        }
        // A 4.3 s cycle fits about fourteen times into one minute.
        assert!((12..=16).contains(&cycles), "{cycles}");
    }

    #[test]
    fn effort_deepens_and_quickens_then_recovers_gradually() {
        let mut breath = Breath::new(&HUMAN, 0.5, 0.0);
        let rest = breath.intensity(&HUMAN, Effort::Rest);
        for _ in 0..(6 * 60) {
            breath.step(&HUMAN, Effort::Run, 1.0 / 60.0);
        }
        assert!(breath.exertion > 0.95);
        assert!(breath.intensity(&HUMAN, Effort::Run) > rest + 0.3);
        for _ in 0..(3 * 60) {
            breath.step(&HUMAN, Effort::Rest, 1.0 / 60.0);
        }
        let recovering = breath.intensity(&HUMAN, Effort::Rest);
        assert!(
            recovering > rest && breath.exertion > 0.2,
            "recovery is gradual"
        );
        for _ in 0..(60 * 60) {
            breath.step(&HUMAN, Effort::Rest, 1.0 / 60.0);
        }
        assert!((breath.intensity(&HUMAN, Effort::Rest) - rest).abs() < 0.01);
    }

    #[test]
    fn individuals_differ_in_length_and_phase() {
        let a = Breath::new(&HUMAN, 0.1, 0.2);
        let b = Breath::new(&HUMAN, 0.9, 0.7);
        assert!(b.cycle_seconds - a.cycle_seconds > 1.0);
        assert!((a.fill() - b.fill()).abs() > 0.05);
    }
}
