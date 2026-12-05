//! The `humanoid_v2` hand rig and its named pose library (ART-004 0.2.0, ART-015).
//!
//! `assets/presentation/hands.json` is exported from the published characters by
//! `tools/assets/presentation/hands.py`. A digit joint is posed as
//! `rest * second * flex`, the composition the Asset Factory bakes into the clips,
//! so a live grip and an authored clip agree joint for joint.

use std::sync::LazyLock;

use bevy::prelude::*;
use serde::Deserialize;

/// Thumb, index, middle, ring, pinky.
pub(in crate::game) const DIGITS: usize = 5;

/// Per digit `(second, first, middle, last)` in degrees: for fingers the spread and the
/// flexion of each joint from a straight finger, for the thumb its opposition and flexions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::game) struct HandPose(pub [[f32; 4]; DIGITS]);

impl HandPose {
    pub(in crate::game) fn lerp(&self, other: &Self, t: f32) -> Self {
        let mut out = *self;
        for (digit, target) in out.0.iter_mut().zip(other.0) {
            for (value, goal) in digit.iter_mut().zip(target) {
                *value += (goal - *value) * t;
            }
        }
        out
    }
}

#[derive(Deserialize)]
struct RawJoint {
    rest: [f32; 4],
    flex: [f32; 3],
    second: [f32; 3],
}

#[derive(Deserialize)]
struct RawRig {
    schema_version: u32,
    rig: String,
    digits: Vec<String>,
    rest_flexion: std::collections::BTreeMap<String, [f32; 3]>,
    sides: std::collections::BTreeMap<String, Vec<RawJoint>>,
    poses: std::collections::BTreeMap<String, std::collections::BTreeMap<String, [f32; 4]>>,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct DigitJoint {
    pub rest: Quat,
    pub flex: Vec3,
    pub second: Vec3,
}

pub(in crate::game) struct HandRig {
    /// Left then right, in `HandBones` order.
    pub joints: [[DigitJoint; 15]; 2],
    /// Flexion already in the rest hand, per digit and joint (degrees).
    pub rest_flexion: [[f32; 3]; DIGITS],
    pub poses: Vec<(String, HandPose)>,
}

const DIGIT_NAMES: [&str; DIGITS] = ["thumb", "index", "middle", "ring", "pinky"];

impl HandRig {
    fn parse(text: &str) -> Result<Self, String> {
        let raw: RawRig = serde_json::from_str(text).map_err(|error| error.to_string())?;
        if raw.schema_version != 1 || raw.rig != "humanoid_v2" || raw.digits != DIGIT_NAMES {
            return Err("hands.json is not a schema 1 humanoid_v2 hand".to_owned());
        }
        let mut rest_flexion = [[0.0; 3]; DIGITS];
        for (slot, digit) in rest_flexion.iter_mut().zip(DIGIT_NAMES) {
            *slot = *raw.rest_flexion.get(digit).ok_or("missing rest flexion")?;
        }
        let side = |key: &str| -> Result<[DigitJoint; 15], String> {
            let list = raw.sides.get(key).ok_or("missing side")?;
            let joints: Vec<DigitJoint> = list
                .iter()
                .map(|j| DigitJoint {
                    rest: Quat::from_array(j.rest).normalize(),
                    flex: Vec3::from_array(j.flex).normalize_or_zero(),
                    second: Vec3::from_array(j.second).normalize_or_zero(),
                })
                .collect();
            joints
                .try_into()
                .map_err(|_| "a side needs 15 digit joints".to_owned())
        };
        let joints = [side("l")?, side("r")?];
        let mut poses = Vec::new();
        for (name, table) in &raw.poses {
            let mut pose = HandPose::default();
            for (slot, digit) in pose.0.iter_mut().zip(DIGIT_NAMES) {
                *slot = *table.get(digit).ok_or("a pose misses a digit")?;
            }
            poses.push((name.clone(), pose));
        }
        Ok(Self {
            joints,
            rest_flexion,
            poses,
        })
    }

    pub(in crate::game) fn pose(&self, name: &str) -> Option<HandPose> {
        self.poses
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, pose)| *pose)
    }

    /// The local rotation of digit joint `index` (0..15) of `side` (0 left, 1 right) in `pose`.
    pub(in crate::game) fn local(&self, side: usize, index: usize, pose: &HandPose) -> Quat {
        let joint = self.joints[side][index];
        let (digit, phalanx) = (index / 3, index % 3);
        let values = pose.0[digit];
        let flex = (values[1 + phalanx] - self.rest_flexion[digit][phalanx]).to_radians();
        let mut rotation = joint.rest;
        if phalanx == 0 && values[0] != 0.0 {
            rotation *= Quat::from_axis_angle(joint.second, values[0].to_radians());
        }
        (rotation * Quat::from_axis_angle(joint.flex, flex)).normalize()
    }
}

pub(in crate::game) static HANDS: LazyLock<HandRig> = LazyLock::new(|| {
    let bundled = include_str!("../../../../../assets/presentation/hands.json");
    let text = super::authoring_override("hands.json").unwrap_or_else(|| bundled.to_owned());
    HandRig::parse(&text).expect("bundled humanoid_v2 hand rig")
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rest_pose_reproduces_the_bind_pose_and_a_grip_curls_every_finger() {
        let rig = &*HANDS;
        let mut rest = HandPose::default();
        for (digit, slot) in rest.0.iter_mut().enumerate() {
            slot[1..].copy_from_slice(&rig.rest_flexion[digit]);
        }
        for side in 0..2 {
            for index in 0..15 {
                let joint = rig.joints[side][index];
                assert!(rig.local(side, index, &rest).abs_diff_eq(joint.rest, 1e-5));
            }
        }
        // A closed grip rotates each finger joint further around its own flexion axis.
        let grip = rig.pose("ClosedGrip").expect("ClosedGrip");
        for side in 0..2 {
            for index in 3..15 {
                let joint = rig.joints[side][index];
                let turn = joint.rest.inverse() * rig.local(side, index, &grip);
                let (axis, angle) = turn.to_axis_angle();
                assert!(angle > 0.1, "joint {index} barely moved");
                assert!(axis.dot(joint.flex).abs() > 0.6 || index % 3 == 0);
            }
        }
        for name in [
            "BowGrip",
            "BowStringGrip",
            "SidearmGrip",
            "LongWeaponSupport",
        ] {
            assert!(rig.pose(name).is_some(), "{name} is missing");
        }
    }
}
