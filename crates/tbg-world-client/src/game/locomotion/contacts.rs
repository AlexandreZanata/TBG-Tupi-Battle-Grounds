//! Support intervals measured on the published mount clips, in fractions of one stride.

use super::super::mount_profile::MountFamily;

#[derive(Clone, Copy)]
pub(super) struct Contacts {
    pub duty: [f32; 2],
    fore: bool,
    pub toe_height: f32,
    pub response: f32,
}

impl Contacts {
    pub fn for_family(family: MountFamily) -> Self {
        let (duty, fore, toe_height, response) = match family {
            MountFamily::Raptor => ([0.56, 0.42], false, 0.045, 16.0),
            MountFamily::Carnotaurus => ([0.58, 0.45], false, 0.060, 11.0),
            MountFamily::Ankylosaurus => ([0.70, 0.50], true, 0.119, 8.0),
        };
        Self {
            duty,
            fore,
            toe_height,
            response,
        }
    }

    /// Align opposing touchdowns and midstance while leaving each pure gait at its authored speed.
    pub fn clip_phases(self, phase: f32, run: f32, target_duties: [f32; 2]) -> [f32; 2] {
        let current = self.duty[0] + (self.duty[1] - self.duty[0]) * run;
        target_duties.map(|dest| warp(phase, current, dest))
    }

    fn onsets(self, run: bool) -> [f32; 4] {
        if !self.fore {
            [0.0, 0.50, 0.0, 0.50]
        } else if run {
            [0.0, 0.50, 0.56, 0.06]
        } else {
            [0.0, 0.50, 0.25, 0.75]
        }
    }

    pub fn landing_markers(self, run: f32) -> [f32; 4] {
        let choose_run = run >= 0.5;
        let duty = self.duty[usize::from(choose_run)];
        let blended = self.duty[0] + (self.duty[1] - self.duty[0]) * run;
        self.onsets(choose_run)
            .map(|phase| warp(phase, duty, blended))
    }

    pub fn weights(self, phases: [f32; 2], run: f32) -> [f32; 4] {
        let walk_feet = self.onsets(false);
        let run_feet = self.onsets(true);
        std::array::from_fn(|i| {
            if i >= 2 && !self.fore {
                return 0.0;
            }
            let walk = stance((phases[0] - walk_feet[i]).rem_euclid(1.0), self.duty[0]);
            let fast = stance((phases[1] - run_feet[i]).rem_euclid(1.0), self.duty[1]);
            walk + (fast - walk) * run
        })
    }
}

fn warp(phase: f32, from_duty: f32, to_duty: f32) -> f32 {
    if from_duty == to_duty {
        return phase;
    }
    let half = (phase * 2.0).floor() * 0.5;
    let local = (phase - half) * 2.0;
    let mapped = if local <= from_duty {
        local * to_duty / from_duty
    } else {
        to_duty + (local - from_duty) * (1.0 - to_duty) / (1.0 - from_duty)
    };
    half + mapped * 0.5
}

fn stance(age: f32, duration: f32) -> f32 {
    let t = (age.min(duration - age) / 0.045).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_contacts_and_midstance_remain_aligned_through_blends() {
        for family in [
            MountFamily::Raptor,
            MountFamily::Carnotaurus,
            MountFamily::Ankylosaurus,
        ] {
            let contacts = Contacts::for_family(family);
            for run in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let duty = contacts.duty[0] + run * (contacts.duty[1] - contacts.duty[0]);
                for touchdown in [0.0, 0.5] {
                    assert_eq!(
                        contacts.clip_phases(touchdown, run, contacts.duty),
                        [touchdown; 2]
                    );
                    let phases = contacts.clip_phases(touchdown + 0.5 * duty, run, contacts.duty);
                    for (phase, authored) in phases.into_iter().zip(contacts.duty) {
                        assert!((phase - touchdown - authored * 0.5).abs() < 0.00001);
                    }
                }
            }
        }
    }

    #[test]
    fn armored_walk_has_four_contacts_and_run_changes_the_foreleg_sequence() {
        let contacts = Contacts::for_family(MountFamily::Ankylosaurus);
        assert_eq!(contacts.landing_markers(0.0), [0.0, 0.5, 0.25, 0.75]);
        assert_eq!(contacts.landing_markers(1.0), [0.0, 0.5, 0.56, 0.06]);
        let feet = contacts.weights([0.3; 2], 0.0);
        assert!(feet[0] > 0.99 && feet[2] > 0.99);
        let raptor = Contacts::for_family(MountFamily::Raptor);
        assert_eq!(raptor.weights([0.46; 2], 1.0), [0.0; 4]);
    }
}
