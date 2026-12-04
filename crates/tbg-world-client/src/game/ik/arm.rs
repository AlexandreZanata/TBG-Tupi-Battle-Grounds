//! One arm reaching a palm frame within its anatomy (ART-015 V2): the elbow is a hinge (both arm
//! bones are built from their direction and the elbow's bend, as the clip bake builds them, so
//! the humerus' roll and the forearm's neutral come from the arm, never from the clip it
//! overrides), the elbow swivels about the shoulder-to-wrist line and the hand turns round its
//! grip to keep the wrist comfortable, the forearm takes half the wrist's twist, a wrist that
//! still strains is held at its limit and the arm re-solved, so the palm lands where a real hand
//! can be and the caller learns how far it is from where it was asked to be.

use bevy::prelude::*;

use super::anatomy::{FOREARM_TWIST_SHARE, WRIST, WRIST_PASSIVE, Wrist, fold, reach};
use super::math::{compose_to_world, solve_two_bone_positions};
use crate::game::presentation::profile::Side;

/// The bones and sockets of one arm, chosen by side.
#[derive(Clone, Copy)]
pub(super) struct Arm {
    pub side: Side,
    pub upper: Entity,
    pub lower: Entity,
    pub hand: Entity,
    pub attach: &'static str,
    pub palm: &'static str,
    /// The bind relation of hand to forearm: the wrist's neutral.
    pub wrist_rest: Quat,
    /// The upper arm's and forearm's own axes pointing where the elbow bends at rest (zero for a
    /// rig without them, which keeps the clip's roll).
    pub poles: [Vec3; 2],
    pub upper_len: f32,
    pub lower_len: f32,
}

impl Arm {
    /// +1 where the palm faces the hand bone's +Z (right), -1 where it faces -Z (left).
    fn palmar(&self) -> f32 {
        match self.side {
            Side::Left => -1.0,
            Side::Right => 1.0,
        }
    }
}

/// What one arm solve reached.
#[derive(Clone, Copy, Debug)]
pub(super) struct Reached {
    /// The palm frame (or the wrist, for a rig without palm sockets) the arm reached.
    pub palm: GlobalTransform,
    /// The palm frame it aimed for: the one asked, turned round its grip where it may turn.
    pub target: Transform,
    /// How far the wrist target lay beyond a comfortable reach (meters).
    pub short: f32,
    /// How far past its passive range the wrist would have had to turn (radians) after the best
    /// swivel and roll.
    pub strain: f32,
    /// The wrist the palm asked for at the chosen swivel and roll, before its range held it.
    pub wrist: Wrist,
}

/// A grip in world space the hand may turn round: its axis through `center`, and how far.
#[derive(Clone, Copy, Debug)]
pub(super) struct Grip {
    pub center: Vec3,
    pub axis: Vec3,
    pub roll: (f32, f32),
}

impl Grip {
    /// The palm frame turned `roll` round the grip: it stays on the grip's surface.
    pub(super) fn turn(&self, palm: Transform, roll: f32) -> Transform {
        let turn = Quat::from_axis_angle(self.axis, roll);
        Transform::from_translation(self.center + turn * (palm.translation - self.center))
            .with_rotation((turn * palm.rotation).normalize())
    }

    fn rolls(&self) -> [f32; ROLLS] {
        let (min, max) = self.roll;
        std::array::from_fn(|i| min + (max - min) * i as f32 / (ROLLS - 1) as f32)
    }
}

/// Elbow swivels tried about the shoulder-to-wrist line (radians from the authored bend), in
/// order so grid neighbours are neighbouring swivels.
const SWIVELS: [f32; 7] = [-1.05, -0.7, -0.35, 0.0, 0.35, 0.7, 1.05];
/// Rolls tried across a grip's range.
const ROLLS: usize = 7;
/// A swivel away from the authored elbow, and a roll away from the authored palm, cost this much
/// per radian against wrist discomfort.
const SWIVEL_COST: f32 = 0.06;
const ROLL_COST: f32 = 0.04;
/// Soft-min temperature: candidates within about this much of the best share the choice, so it
/// moves continuously as the target moves within one arm configuration.
const CHOICE_SPREAD: f32 = 0.03;
/// Hysteresis: a candidate pays this much per radian it moves away from the swivel and roll the
/// arm held on its last frame, so a near tie between two configurations does not flicker.
const MEMORY_COST: f32 = 0.08;
/// Most an arm's swivel and roll turn per second toward the frame's choice: when the best
/// configuration changes (a straight bow arm, an aim crossing a pitch) the elbow swings over a
/// few frames instead of snapping (ART-015 V2 continuity).
pub(super) const CHOICE_RATE: f32 = 5.0;

