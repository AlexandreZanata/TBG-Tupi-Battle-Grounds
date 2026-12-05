//! Arm clearance (ART-015 V2): the upper arm, elbow and forearm of an arm the IK moves stay out of
//! its holder's thorax, abdomen, opposite shoulder, neck, head and hips, out of its other arm and
//! out of the mount's body and neck. Like the leg's flank clearance (`clearance.rs`) it measures
//! the limb's continuous segments, never the hand alone, against a handful of capsules; the arm
//! solver (`arm.rs`) weighs the result among the elbow swivels and grip rolls it already tries, so
//! the palm stays on its target and the bones keep their lengths.

use bevy::prelude::*;

use super::bone_frames::BoneFrames;
use super::clearance::closest_points;
use super::volumes::{BodyCapsule, Bone, Capsule, ProxyFrames, VOLUMES, place_body};
use crate::assets::AimBones;
use crate::game::presentation::profile::Side;

/// What a volume stands for, and so how much an arm may press into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Region {
    Thorax,
    Abdomen,
    Shoulder,
    Neck,
    Head,
    Hip,
    /// The other arm.
    Arm,
    Mount,
}

impl Region {
    /// How far an arm segment may overlap this region's capsule before the overlap counts
    /// (meters). The proxies hold each body's flesh out to its 96th percentile, so a relaxed arm
    /// hanging against the side, as the idle clips hold it, already overlaps the trunk's capsules
    /// by about this much: the allowances were read off the clips' own rest, walk, run and riding
    /// poses (`docs/evidence/ORIGINS-REST-POSES-AND-ARM-CLEARANCE.md`), which the skinned mesh shows
    /// clear. The face and neck get the least.
    const fn allowance(self) -> f32 {
        match self {
            Self::Thorax | Self::Abdomen => 0.024,
            Self::Hip => 0.035,
            Self::Shoulder | Self::Arm => 0.015,
            Self::Neck | Self::Head => 0.005,
            Self::Mount => 0.01,
        }
    }

    fn of(name: &str) -> Option<Self> {
        Some(match name {
            n if n.starts_with("chest") => Self::Thorax,
            n if n.starts_with("abdomen") => Self::Abdomen,
            "neck" => Self::Neck,
            n if n.starts_with("head") => Self::Head,
            _ => return None,
        })
    }
}

/// The share of the upper arm, from the shoulder, that is not measured: the shoulder joint sits
/// inside the chest's capsules by construction, and the armpit is measured from here on.
const UPPER_FROM: f32 = 0.3;
/// The share of the forearm, from the elbow, that is measured: the wrist and hand may touch what
/// they hold or rest on (a saddle horn, a thigh, a stock).
const FORE_TO: f32 = 0.75;
/// The other arm's forearm is measured up to here: two hands meet on a two-handed weapon.
const OTHER_FORE_TO: f32 = 0.5;
/// The most volumes one arm is measured against.
const MOST: usize = 14;

/// One volume an arm stays out of.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct Obstacle {
    pub capsule: Capsule,
    pub region: Region,
}

/// How an arm stands against its volumes: the worst overlap beyond its region's allowance
/// (positive inside, negative the margin left), the direction that leaves it and the region.
#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct Contact {
    pub depth: f32,
    pub away: Vec3,
    pub region: Region,
}

impl Contact {
    const CLEAR: Self = Self {
        depth: -1.0,
        away: Vec3::ZERO,
        region: Region::Thorax,
    };
}

/// The volumes one arm is kept out of this frame, in world space, and the arm's own radii.
#[derive(Clone, Debug)]
pub(in crate::game) struct ArmGuard {
    obstacles: [Option<Obstacle>; MOST],
    upper_r: f32,
    fore_r: f32,
}

/// What a guard needs that is not on the skeleton: the body's measured volumes and the mount's.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct Surroundings<'a> {
    /// The human's asset id, for its measured volumes.
    pub body_id: &'a str,
    /// The mount's torso and neck in world space while seated.
    pub mount: [Option<Capsule>; 2],
    /// Scale of the measured volumes in each bone's frame (+Y along the bone): the body's size,
    /// with its girth across (ADR-0047), so a heavier or taller look keeps the weapon clear.
    pub fit: Vec3,
}

impl Surroundings<'_> {
    /// A bone's world frame with the volumes' fit folded in, for `place_body`.
    pub(in crate::game) fn frame(&self, bone: GlobalTransform) -> GlobalTransform {
        bone * Transform::from_scale(self.fit)
    }
}

impl ArmGuard {
    /// A guard from explicit volumes and arm radii.
    #[cfg(test)]
    pub(in crate::game) fn new(obstacles: &[Obstacle], upper_r: f32, fore_r: f32) -> Self {
        let mut slots = [None; MOST];
        for (slot, obstacle) in slots.iter_mut().zip(obstacles) {
            *slot = Some(*obstacle);
        }
        Self {
            obstacles: slots,
            upper_r,
            fore_r,
        }
    }

