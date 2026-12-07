//! Support intervals measured on the published mount clips, in fractions of one stride.

use super::super::mount_profile::{MountFamily, MountProfile};

/// One measured row: walk/run duty, fore duty, fore onsets `[[walk L, R], [run L, R]]`,
/// touchdown lag `[walk, run]`, planted toe heights `[hind, fore]` (m), follow-through response.
type Row = (
    [f32; 2],
    Option<[f32; 2]>,
    [[f32; 2]; 2],
    [f32; 2],
    [f32; 2],
    f32,
);

const BIPED: [[f32; 2]; 2] = [[0.0, 0.5]; 2];
const RAPTOR: Row = ([0.56, 0.42], None, BIPED, [0.0; 2], [0.0456; 2], 16.0);
const CARNOTAURUS: Row = ([0.58, 0.45], None, BIPED, [0.0; 2], [0.0641; 2], 11.0);
const TYRANNOSAURUS: Row = ([0.64, 0.48], None, BIPED, [0.0; 2], [0.095; 2], 9.5);
const BRONTOSAURUS: Row = (
    [0.66, 0.52],
    Some([0.64, 0.50]),
    [[0.25, 0.75], [0.25, 0.75]],
    [0.04, 0.04],
    [0.125; 2],
    6.5,
);
const ANKYLOSAURUS: Row = (
    [0.605, 0.36],
    Some([0.495, 0.367]),
    [[0.265, 0.765], [0.55, 0.05]],
    [0.075, 0.05],
    [0.119; 2],
    8.0,
);
// ADR-0049 forms, measured on each published Walk/Run clip with `gait_check.py --markers` (the
// same run reproduces the Ankylosaurus row). The crested hand rolls on its heel, so the
// Parasaurolophus forefoot bears weight for only a third of the stride.
const PARASAUROLOPHUS: [Row; 3] = [
    (
        [0.536, 0.333],
        Some([0.294, 0.217]),
        [[0.371, 0.879], [0.617, 0.108]],
        [0.065, 0.067],
        [0.0505, 0.0325],
        10.0,
    ),
    (
        [0.568, 0.367],
        Some([0.318, 0.233]),
        [[0.371, 0.871], [0.617, 0.117]],
        [0.061, 0.050],
        [0.0556, 0.0374],
        10.0,
    ),
    (
        [0.607, 0.367],
        Some([0.321, 0.225]),
        [[0.386, 0.886], [0.617, 0.117]],
        [0.043, 0.050],
        [0.0696, 0.0483],
        9.5,
    ),
];
const TRICERATOPS: [Row; 3] = [
    (
        [0.477, 0.317],
        Some([0.461, 0.275]),
        [[0.250, 0.750], [0.558, 0.058]],
        [0.094, 0.083],
        [0.0715, 0.0618],
        8.5,
    ),
    (
        [0.493, 0.325],
        Some([0.471, 0.287]),
        [[0.243, 0.743], [0.558, 0.050]],
        [0.088, 0.083],
        [0.0857, 0.0749],
        8.0,
    ),
    (
        [0.507, 0.317],
        Some([0.472, 0.296]),
        [[0.250, 0.750], [0.558, 0.058]],
        [0.083, 0.075],
        [0.0969, 0.0849],
        7.5,
    ),
];

#[derive(Clone, Copy)]
pub(super) struct Contacts {
    pub duty: [f32; 2],
    fore_duty: Option<[f32; 2]>,
    /// Left and right fore-foot touchdowns in the walk and in the run.
    fore_onsets: [[f32; 2]; 2],
    touchdown: [f32; 2],
    /// Planted toe-joint height above the soil, hind then fore.
    toe_heights: [f32; 2],
    pub response: f32,
}

impl Contacts {
    /// The support pattern of a published mount model; each ADR-0049 form has its own.
    pub fn for_asset(asset_id: &str) -> Self {
        let form = usize::from(asset_id.ends_with("_adult"))
            + 2 * usize::from(asset_id.ends_with("_alpha"));
        let row = match MountProfile::for_asset_id(asset_id).family {
            MountFamily::Raptor => RAPTOR,
            MountFamily::Carnotaurus => CARNOTAURUS,
            MountFamily::Ankylosaurus => ANKYLOSAURUS,
            MountFamily::Parasaurolophus => PARASAUROLOPHUS[form],
            MountFamily::Triceratops => TRICERATOPS[form],
            MountFamily::Tyrannosaurus => TYRANNOSAURUS,
            MountFamily::Brontosaurus => BRONTOSAURUS,
        };
        let (duty, fore_duty, fore_onsets, touchdown, toe_heights, response) = row;
        Self {
            duty,
            fore_duty,
            fore_onsets,
            touchdown,
            toe_heights,
            response,
        }
    }

    /// Planted toe height of foot `index` (hind left, hind right, fore left, fore right).
    pub fn toe_height(self, index: usize) -> f32 {
        self.toe_heights[usize::from(index >= 2)]
    }

    /// Align opposing touchdowns and midstance while leaving each pure gait at its authored speed.
    pub fn clip_phases(self, phase: f32, run: f32, target_duties: [f32; 2]) -> [f32; 2] {
        let current = self.duty[0] + (self.duty[1] - self.duty[0]) * run;
        target_duties.map(|dest| warp(phase, current, dest))
    }

    /// Armored hind feet finish reaching the ground after the nominal first animation key.
    /// The game clock and seated rider both count from actual touchdown.
    pub fn source_phases(self, relative: [f32; 2]) -> [f32; 2] {
        [
            (relative[0] + self.touchdown[0]).fract(),
            (relative[1] + self.touchdown[1]).fract(),
        ]
    }

    fn onsets(self, run: bool) -> [f32; 4] {
        let [left, right] = self.fore_onsets[usize::from(run)];
        [0.0, 0.50, left, right]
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
            let duty = match (i >= 2, self.fore_duty) {
                (true, Some(duty)) => duty,
                (true, None) => return 0.0,
                _ => self.duty,
            };
            let walk = stance((phases[0] - walk_feet[i]).rem_euclid(1.0), duty[0]);
            let fast = stance((phases[1] - run_feet[i]).rem_euclid(1.0), duty[1]);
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
        for asset in [
            "raptor_forest",
            "carnotaurus_forest",
            "ankylosaurus_moss",
            "parasaurolophus_young",
            "parasaurolophus_alpha",
            "triceratops_adult",
            "tyrannosaurus_mount",
            "brontosaurus_mount",
        ] {
            let contacts = Contacts::for_asset(asset);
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
        let contacts = Contacts::for_asset("ankylosaurus_moss");
        assert_eq!(contacts.landing_markers(0.0), [0.0, 0.5, 0.265, 0.765]);
        assert_eq!(contacts.landing_markers(1.0), [0.0, 0.5, 0.55, 0.05]);
        assert_eq!(contacts.source_phases([0.0; 2]), [0.075, 0.05]);
        let feet = contacts.weights([0.32; 2], 0.0);
        assert!(feet[0] > 0.99 && feet[2] > 0.99);
        let raptor = Contacts::for_asset("raptor_forest");
        assert_eq!(raptor.weights([0.46; 2], 1.0), [0.0; 4]);
    }
}