/// Hold-and-re-solve passes that bring a held wrist and the palm it carries together.
const WRIST_PASSES: usize = 4;

/// The grip roll and elbow swivel an arm held on its last solved frame (radians).
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct ArmMemory {
    last: Option<(f32, f32)>,
}

impl ArmMemory {
    /// Moves the held choice toward `chosen` by at most `step` radians in roll and in swivel.
    fn follow(&mut self, chosen: (f32, f32), step: f32) -> (f32, f32) {
        let toward = |from: f32, to: f32| from + (to - from).clamp(-step, step);
        let next = self.last.map_or(chosen, |(roll, swivel)| {
            (toward(roll, chosen.0), toward(swivel, chosen.1))
        });
        self.last = Some(next);
        next
    }
}

/// An arm's memory and how far its choice may move this frame.
pub(super) struct Recall<'a> {
    pub memory: &'a mut ArmMemory,
    /// Radians: `CHOICE_RATE` times the frame's time step.
    pub step: f32,
}

/// The world rotations the upper arm and forearm take to put the wrist at `target`.
struct Chain {
    upper: Quat,
    lower: Quat,
}

struct Live {
    root: Vec3,
    mid: Vec3,
    tip: Vec3,
    upper: Quat,
    lower: Quat,
    upper_parent: Quat,
    hand_scale: Vec3,
    upper_len: f32,
    lower_len: f32,
}

fn rotation(g: &GlobalTransform) -> Quat {
    g.to_scale_rotation_translation().1
}

fn live(arm: &Arm, parents: &Query<&ChildOf>, transforms: &Query<&mut Transform>) -> Option<Live> {
    let upper = compose_to_world(arm.upper, parents, transforms)?;
    let lower = compose_to_world(arm.lower, parents, transforms)?;
    let hand = compose_to_world(arm.hand, parents, transforms)?;
    let upper_parent = parents
        .get(arm.upper)
        .ok()
        .and_then(|p| compose_to_world(p.parent(), parents, transforms))
        .map_or(Quat::IDENTITY, |g| rotation(&g));
    let (root, mid, tip) = (upper.translation(), lower.translation(), hand.translation());
    let measured = |a: Vec3, b: Vec3, fallback: f32| {
        let d = a.distance(b);
        if d > 0.05 { d } else { fallback }
    };
    Some(Live {
        root,
        mid,
        tip,
        upper: rotation(&upper),
        lower: rotation(&lower),
        upper_parent,
        hand_scale: hand.scale(),
        upper_len: measured(root, mid, arm.upper_len),
        lower_len: measured(mid, tip, arm.lower_len),
    })
}

/// A rotation whose +Y follows `direction` and whose +X leans toward `pole`.
fn frame(direction: Vec3, pole: Vec3) -> Quat {
    let y = direction.normalize_or(Vec3::Y);
    let x = (pole - y * pole.dot(y)).normalize_or(y.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))).normalize()
}

/// A bone along `direction` whose rest bend axis (`pole`, its own frame) points to `bend`.
fn hinged(direction: Vec3, bend: Vec3, pole: Vec3) -> Quat {
    (frame(direction, bend) * frame(Vec3::Y, pole).inverse()).normalize()
}

