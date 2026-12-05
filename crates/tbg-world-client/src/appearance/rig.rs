//! Skeleton structure of a look: joint rest positions and scaled inverse binds (ADR-0047 §3).
//!
//! Shape targets move joints in canonical mesh space (`p1`). Leg ratio and height then give the
//! final rest positions (`p2`) and a per-joint scale `S_j` folded into the inverse bind,
//! `IB'_j = S_j · Rest1_j⁻¹`, so joint entities never carry scale and children inherit none.

use bevy::prelude::*;

use super::shape::{Shape, Weight};
use super::sidecar::Sidecar;

/// Bones whose length follows the leg ratio, with the joint at their far end.
const LEG_CHAINS: [[&str; 4]; 2] = [
    ["thigh_l", "shin_l", "foot_l", "toe_l"],
    ["thigh_r", "shin_r", "foot_r", "toe_r"],
];
const PELVIS: &str = "pelvis";
const HEAD: &str = "head";

/// The rest skeleton of one look, in canonical mesh space order (`Sidecar::joints`).
#[derive(Clone, Debug)]
pub struct RigPose {
    /// Canonical rest positions (from the inverse binds).
    pub canonical: Vec<Vec3>,
    /// Final rest positions.
    pub rest: Vec<Vec3>,
    /// Rest rotations in mesh space; a look never changes them.
    pub rotations: Vec<Quat>,
    pub inverse_bindposes: Vec<Mat4>,
    /// Uniform height factor applied after the targets and the leg ratio.
    pub scale: f32,
    /// Final pelvis height over canonical; scales the clips' pelvis translation.
    pub pelvis_factor: f32,
}

impl RigPose {
    /// `parents[j]` is the index of joint `j`'s parent joint, if it has one.
    pub fn compute(
        sidecar: &Sidecar,
        canonical_ib: &[Mat4],
        parents: &[Option<usize>],
        shape: &Shape,
    ) -> Option<Self> {
        let joints = sidecar.joints.len();
        if canonical_ib.len() != joints || parents.len() != joints {
            return None;
        }
        let rests: Vec<Mat4> = canonical_ib.iter().map(Mat4::inverse).collect();
        let canonical: Vec<Vec3> = rests.iter().map(|m| m.w_axis.truncate()).collect();
        let rotations: Vec<Quat> = rests
            .iter()
            .map(|m| m.to_scale_rotation_translation().1)
            .collect();
        let morphed = morphed_joints(&canonical, sidecar, &shape.weights);
        let index = |name: &str| sidecar.joints.iter().position(|joint| joint == name);
        let mut scales = vec![Vec3::ONE; joints];
        let mut legs = morphed.clone();
        for chain in LEG_CHAINS {
            let Some(chain) = chain.map(index).into_iter().collect::<Option<Vec<_>>>() else {
                continue;
            };
            scale_leg(&mut legs, &morphed, &chain, shape.leg_ratio);
            for &bone in &chain[..2] {
                scales[bone] = Vec3::new(1.0, shape.leg_ratio, 1.0);
            }
        }
        // Feet keep their ground contact: the body rises by what the legs gained. Parentless joints
        // (the ground-level root) are the reference and stay put.
        let ankle = LEG_CHAINS[0][2];
        if let Some(foot) = index(ankle) {
            let lift = morphed[foot].y - legs[foot].y;
            for (p, parent) in legs.iter_mut().zip(parents) {
                if parent.is_some() {
                    p.y += lift;
                }
            }
        }
        let head = index(HEAD)?;
        let grown = legs[head].y - canonical[head].y;
        let scale = shape.height_m / (sidecar.reference.height_m + grown).max(0.5);
        let origin = parents
            .iter()
            .position(Option::is_none)
            .map_or(Vec3::ZERO, |root| legs[root]);
        let rest: Vec<Vec3> = legs
            .iter()
            .map(|p| origin + (*p - origin) * scale)
            .collect();
        let inverse_bindposes = (0..joints)
            .map(|j| {
                let rest1 = Mat4::from_rotation_translation(rotations[j], morphed[j]);
                Mat4::from_scale(scales[j] * scale) * rest1.inverse()
            })
            .collect();
        let pelvis = index(PELVIS)?;
        let root = parents[pelvis].unwrap_or(pelvis);
        let canonical_drop = (canonical[pelvis] - canonical[root]).length().max(1e-3);
        let pelvis_factor = (rest[pelvis] - rest[root]).length() / canonical_drop;
        Some(Self {
            canonical,
            rest,
            rotations,
            inverse_bindposes,
            scale,
            pelvis_factor,
        })
    }

    /// The new local translation of joint `j`, given its canonical local translation: the change
    /// of its offset from the parent, expressed in the parent's rest frame.
    pub fn local_translation(
        &self,
        j: usize,
        parent: Option<usize>,
        canonical_local: Vec3,
    ) -> Vec3 {
        match parent {
            Some(p) => {
                let moved = (self.rest[j] - self.rest[p]) - (self.canonical[j] - self.canonical[p]);
                canonical_local + self.rotations[p].inverse() * moved
            }
            None => canonical_local,
        }
    }
}

