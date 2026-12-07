//! Write the living offsets onto the skeleton, relative to this frame's animated pose.

use bevy::prelude::*;

use super::{Living, profile::BOOK};
use crate::game::{
    ik::{BoneFrames, apply_writes},
    scene::Pooled,
    secondary_motion::AnimLodTier,
};

pub(super) const SLOTS: usize = 13;
const BELLY: usize = 0;
const CHEST: usize = 1;
const NECK_A: usize = 2;
const NECK_B: usize = 3;
const HEAD: usize = 4;
const JAW: usize = 5;
const TAIL: [usize; 3] = [6, 7, 8];
const CLAVICLE_L: usize = 9;
const CLAVICLE_R: usize = 10;
const EARS: [usize; 2] = [11, 12];

/// The bones a living layer may touch. Any of them can be absent in a rig family.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Rig {
    bones: [Option<Entity>; SLOTS],
    /// An upright spine: the chest deepens front to back. Other spines only widen there.
    upright: bool,
}

impl Rig {
    pub(super) fn resolve(humanoid: bool, find: impl Fn(&str) -> Option<Entity>) -> Self {
        let long_tail = find("tail_06").is_some();
        let mut bones = [None; SLOTS];
        bones[BELLY] = find("spine_01");
        bones[CHEST] = find(if humanoid { "spine_03" } else { "spine_02" });
        bones[NECK_A] = find("neck_01").or_else(|| find("neck"));
        bones[NECK_B] = find("neck_02");
        bones[HEAD] = find("head");
        bones[JAW] = find("jaw");
        bones[TAIL[0]] = find("tail_01");
        bones[TAIL[1]] = find(if long_tail { "tail_03" } else { "tail_02" });
        bones[TAIL[2]] = find(if long_tail { "tail_05" } else { "tail_03" });
        bones[CLAVICLE_L] = find("clavicle_l");
        bones[CLAVICLE_R] = find("clavicle_r");
        bones[EARS[0]] = find("ear_l");
        bones[EARS[1]] = find("ear_r");
        Self {
            bones,
            upright: humanoid,
        }
    }
}

/// What this layer last wrote to one bone, so it can take exactly that back.
///
/// A clip may omit a stationary bone. Its transform then still holds last
/// frame's offset, which `restore` removes before any other layer reads it.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Mark {
    rotation: Option<(Quat, Quat)>,
    scale: Option<(Vec3, Vec3)>,
}

impl Mark {
    /// Undo the previous offset unless the animation has already replaced the value.
    fn restore(&mut self, local: &mut Transform) {
        if let Some((written, offset)) = self.rotation.take()
            && local.rotation == written
        {
            local.rotation = offset.inverse() * written;
        }
        if let Some((written, factor)) = self.scale.take()
            && local.scale == written
        {
            local.scale = written / factor;
        }
    }

    /// Pre-rotate the animated pose by `offset` (in the parent's frame) and remember it.
    fn turn(&mut self, local: &mut Transform, offset: Quat) {
        local.rotation = (offset * local.rotation).normalize();
        self.rotation = Some((local.rotation, offset));
    }

    fn swell(&mut self, local: &mut Transform, factor: Vec3) {
        local.scale *= factor;
        self.scale = Some((local.scale, factor));
    }
}

/// Offsets for every slot: a rotation in the actor's frame and a local scale.
struct Offsets {
    turn: [Vec3; SLOTS],
    swell: [Vec3; SLOTS],
}

/// Combine breathing, the idle pose and a vocal call into per-bone offsets.
fn offsets(body: &Living) -> Offsets {
    let profile = BOOK.profile(body.profile);
    let breathing = &profile.breathing;
    let detail = body.activity.tier != AnimLodTier::Mid;
    let mut pose = body.schedule.pose(profile);
    if !detail {
        (pose.jaw, pose.ears, pose.tail) = (0.0, 0.0, Vec2::ZERO);
    }
    // A slow drift of attention keeps a resting head from freezing between actions.
    let wander = if body.activity.resting { 1.0 } else { 0.0 };
    pose.head.x += 0.035 * wander * (body.clock * 0.41).sin() * (body.clock * 0.17 + 1.3).cos();
    pose.head.y += 0.018 * wander * (body.clock * 0.29 + 0.7).sin();
    let call = (body.call / super::CALL_SECONDS).clamp(0.0, 1.0);
    let voiced = (call * (1.0 - call) * 4.0).min(1.0);
    pose.jaw += 0.34 * voiced;
    pose.head.y -= 0.10 * voiced;
    // A greeting bow tips the chest and head forward and back (ADR-0067 §3).
    let greet = 1.0 - (body.greet / super::GREET_SECONDS).clamp(0.0, 1.0);
    let bow = if body.greet > 0.0 {
        (greet * std::f32::consts::PI).sin()
    } else {
        0.0
    };
    pose.chest.y += 0.16 * bow;
    pose.head.y += 0.22 * bow;

    let depth = (body.breath.intensity(breathing, body.activity.effort) + pose.breath).min(2.0);
    let chest = breathing.chest * depth * body.breath.fill();
    let belly = 0.45 * breathing.chest * depth * body.breath.belly_fill();
    let lift = breathing.lift * depth * body.breath.fill();

    let mut out = Offsets {
        turn: [Vec3::ZERO; SLOTS],
        swell: [Vec3::ONE; SLOTS],
    };
    // Bones run along their local Y. Z is the lateral axis and X the dorsoventral one.
    // Limbs hang from the chest bone, so on a horizontal spine it only widens: a deeper
    // chest would push the forefeet into the ground. The belly carries the rise and fall.
    let (belly, chest) = if body.rig.upright {
        (
            Vec3::new(1.0 + belly, 1.0, 1.0 + 0.5 * belly),
            Vec3::new(1.0 + chest, 1.0, 1.0 + 0.5 * chest),
        )
    } else {
        (
            Vec3::new(1.0 + 0.9 * belly, 1.0, 1.0 + belly),
            Vec3::new(1.0, 1.0, 1.0 + chest),
        )
    };
    out.swell[BELLY] = belly;
    out.swell[CHEST] = chest / belly;
    // The neck undoes the chest's growth so the head keeps its size.
    out.swell[NECK_A] = Vec3::ONE / chest;
    out.turn[BELLY] = pose.chest * 0.45;
    out.turn[CHEST] = pose.chest * 0.55 - Vec3::Y * lift;
    let neck = pose.neck + Vec3::Y * (0.7 * lift);
    if body.rig.bones[NECK_B].is_some() {
        out.turn[NECK_A] = neck * 0.5;
        out.turn[NECK_B] = neck * 0.5;
    } else {
        out.turn[NECK_A] = neck;
    }
    out.turn[HEAD] = pose.head;
    out.turn[JAW] = Vec3::Y * pose.jaw;
    for (slot, share) in TAIL.into_iter().zip([1.0, 0.7, 0.5]) {
        out.turn[slot] = Vec3::new(pose.tail.x, pose.tail.y, 0.0) * share;
    }
    let shrug = 0.10 * pose.shoulders + 0.9 * lift;
    out.turn[CLAVICLE_L] = Vec3::Z * shrug;
    out.turn[CLAVICLE_R] = Vec3::Z * -shrug;
    for slot in EARS {
        out.turn[slot] = Vec3::Y * (0.5 * pose.ears);
    }
    for slot in 0..SLOTS {
        out.turn[slot] *= body.life;
        out.swell[slot] = Vec3::ONE + (out.swell[slot] - Vec3::ONE) * body.life;
    }
    out
}