/// The chain that puts the wrist at `target` with the elbow bent toward `pole`; the target is
/// first brought inside the arm's anatomical range.
fn chain(arm: &Arm, live: &Live, target: Vec3, pole: Vec3) -> (Chain, f32) {
    let (l1, l2) = (live.upper_len, live.lower_len);
    let to = target - live.root;
    let distance = to.length();
    let longest = reach(l1, l2);
    let kept = distance.clamp(fold(l1, l2), longest);
    let target = live.root + to.normalize_or(Vec3::NEG_Y) * kept;
    let (mid, tip) = solve_two_bone_positions(live.root, target, pole, l1, l2);
    let short = (distance - longest).max(0.0);
    if arm.poles.iter().all(|p| p.length_squared() > 0.5) {
        // The elbow's direction off the shoulder-to-wrist line: both bones hinge about it.
        let axis = (tip - live.root).normalize_or(Vec3::NEG_Y);
        let off = mid - live.root;
        let bend = (off - axis * off.dot(axis)).normalize_or(pole);
        return (
            Chain {
                upper: hinged(mid - live.root, bend, arm.poles[0]),
                lower: hinged(tip - mid, bend, arm.poles[1]),
            },
            short,
        );
    }
    let current = (live.mid - live.root).normalize_or(Vec3::NEG_Y);
    let turn_u = Quat::from_rotation_arc(current, (mid - live.root).normalize_or(current));
    let lower_dir = turn_u * (live.tip - live.mid).normalize_or(Vec3::NEG_Y);
    let turn_l = Quat::from_rotation_arc(lower_dir, (tip - mid).normalize_or(lower_dir));
    (
        Chain {
            upper: (turn_u * live.upper).normalize(),
            lower: (turn_l * turn_u * live.lower).normalize(),
        },
        short,
    )
}

/// The wrist a forearm and a world hand rotation make.
fn wrist(arm: &Arm, forearm: Quat, hand: Quat) -> Wrist {
    Wrist::read(arm.wrist_rest, forearm.inverse() * hand, arm.palmar())
}

/// How far a wrist is from comfortable: its excess past the range in full, and inside the range
/// a gentle pull toward neutral so the choice among comfortable candidates is the most natural.
fn discomfort(wrist: Wrist) -> f32 {
    let (kept, excess) = wrist.limited(&WRIST);
    let share = |v: f32, below: f32, above: f32| if v >= 0.0 { v / above } else { -v / below };
    let inside = share(kept.flexion, WRIST.extension, WRIST.flexion).powi(2)
        + share(kept.radial, WRIST.ulnar, WRIST.radial).powi(2)
        + (kept.twist / WRIST.twist).powi(2);
    excess + 0.1 * inside
}

/// The hand rotation and wrist point that put the palm frame on `palm`.
struct Aim {
    hand: Quat,
    wrist_at: Vec3,
}

fn aim_for(palm: &Transform, body_palm: Option<Transform>, offset: Vec3, fallback: Quat) -> Aim {
    let hand = body_palm.map_or(fallback, |local| {
        (palm.rotation * local.rotation.inverse()).normalize()
    });
    Aim {
        hand,
        wrist_at: palm.translation - hand * offset,
    }
}

/// The roll round the grip and the elbow swivel the arm takes: the best of a small grid, refined
/// by a soft minimum over its grid neighbours only, so the choice moves continuously within one
/// arm configuration and never blends two different ones. Deterministic and bounded.
#[allow(clippy::too_many_arguments)]
fn choose(
    arm: &Arm,
    live: &Live,
    palm: &Transform,
    grip: Option<&Grip>,
    body_palm: Option<Transform>,
    offset: Vec3,
    current: Quat,
    pole: Vec3,
    last: Option<(f32, f32)>,
) -> (f32, f32) {
    let rolls = grip.map_or([0.0; ROLLS], Grip::rolls);
    let rolls = if grip.is_some() {
        &rolls[..]
    } else {
        &rolls[..1]
    };
    let mut costs = [[f32::MAX; SWIVELS.len()]; ROLLS];
    let mut best = (0, 0, f32::MAX);
    for (i, &roll) in rolls.iter().enumerate() {
        let turned = grip.map_or(*palm, |g| g.turn(*palm, roll));
        let aim = aim_for(&turned, body_palm, offset, current);
        let axis = (aim.wrist_at - live.root).normalize_or(Vec3::NEG_Y);
        for (j, &swivel) in SWIVELS.iter().enumerate() {
            let (solved, _) = chain(
                arm,
                live,
                aim.wrist_at,
                Quat::from_axis_angle(axis, swivel) * pole,
            );
            let cost = discomfort(wrist(arm, solved.lower, aim.hand))
                + SWIVEL_COST * swivel.abs()
                + ROLL_COST * roll.abs()
                + last.map_or(0.0, |(r, s)| {
                    MEMORY_COST * ((roll - r).abs() + (swivel - s).abs())
                });
            costs[i][j] = cost;
            if cost < best.2 {
                best = (i, j, cost);
            }
        }
    }
    let (mut total, mut roll, mut swivel) = (0.0, 0.0, 0.0);
    for i in best.0.saturating_sub(1)..(best.0 + 2).min(rolls.len()) {
        for j in best.1.saturating_sub(1)..(best.1 + 2).min(SWIVELS.len()) {
            let weight = (-(costs[i][j] - best.2) / CHOICE_SPREAD).exp();
            total += weight;
            roll += weight * rolls[i];
            swivel += weight * SWIVELS[j];
        }
    }
    (roll / total, swivel / total)
}