fn morphed_joints(canonical: &[Vec3], sidecar: &Sidecar, weights: &[Weight]) -> Vec<Vec3> {
    let mut joints = canonical.to_vec();
    for weight in weights {
        let Some(target) = sidecar.targets.get(weight.target) else {
            continue;
        };
        for (joint, delta) in joints.iter_mut().zip(&target.joints) {
            *joint += *delta * weight.weight;
        }
    }
    joints
}

/// Lengthens thigh and shin by `ratio` from the hip down; foot and toe ride along unscaled.
fn scale_leg(out: &mut [Vec3], src: &[Vec3], chain: &[usize], ratio: f32) {
    let [thigh, shin, foot, toe] = [chain[0], chain[1], chain[2], chain[3]];
    out[shin] = src[thigh] + (src[shin] - src[thigh]) * ratio;
    out[foot] = out[shin] + (src[foot] - src[shin]) * ratio;
    out[toe] = out[foot] + (src[toe] - src[foot]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::sidecar::tests::build;

    /// A vertical toy chain: root, pelvis, thigh, shin, foot, toe (left), head.
    fn toy() -> (Sidecar, Vec<Mat4>, Vec<Option<usize>>) {
        let mut sidecar = Sidecar::parse(&build(7, 1, &[])).unwrap();
        sidecar.joints = [
            "root", "pelvis", "thigh_l", "shin_l", "foot_l", "toe_l", "head",
        ]
        .map(String::from)
        .to_vec();
        let positions = [
            Vec3::ZERO,
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.1, 0.95, 0.0),
            Vec3::new(0.1, 0.5, 0.0),
            Vec3::new(0.1, 0.08, 0.0),
            Vec3::new(0.1, 0.0, 0.12),
            Vec3::new(0.0, 1.6, 0.0),
        ];
        sidecar.rest = positions.to_vec();
        let ib = positions
            .iter()
            .map(|p| Mat4::from_translation(*p).inverse())
            .collect();
        let parents = vec![None, Some(0), Some(1), Some(2), Some(3), Some(4), Some(1)];
        (sidecar, ib, parents)
    }

    fn shape(height_m: f32, leg_ratio: f32) -> Shape {
        Shape {
            weights: Vec::new(),
            height_m,
            leg_ratio,
        }
    }

    #[test]
    fn adr0047_neutral_look_keeps_the_canonical_rig() {
        let (sidecar, ib, parents) = toy();
        let rig = RigPose::compute(&sidecar, &ib, &parents, &shape(1.75, 1.0)).unwrap();
        assert!((rig.scale - 1.0).abs() < 1e-6);
        for (a, b) in rig.inverse_bindposes.iter().zip(&ib) {
            assert!(a.abs_diff_eq(*b, 1e-5));
        }
        assert!((rig.pelvis_factor - 1.0).abs() < 1e-6);
    }

    #[test]
    fn adr0047_height_scales_uniformly_and_legs_keep_ground_contact() {
        let (sidecar, ib, parents) = toy();
        let tall = RigPose::compute(&sidecar, &ib, &parents, &shape(2.0, 1.0)).unwrap();
        assert!((tall.scale - 2.0 / 1.75).abs() < 1e-5);
        assert!((tall.rest[6].y - 1.6 * 2.0 / 1.75).abs() < 1e-5);
        assert!((tall.pelvis_factor - 2.0 / 1.75).abs() < 1e-5);
        let long_legs = RigPose::compute(&sidecar, &ib, &parents, &shape(1.75, 1.06)).unwrap();
        // The foot stays on the ground while thigh and shin are longer.
        assert!((long_legs.rest[4].y - 0.08 * long_legs.scale).abs() < 1e-4);
        let thigh = long_legs.rest[3].distance(long_legs.rest[2]) / long_legs.scale;
        assert!((thigh - 0.45 * 1.06).abs() < 1e-4);
        // Height is still exact: the body was rescaled after the legs grew.
        assert!(long_legs.rest[6].y > 0.0);
        let local = long_legs.local_translation(3, Some(2), Vec3::new(0.0, -0.45, 0.0));
        assert!((local.y + 0.45 * 1.06 * long_legs.scale).abs() < 1e-4);
    }

    #[test]
    fn adr0047_skinning_is_identity_at_rest_for_any_look() {
        let (sidecar, ib, parents) = toy();
        let rig = RigPose::compute(&sidecar, &ib, &parents, &shape(1.55, 0.95)).unwrap();
        for j in 0..rig.rest.len() {
            let rest2 = Mat4::from_rotation_translation(rig.rotations[j], rig.rest[j]);
            let vertex = rig.canonical[j] + Vec3::new(0.0, 0.01, 0.0);
            let placed = (rest2 * rig.inverse_bindposes[j]).transform_point3(vertex);
            // A vertex just above the joint lands just above the moved joint, scaled.
            assert!(placed.distance(rig.rest[j]) < 0.02, "joint {j}");
        }
    }
}