    /// The guard of `side`'s arm on the skeleton's current pose: the trunk's measured capsules,
    /// a hip capsule across both hip joints, the other shoulder and arm, and the mount.
    pub(in crate::game) fn around(
        bones: &AimBones,
        around: &Surroundings,
        side: Side,
        frames: &mut BoneFrames,
    ) -> Option<Self> {
        // `posed` only asks for the proxy bones.
        let proxies = ProxyFrames::compose(bones, frames);
        Self::posed(bones, around, side, |entity| proxies.entity(entity))
    }

    /// `around`, reading each bone's world transform from `world`.
    pub(in crate::game) fn posed(
        bones: &AimBones,
        around: &Surroundings,
        side: Side,
        world: impl Fn(Entity) -> Option<GlobalTransform> + Copy,
    ) -> Option<Self> {
        let body = VOLUMES.body(around.body_id);
        let world = |bone: Bone| world(bone.entity(bones)).map(|g| around.frame(g));
        let named = |name: &str| body.iter().find(|c| c.name == name);
        let (own, other) = match side {
            Side::Left => ("_l", "_r"),
            Side::Right => ("_r", "_l"),
        };
        let radius = |name: &str| named(name).map(|c| c.r);
        let upper_r = radius(&format!("upperarm{own}"))?;
        let fore_r = radius(&format!("forearm{own}"))?;
        let mut list = [None; MOST];
        let mut count = 0;
        let mut push = |capsule: Capsule, region: Region| {
            if count < MOST {
                list[count] = Some(Obstacle { capsule, region });
                count += 1;
            }
        };
        for capsule in body {
            if let Some(region) = Region::of(&capsule.name)
                && let Some(placed) = place_body(capsule, world)
            {
                push(placed, region);
            }
        }
        if let Some(hip) = hip(named("thigh_l"), named("thigh_r"), world) {
            push(hip, Region::Hip);
        }
        if let Some(upper) = named(&format!("upperarm{other}")).and_then(|c| place_body(c, world)) {
            push(
                Capsule {
                    a: upper.a,
                    b: upper.a,
                    r: upper.r,
                },
                Region::Shoulder,
            );
            push(upper, Region::Arm);
        }
        if let Some(fore) = named(&format!("forearm{other}")).and_then(|c| place_body(c, world)) {
            push(
                Capsule {
                    b: fore.a.lerp(fore.b, OTHER_FORE_TO),
                    ..fore
                },
                Region::Arm,
            );
        }
        for mount in around.mount.into_iter().flatten() {
            push(mount, Region::Mount);
        }
        Some(Self {
            obstacles: list,
            upper_r,
            fore_r,
        })
    }

    /// The arm with its shoulder, elbow and wrist at these points against every volume: the
    /// upper arm from past the shoulder joint through the elbow, the forearm short of the hand.
    pub(in crate::game) fn contact(&self, shoulder: Vec3, elbow: Vec3, wrist: Vec3) -> Contact {
        let upper = (shoulder.lerp(elbow, UPPER_FROM), elbow, self.upper_r);
        let fore = (elbow, elbow.lerp(wrist, FORE_TO), self.fore_r);
        let mut worst = Contact::CLEAR;
        for obstacle in self.obstacles.iter().flatten() {
            for (a, b, r) in [upper, fore] {
                let (p, q) = closest_points(a, b, obstacle.capsule.a, obstacle.capsule.b);
                let gap = p.distance(q);
                let depth = r + obstacle.capsule.r - obstacle.region.allowance() - gap;
                if depth > worst.depth {
                    worst = Contact {
                        depth,
                        away: if gap > 1e-5 {
                            (p - q) / gap
                        } else {
                            Vec3::ZERO
                        },
                        region: obstacle.region,
                    };
                }
            }
        }
        worst
    }
}

/// The pelvis: across both hip joints, as wide as the thighs' flesh where they join it.
fn hip(
    left: Option<&BodyCapsule>,
    right: Option<&BodyCapsule>,
    world: impl Fn(Bone) -> Option<GlobalTransform> + Copy,
) -> Option<Capsule> {
    let (left, right) = (place_body(left?, world)?, place_body(right?, world)?);
    Some(Capsule {
        a: left.a,
        b: right.a,
        r: 0.5 * (left.r + right.r),
    })
}