/// First in the pose chain: hand every bone back as the animation left it.
pub(in crate::game) fn restore(
    mut bodies: Query<&mut Living>,
    mut transforms: Query<&mut Transform>,
) {
    for mut body in &mut bodies {
        let body = &mut *body;
        for slot in 0..SLOTS {
            let mark = &mut body.marks[slot];
            if mark.rotation.is_none() && mark.scale.is_none() {
                continue;
            }
            match body.rig.bones[slot].and_then(|bone| transforms.get_mut(bone).ok()) {
                Some(mut local) => mark.restore(&mut local),
                None => *mark = Mark::default(),
            }
        }
    }
}

/// After the animation graph and mount follow-through, before secondary motion, aim and IK.
pub(in crate::game) fn apply(
    mut bodies: Query<&mut Living, Without<Pooled>>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
) {
    let mut frames = BoneFrames::new(&parents, &transforms);
    for mut body in &mut bodies {
        let body = &mut *body;
        if body.life <= 0.0 || body.activity.tier == AnimLodTier::Far {
            continue;
        }
        // Each body composes its own frames; writes through them keep them current.
        frames.clear();
        let offsets = offsets(body);
        let heading = Quat::from_rotation_y(body.activity.yaw);
        let (side, forward) = (heading * Vec3::X, heading * Vec3::Z);
        // Parents come before children, so each bone sees its parent's final pose.
        for slot in 0..SLOTS {
            let Some(bone) = body.rig.bones[slot] else {
                continue;
            };
            let angles = offsets.turn[slot];
            let world = Quat::from_axis_angle(Vec3::Y, angles.x)
                * Quat::from_axis_angle(side, angles.y)
                * Quat::from_axis_angle(forward, angles.z);
            let frame = frames
                .parent(bone)
                .and_then(|parent| frames.world(parent))
                .map_or(Quat::IDENTITY, |parent| parent.rotation());
            let Some(local) = frames.local_mut(bone) else {
                continue;
            };
            let mark = &mut body.marks[slot];
            mark.turn(local, frame.inverse() * world * frame);
            mark.swell(local, offsets.swell[slot]);
        }
    }
    let mut writes = Vec::new();
    frames.take_writes(&mut writes);
    apply_writes(&mut writes, &mut transforms);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_never_accumulate_on_a_bone_the_clip_leaves_alone() {
        let rest = Transform::from_rotation(Quat::from_rotation_z(0.3));
        let (mut bone, mut mark) = (rest, Mark::default());
        for frame in 0..100_000 {
            let phase = frame as f32 * 0.013;
            mark.restore(&mut bone);
            mark.turn(&mut bone, Quat::from_rotation_x(0.4 * phase.sin()));
            mark.swell(
                &mut bone,
                Vec3::new(1.0 + 0.05 * phase.cos().abs(), 1.0, 1.02),
            );
        }
        mark.restore(&mut bone);
        assert!(bone.rotation.angle_between(rest.rotation) < 1e-3);
        assert!(bone.scale.abs_diff_eq(Vec3::ONE, 1e-3));
    }

    #[test]
    fn an_animated_bone_is_offset_from_its_new_pose_each_frame() {
        let (mut bone, mut mark) = (Transform::IDENTITY, Mark::default());
        let offset = Quat::from_rotation_y(0.2);
        for frame in 0..50 {
            mark.restore(&mut bone);
            // The clip writes a fresh pose every frame.
            let animated = Quat::from_rotation_z(0.01 * frame as f32);
            bone.rotation = animated;
            bone.scale = Vec3::ONE;
            mark.restore(&mut bone);
            mark.turn(&mut bone, offset);
            mark.swell(&mut bone, Vec3::splat(1.03));
            assert!(bone.rotation.angle_between(offset * animated) < 1e-5);
            assert!(bone.scale.abs_diff_eq(Vec3::splat(1.03), 1e-6));
        }
    }
}