fn set_local(entity: Entity, local: Quat, weight: f32, transforms: &mut Query<&mut Transform>) {
    if let Ok(mut tf) = transforms.get_mut(entity) {
        tf.rotation = tf
            .rotation
            .slerp(local.normalize(), weight.clamp(0.0, 1.0))
            .normalize();
    }
}

/// Solve `arm` so its palm frame (`body_palm`, relative to the hand bone) lands on `palm`, turned
/// round `grip` where it may turn, the elbow bent toward `pole`, blended by `weight`. With a
/// `recall` the roll and swivel start from the arm's last frame and move continuously.
#[allow(clippy::too_many_arguments)]
pub(super) fn reach_palm(
    arm: &Arm,
    body_palm: Option<Transform>,
    palm: Transform,
    grip: Option<&Grip>,
    pole: Vec3,
    weight: f32,
    recall: Option<Recall>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<Reached> {
    if weight < 0.01 {
        return None;
    }
    let live = live(arm, parents, transforms)?;
    // A rig without palm sockets reaches with its wrist and keeps the clip's hand rotation.
    let current = compose_to_world(arm.hand, parents, transforms).map(|g| rotation(&g))?;
    let offset = body_palm.map_or(Vec3::ZERO, |l| l.translation * live.hand_scale);

    let last = recall.as_ref().and_then(|r| r.memory.last);
    let chosen = choose(
        arm, &live, &palm, grip, body_palm, offset, current, pole, last,
    );
    let (roll, swivel) = recall.map_or(chosen, |r| r.memory.follow(chosen, r.step));
    let target = grip.map_or(palm, |g| g.turn(palm, roll));
    let goal = aim_for(&target, body_palm, offset, current);
    let pole = Quat::from_axis_angle(
        (goal.wrist_at - live.root).normalize_or(Vec3::NEG_Y),
        swivel,
    ) * pole;
    let (mut solved, mut short) = chain(arm, &live, goal.wrist_at, pole);
    let asked = wrist(arm, solved.lower, goal.hand);
    let strain = asked.limited(&WRIST_PASSIVE).1;
    // A wrist held at its limit turns the palm: re-solve so the palm, not the wrist, arrives. The
    // re-solved forearm is not quite the one the wrist was held against, so hold and re-solve
    // again, a bounded number of times.
    let mut hand = goal.hand;
    for _ in 0..WRIST_PASSES {
        let (held, excess) = wrist(arm, solved.lower, hand).limited(&WRIST_PASSIVE);
        if excess <= 1e-4 {
            break;
        }
        hand = (solved.lower * held.rotation(arm.wrist_rest, arm.palmar())).normalize();
        (solved, short) = chain(arm, &live, target.translation - hand * offset, pole);
    }
    // Anatomy before contact: a wrist still outside its range is held there and the palm misses.
    let (held, excess) = wrist(arm, solved.lower, hand).limited(&WRIST_PASSIVE);
    if excess > 1e-4 {
        hand = (solved.lower * held.rotation(arm.wrist_rest, arm.palmar())).normalize();
    }
    // The forearm takes its share of the wrist's twist about its own long axis, which keeps the
    // wrist point where the chain put it.
    let forearm =
        (solved.lower * Quat::from_rotation_y(held.twist * FOREARM_TWIST_SHARE)).normalize();

    set_local(
        arm.upper,
        live.upper_parent.inverse() * solved.upper,
        weight,
        transforms,
    );
    set_local(
        arm.lower,
        solved.upper.inverse() * forearm,
        weight,
        transforms,
    );
    if body_palm.is_some() {
        set_local(arm.hand, forearm.inverse() * hand, weight, transforms);
    }
    let reached = compose_to_world(arm.hand, parents, transforms)?
        * GlobalTransform::from(body_palm.unwrap_or_default());
    Some(Reached {
        palm: reached,
        target,
        short,
        strain,
        wrist: asked,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// A shoulder, elbow and wrist chain laid out like the bind pose's right arm.
    fn rig(world: &mut World) -> Arm {
        let shoulder = world.spawn(Transform::from_xyz(-0.19, 1.42, 0.0)).id();
        let down = Quat::from_rotation_arc(Vec3::Y, Vec3::new(-0.71, -0.71, 0.0).normalize());
        let upper = world.spawn(Transform::from_rotation(down)).id();
        world.entity_mut(upper).insert(ChildOf(shoulder));
        let lower = world.spawn(Transform::from_xyz(0.0, 0.29, 0.0)).id();
        world.entity_mut(lower).insert(ChildOf(upper));
        let hand = world.spawn(Transform::from_xyz(0.0, 0.26, 0.0)).id();
        world.entity_mut(hand).insert(ChildOf(lower));
        Arm {
            side: Side::Right,
            upper,
            lower,
            hand,
            attach: "weapon_right",
            palm: "palm_r",
            wrist_rest: Quat::IDENTITY,
            poles: [Vec3::ZERO; 2],
            upper_len: 0.29,
            lower_len: 0.26,
        }
    }

    fn solve(world: &mut World, arm: Arm, palm: Transform) -> Reached {
        let body_palm = Transform::from_xyz(0.0, 0.06, 0.02);
        world
            .run_system_once(
                move |parents: Query<&ChildOf>, mut transforms: Query<&mut Transform>| {
                    reach_palm(
                        &arm,
                        Some(body_palm),
                        palm,
                        None,
                        Vec3::new(-0.6, -0.7, -0.3),
                        1.0,
                        None,
                        &parents,
                        &mut transforms,
                    )
                },
            )
            .expect("system ran")
            .expect("arm solved")
    }

    #[test]
    fn a_reachable_comfortable_palm_is_met_exactly() {
        let mut world = World::new();
        let arm = rig(&mut world);
        // In front of the chest, palm facing left, fingers forward: a natural grip.
        let palm = Transform::from_xyz(-0.15, 1.30, 0.38)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, Vec3::X));
        let reached = solve(&mut world, arm, palm);
        assert!(reached.short == 0.0);
        assert!(reached.palm.translation().distance(palm.translation) < 2e-3);
    }

    #[test]
    fn an_arm_choice_moves_toward_a_new_configuration_by_its_step() {
        // ART-015 V2 continuity: a near tie that changes the best swivel swings the elbow over
        // several frames instead of snapping it in one.
        let mut memory = ArmMemory::default();
        assert_eq!(memory.follow((0.1, -0.7), 0.05), (0.1, -0.7));
        let (roll, swivel) = memory.follow((0.0, 0.7), 0.05);
        assert!((roll - 0.05).abs() < 1e-6 && (swivel + 0.65).abs() < 1e-6);
        for _ in 0..40 {
            memory.follow((0.0, 0.7), 0.05);
        }
        assert_eq!(memory.last, Some((0.0, 0.7)));
    }

    #[test]
    fn a_target_out_of_reach_is_reported_and_the_elbow_never_locks() {
        let mut world = World::new();
        let arm = rig(&mut world);
        let palm = Transform::from_xyz(-0.19, 1.42, 1.2);
        let reached = solve(&mut world, arm, palm);
        assert!(reached.short > 0.3, "{reached:?}");
        let parents_free = |w: &mut World, e: Entity| w.get::<Transform>(e).copied().unwrap();
        let elbow = parents_free(&mut world, arm.lower).rotation;
        // The forearm stays bent relative to the upper arm.
        assert!(elbow.angle_between(Quat::IDENTITY) > 0.05);
    }

    #[test]
    fn an_impossible_wrist_is_held_inside_its_range() {
        let mut world = World::new();
        let arm = rig(&mut world);
        // Palm asked to face straight back over a forward reach: a wrist bent past 90°.
        let palm = Transform::from_xyz(-0.15, 1.25, 0.40).with_rotation(
            Quat::from_rotation_arc(Vec3::Y, Vec3::NEG_Z) * Quat::from_rotation_y(2.6),
        );
        let reached = solve(&mut world, arm, palm);
        assert!(reached.strain > 0.0);
        let lower = world.get::<Transform>(arm.lower).unwrap().rotation;
        let hand = world.get::<Transform>(arm.hand).unwrap().rotation;
        let _ = lower;
        let read = Wrist::read(arm.wrist_rest, hand, 1.0);
        let (kept, excess) = read.limited(&WRIST_PASSIVE);
        assert!(excess < 1e-3, "{read:?} vs {kept:?}");
    }
}