/// How much an overlap costs the arm solver: nothing while clear, rising smoothly from zero over
/// the first centimeter so the cost (and the soft choice built on it) never jumps, then in step
/// with the depth.
pub(super) fn penalty(depth: f32) -> f32 {
    const EASE: f32 = 0.01;
    if depth <= 0.0 {
        0.0
    } else if depth < EASE {
        depth * depth / (2.0 * EASE)
    } else {
        depth - 0.5 * EASE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A trunk standing at the origin facing +Z, its left at +X: two chest and two abdomen
    /// capsules like `human_base`'s, a hip and a neck; `width` broadens it.
    fn trunk(width: f32) -> Vec<Obstacle> {
        let s = |v: Vec3| Vec3::new(v.x * width, v.y, v.z);
        let capsule = |a: Vec3, b: Vec3, r: f32| Capsule {
            a: s(a),
            b: s(b),
            r: r * width,
        };
        vec![
            Obstacle {
                capsule: capsule(
                    Vec3::new(0.05, 1.30, 0.0),
                    Vec3::new(0.05, 1.46, 0.0),
                    0.104,
                ),
                region: Region::Thorax,
            },
            Obstacle {
                capsule: capsule(
                    Vec3::new(-0.05, 1.30, 0.0),
                    Vec3::new(-0.05, 1.46, 0.0),
                    0.104,
                ),
                region: Region::Thorax,
            },
            Obstacle {
                capsule: capsule(
                    Vec3::new(0.045, 1.04, 0.0),
                    Vec3::new(0.045, 1.28, 0.0),
                    0.098,
                ),
                region: Region::Abdomen,
            },
            Obstacle {
                capsule: capsule(
                    Vec3::new(-0.045, 1.04, 0.0),
                    Vec3::new(-0.045, 1.28, 0.0),
                    0.098,
                ),
                region: Region::Abdomen,
            },
            Obstacle {
                capsule: capsule(
                    Vec3::new(0.09, 0.95, 0.0),
                    Vec3::new(-0.09, 0.95, 0.0),
                    0.10,
                ),
                region: Region::Hip,
            },
            Obstacle {
                capsule: capsule(Vec3::new(0.0, 1.50, 0.0), Vec3::new(0.0, 1.60, 0.0), 0.08),
                region: Region::Neck,
            },
        ]
    }

    #[test]
    fn a_relaxed_arm_at_the_side_is_clear_and_one_folded_into_the_belly_is_not() {
        // ART-015 V2 arm clearance: the idle arm hangs beside the trunk; the diagnosed mounted
        // rest bent the elbow back and in, through the abdomen.
        let guard = ArmGuard::new(&trunk(1.0), 0.075, 0.042);
        let shoulder = Vec3::new(0.19, 1.45, 0.0);
        let relaxed = guard.contact(
            shoulder,
            Vec3::new(0.24, 1.17, -0.02),
            Vec3::new(0.25, 0.93, 0.05),
        );
        assert!(relaxed.depth <= 0.0, "{relaxed:?}");
        let folded = guard.contact(
            shoulder,
            Vec3::new(0.10, 1.20, -0.02),
            Vec3::new(0.0, 1.20, 0.20),
        );
        assert!(folded.depth > 0.03, "{folded:?}");
        assert!(folded.away.x > 0.5, "leaves out to the side: {folded:?}");
    }

    #[test]
    fn the_hand_and_wrist_may_touch_what_they_rest_on() {
        // A palm resting on the belly's front (a saddle horn's place) is an intended contact: only
        // the forearm short of the hand is measured.
        let guard = ArmGuard::new(&trunk(1.0), 0.075, 0.042);
        let resting = guard.contact(
            Vec3::new(0.19, 1.45, 0.0),
            Vec3::new(0.27, 1.20, 0.04),
            Vec3::new(0.06, 1.12, 0.17),
        );
        assert!(resting.depth <= 0.0, "{resting:?}");
    }

    #[test]
    fn a_larger_body_measures_the_same_pose_by_its_own_volumes() {
        // Different proportions: the same arm against a 15 % broader trunk presses into it.
        let shoulder = Vec3::new(0.19, 1.45, 0.0);
        let elbow = Vec3::new(0.21, 1.17, -0.02);
        let wrist = Vec3::new(0.22, 0.93, 0.05);
        let slim = ArmGuard::new(&trunk(1.0), 0.075, 0.042).contact(shoulder, elbow, wrist);
        let broad = ArmGuard::new(&trunk(1.15), 0.075, 0.042).contact(shoulder, elbow, wrist);
        assert!(broad.depth > slim.depth + 0.015, "{slim:?} vs {broad:?}");
    }

    #[test]
    fn the_penalty_is_continuous_and_rises_with_depth() {
        let mut last = 0.0;
        for i in 0..200 {
            let depth = -0.02 + i as f32 * 0.0005;
            let cost = penalty(depth);
            assert!(
                cost >= last && cost - last < 0.0006,
                "{depth}: {last} -> {cost}"
            );
            last = cost;
        }
        assert_eq!(penalty(-0.001), 0.0);
    }

    #[test]
    fn every_measured_body_guards_both_arms() {
        for id in [
            "human_base",
            "relic_scout",
            "frontier_soldier",
            "farmer_carter",
        ] {
            let body = VOLUMES.body(id);
            for name in ["upperarm_l", "forearm_r", "thigh_l", "thigh_r"] {
                assert!(body.iter().any(|c| c.name == name), "{id} {name}");
            }
            assert!(
                body.iter()
                    .filter(|c| Region::of(&c.name).is_some())
                    .count()
                    >= 6
            );
        }
    }
}
