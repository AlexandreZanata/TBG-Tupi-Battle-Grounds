//! One arm reaching a palm frame within its anatomy (ART-015 V2): the elbow is a hinge (both arm
//! bones are built from their direction and the elbow's bend, as the clip bake builds them, so
//! the humerus' roll and the forearm's neutral come from the arm, never from the clip it
//! overrides), the elbow swivels about the shoulder-to-wrist line and the hand turns round its
//! grip to keep the wrist comfortable, the forearm takes half the wrist's twist, a wrist that
//! still strains is held at its limit and the arm re-solved, so the palm lands where a real hand
//! can be and the caller learns how far it is from where it was asked to be.

use bevy::prelude::*;

use super::anatomy::{FOREARM_TWIST_SHARE, WRIST, WRIST_PASSIVE, Wrist, fold, reach};
use super::arm_clearance::{ArmGuard, Contact, penalty};
use super::{bone_frames::BoneFrames, math::solve_two_bone_positions};
use crate::game::presentation::{profile::Side, timeline::smooth};

/// The bones and sockets of one arm, chosen by side.
#[derive(Clone, Copy)]
pub(super) struct Arm {
    pub side: Side,
    /// The shoulder girdle the arm hangs from: raised a little when no elbow swivel clears the
    /// trunk (`ArmMemory::shrug`).
    pub clavicle: Entity,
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
    /// How the solved arm stands against its guard's volumes, when it had one.
    pub contact: Option<Contact>,
    /// Grip roll chosen by the solve (radians, 0 when the grip was not active).
    pub roll: f32,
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

/// What a meter of an arm's overlap with its holder's body or mount (past the region's
/// allowance, `arm_clearance::penalty`) costs against wrist discomfort and swivel: two
/// centimeters outweigh a full radian of elbow swivel or a wrist 0.2 rad past its range.
const CLEAR_COST: f32 = 10.0;

/// The shoulder girdle's way out when no swivel clears the trunk: at full shrug the clavicle
/// lifts the shoulder by this angle and brings it forward by `SHRUG_FORWARD` (radians).
const SHRUG_RAISE: f32 = 0.12;
const SHRUG_FORWARD: f32 = 0.08;
/// The shrug grows from an overlap this deep (meters) and is full at `SHRUG_FROM + SHRUG_SPAN`.
const SHRUG_FROM: f32 = 0.005;
const SHRUG_SPAN: f32 = 0.03;
/// It lets go only once the arm clears its volumes by this much: hysteresis, so an arm at the
/// edge of contact does not raise and drop its shoulder from frame to frame.
const SHRUG_RELEASE: f32 = 0.01;
/// How fast the shrug rises and falls (share of the full shrug per second).
const SHRUG_RISE: f32 = 2.5;
const SHRUG_FALL: f32 = 1.2;

/// The grip roll and elbow swivel an arm held on its last solved frame (radians), and how far
/// its shoulder is raised out of the way (0 to 1).
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::game) struct ArmMemory {
    last: Option<(f32, f32)>,
    shrug: f32,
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

    /// Moves the shrug toward what the arm's `contact` asks: up while it presses into a volume,
    /// held near contact, down only once clear by `SHRUG_RELEASE`, over the frame's `dt`.
    fn settle_shrug(&mut self, contact: Option<Contact>, dt: f32) {
        let depth = contact.map_or(-1.0, |c| c.depth);
        let need = smooth((depth - SHRUG_FROM) / SHRUG_SPAN);
        if need > self.shrug {
            self.shrug = (self.shrug + SHRUG_RISE * dt).min(need);
        } else if depth < -SHRUG_RELEASE {
            self.shrug = (self.shrug - SHRUG_FALL * dt).max(0.0);
        }
    }

    pub(in crate::game) fn shrug(&self) -> f32 {
        self.shrug
    }
}

/// An arm's memory, how far its choice may move this frame and the volumes it stays out of.
pub(super) struct Recall<'a> {
    pub memory: &'a mut ArmMemory,
    /// Radians: `CHOICE_RATE` times the frame's time step.
    pub step: f32,
    pub guard: Option<&'a ArmGuard>,
}

/// The world rotations the upper arm and forearm take to put the wrist at `target`, and the
/// elbow and wrist points they make.
struct Chain {
    upper: Quat,
    lower: Quat,
    elbow: Vec3,
    wrist: Vec3,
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
    /// Each arm bone's rest frame about its pole, inverted: the same for every candidate of a
    /// solve, so it is built once (`hinged`).
    rest: [Quat; 2],
}

fn rotation(g: &GlobalTransform) -> Quat {
    g.to_scale_rotation_translation().1
}

fn live(arm: &Arm, frames: &mut BoneFrames) -> Option<Live> {
    let upper = frames.world(arm.upper)?;
    let lower = frames.world(arm.lower)?;
    let hand = frames.world(arm.hand)?;
    let upper_parent = frames
        .parent(arm.upper)
        .and_then(|parent| frames.world(parent))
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
        rest: arm.poles.map(|pole| frame(Vec3::Y, pole).inverse()),
    })
}

/// A rotation whose +Y follows `direction` and whose +X leans toward `pole`.
fn frame(direction: Vec3, pole: Vec3) -> Quat {
    let y = direction.normalize_or(Vec3::Y);
    let x = (pole - y * pole.dot(y)).normalize_or(y.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))).normalize()
}

/// A bone along `direction` whose rest bend axis (its pole, own frame) points to `bend`; `rest` is
/// `frame(Vec3::Y, pole).inverse()`.
fn hinged(direction: Vec3, bend: Vec3, rest: Quat) -> Quat {
    (frame(direction, bend) * rest).normalize()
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
                upper: hinged(mid - live.root, bend, live.rest[0]),
                lower: hinged(tip - mid, bend, live.rest[1]),
                elbow: mid,
                wrist: tip,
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
            elbow: mid,
            wrist: tip,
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

/// What one arm solve aims for and how it may turn to get there.
struct Ask<'a> {
    palm: &'a Transform,
    grip: Option<&'a Grip>,
    body_palm: Option<Transform>,
    offset: Vec3,
    current: Quat,
    pole: Vec3,
    last: Option<(f32, f32)>,
    guard: Option<&'a ArmGuard>,
}

/// The cost of every grid candidate, `f32::MAX` where it was not needed.
type Grid = [[f32; SWIVELS.len()]; ROLLS];

/// A candidate's wrist cost, and the elbow and wrist points its chain makes.
type Measured = (f32, (Vec3, Vec3));

/// The roll round the grip and the elbow swivel the arm takes: the best of a small grid, refined
/// by a soft minimum over its grid neighbours only, so the choice moves continuously within one
/// arm configuration and never blends two different ones. With a guard, a candidate also pays
/// for its upper arm and forearm pressing into the body or mount. Deterministic and bounded.
fn choose(arm: &Arm, live: &Live, ask: &Ask) -> (f32, f32) {
    let rolls = ask.grip.map_or([0.0; ROLLS], Grip::rolls);
    let rolls = if ask.grip.is_some() {
        &rolls[..]
    } else {
        &rolls[..1]
    };
    let aims: [Option<(Aim, Vec3)>; ROLLS] = std::array::from_fn(|i| {
        let roll = *rolls.get(i)?;
        let turned = ask.grip.map_or(*ask.palm, |g| g.turn(*ask.palm, roll));
        let aim = aim_for(&turned, ask.body_palm, ask.offset, ask.current);
        let axis = (aim.wrist_at - live.root).normalize_or(Vec3::NEG_Y);
        Some((aim, axis))
    });
    // What a candidate pays besides its wrist: known before its chain is solved.
    let floors: Grid = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let (roll, swivel) = (rolls.get(i).copied().unwrap_or(0.0), SWIVELS[j]);
            SWIVEL_COST * swivel.abs()
                + ROLL_COST * roll.abs()
                + ask.last.map_or(0.0, |(r, s)| {
                    MEMORY_COST * ((roll - r).abs() + (swivel - s).abs())
                })
        })
    });
    let measure = |i: usize, j: usize| -> Measured {
        let Some((aim, axis)) = &aims[i] else {
            return (f32::MAX, (Vec3::ZERO, Vec3::ZERO));
        };
        let (roll, swivel) = (rolls[i], SWIVELS[j]);
        let (solved, _) = chain(
            arm,
            live,
            aim.wrist_at,
            Quat::from_axis_angle(*axis, swivel) * ask.pole,
        );
        // The same sum, in the same order, as the floor plus the wrist: the floor never exceeds it.
        let cost = discomfort(wrist(arm, solved.lower, aim.hand))
            + SWIVEL_COST * swivel.abs()
            + ROLL_COST * roll.abs()
            + ask.last.map_or(0.0, |(r, s)| {
                MEMORY_COST * ((roll - r).abs() + (swivel - s).abs())
            });
        (cost, (solved.elbow, solved.wrist))
    };
    let clear = |(elbow, wrist): (Vec3, Vec3)| {
        ask.guard.map_or(0.0, |guard| {
            CLEAR_COST * penalty(guard.contact(live.root, elbow, wrist).depth)
        })
    };
    let (costs, best) = cheapest(&floors, rolls.len(), measure, clear);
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

/// The best `(roll, swivel, cost)` of the grid and the full cost of it and its neighbours, for
/// the soft minimum, solving as few chains as can find it. A candidate's full cost is its wrist
/// cost (`measure`, which solves its chain) plus its overlap cost (`clear`), and neither part is
/// negative, so its `floors` entry bounds it from below: candidates are taken cheapest floor
/// first and the search stops at the first floor that reaches the best full cost. A chain whose
/// wrist cost alone reaches it skips its overlap test. Equal full costs go to the lower wrist
/// cost. The result is the exhaustive search's, bit for bit (`tests`).
fn cheapest(
    floors: &Grid,
    rolls: usize,
    measure: impl Fn(usize, usize) -> Measured,
    clear: impl Fn((Vec3, Vec3)) -> f32,
) -> (Grid, (usize, usize, f32)) {
    let mut order = [(f32::MAX, 0_u8, 0_u8); ROLLS * SWIVELS.len()];
    let mut count = 0;
    for (i, row) in floors.iter().enumerate().take(rolls) {
        for (j, &floor) in row.iter().enumerate() {
            order[count] = (floor, i as u8, j as u8);
            count += 1;
        }
    }
    let order = &mut order[..count];
    order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut measured: [[Option<Measured>; SWIVELS.len()]; ROLLS] = [[None; SWIVELS.len()]; ROLLS];
    let mut costs: Grid = [[f32::MAX; SWIVELS.len()]; ROLLS];
    let (mut best, mut best_wrist) = ((0, 0, f32::MAX), f32::MAX);
    for &(floor, i, j) in order.iter() {
        if floor >= best.2 {
            break;
        }
        let (i, j) = (usize::from(i), usize::from(j));
        let (cost, joints) = *measured[i][j].insert(measure(i, j));
        if cost >= best.2 {
            continue;
        }
        costs[i][j] = cost + clear(joints);
        if costs[i][j] < best.2 || (costs[i][j] == best.2 && cost < best_wrist) {
            best = (i, j, costs[i][j]);
            best_wrist = cost;
        }
    }
    for i in best.0.saturating_sub(1)..(best.0 + 2).min(rolls) {
        for j in best.1.saturating_sub(1)..(best.1 + 2).min(SWIVELS.len()) {
            if costs[i][j] == f32::MAX {
                let (cost, joints) = *measured[i][j].get_or_insert_with(|| measure(i, j));
                costs[i][j] = cost + clear(joints);
            }
        }
    }
    (costs, best)
}

/// Turns the clavicle by the arm's shrug: the shoulder lifts and comes forward, so the upper arm
/// leaves the trunk's side where no elbow swivel could clear it. Bone lengths are untouched.
fn shrug(arm: &Arm, level: f32, frames: &mut BoneFrames) {
    if level <= 1e-4 {
        return;
    }
    let Some(parent) = frames.parent(arm.clavicle) else {
        return;
    };
    let (Some(girdle), Some(clavicle), Some(root)) = (
        frames.world(parent),
        frames.world(arm.clavicle),
        frames.world(arm.upper),
    ) else {
        return;
    };
    let lateral = (root.translation() - clavicle.translation()).normalize_or_zero();
    // Bones run along their local Y: the chest's up is its spine.
    let up = girdle.rotation() * Vec3::Y;
    let mirror = match arm.side {
        Side::Left => 1.0,
        Side::Right => -1.0,
    };
    let forward = lateral.cross(up).normalize_or_zero() * mirror;
    let toward = (lateral + up * (SHRUG_RAISE * level) + forward * (SHRUG_FORWARD * level))
        .normalize_or(lateral);
    let turn = Quat::from_rotation_arc(lateral, toward);
    if let Some(local) = frames.local_mut(arm.clavicle) {
        local.rotation = (girdle.rotation().inverse() * turn * clavicle.rotation()).normalize();
    }
}

fn set_local(entity: Entity, local: Quat, weight: f32, frames: &mut BoneFrames) {
    if let Some(tf) = frames.local_mut(entity) {
        tf.rotation = tf
            .rotation
            .slerp(local.normalize(), weight.clamp(0.0, 1.0))
            .normalize();
    }
}

/// The fade weight at which the joints follow the solve fully: below it they blend with the clip.
const PALM_FADE_JOINTS: f32 = 4.0;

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
    frames: &mut BoneFrames,
) -> Option<Reached> {
    if weight < 0.01 {
        return None;
    }
    if let Some(recall) = recall.as_ref() {
        shrug(arm, recall.memory.shrug * weight, frames);
    }
    let live = live(arm, frames)?;
    // A rig without palm sockets reaches with its wrist and keeps the clip's hand rotation.
    let current = frames.world(arm.hand).map(|g| rotation(&g))?;
    let offset = body_palm.map_or(Vec3::ZERO, |l| l.translation * live.hand_scale);
    // The clip's own palm, where the fade starts from. Fading the joints alone swings the
    // hand along an arc the clip never meant, through the thigh or the trunk (measured at the
    // onset of a stroke): the palm itself travels from the clip's to the goal, and the joints
    // only follow the solve closely once the palm is on its way.
    let (palm, joint_weight) = if weight < 1.0 {
        let from = Transform::from_translation(live.tip + current * offset).with_rotation(
            (current * body_palm.map_or(Quat::IDENTITY, |l| l.rotation)).normalize(),
        );
        let k = weight.clamp(0.0, 1.0);
        let eased = Transform::from_translation(from.translation.lerp(palm.translation, k))
            .with_rotation(from.rotation.slerp(palm.rotation, k).normalize());
        (eased, (k * PALM_FADE_JOINTS).min(1.0))
    } else {
        (palm, 1.0)
    };
    let palm = &palm;

    let active_grip = grip.filter(|_| weight >= 0.999);
    let guard = recall.as_ref().and_then(|r| r.guard);
    let ask = Ask {
        palm,
        grip: active_grip,
        body_palm,
        offset,
        current,
        pole,
        last: recall.as_ref().and_then(|r| r.memory.last),
        guard,
    };
    let chosen = choose(arm, &live, &ask);
    let mut recall = recall;
    let (roll, swivel) = recall
        .as_mut()
        .map_or(chosen, |r| r.memory.follow(chosen, r.step));
    let target = active_grip.map_or(*palm, |g| g.turn(*palm, roll));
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
    let contact = guard.map(|g| g.contact(live.root, solved.elbow, solved.wrist));
    if let Some(recall) = recall {
        recall
            .memory
            .settle_shrug(contact, recall.step / CHOICE_RATE);
    }
    // The forearm takes its share of the wrist's twist about its own long axis, which keeps the
    // wrist point where the chain put it.
    let forearm =
        (solved.lower * Quat::from_rotation_y(held.twist * FOREARM_TWIST_SHARE)).normalize();

    set_local(
        arm.upper,
        live.upper_parent.inverse() * solved.upper,
        joint_weight,
        frames,
    );
    set_local(
        arm.lower,
        solved.upper.inverse() * forearm,
        joint_weight,
        frames,
    );
    if body_palm.is_some() {
        set_local(arm.hand, forearm.inverse() * hand, joint_weight, frames);
    }
    let reached = frames.world(arm.hand)? * GlobalTransform::from(body_palm.unwrap_or_default());
    Some(Reached {
        palm: reached,
        target,
        short,
        strain,
        wrist: asked,
        contact,
        roll: if active_grip.is_some() { roll } else { 0.0 },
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
            clavicle: shoulder,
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
                    let mut frames = BoneFrames::new(&parents, &transforms);
                    let reached = reach_palm(
                        &arm,
                        Some(body_palm),
                        palm,
                        None,
                        Vec3::new(-0.6, -0.7, -0.3),
                        1.0,
                        None,
                        &mut frames,
                    );
                    let mut writes = Vec::new();
                    frames.take_writes(&mut writes);
                    super::super::apply_writes(&mut writes, &mut transforms);
                    reached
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

    /// ART-015 pose polish: a fading arm sends its palm along the line from the clip's palm to the
    /// goal, instead of swinging its joints along an arc the clip never meant.
    #[test]
    fn a_half_faded_palm_is_half_way_from_the_clip_palm_to_the_goal() {
        let mut world = World::new();
        let arm = rig(&mut world);
        let body_palm = Transform::from_xyz(0.0, 0.06, 0.02);
        let goal = Transform::from_xyz(-0.15, 1.30, 0.38)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, Vec3::X));
        let (clip, reached) = world
            .run_system_once(
                move |parents: Query<&ChildOf>, transforms: Query<&mut Transform>| {
                    let mut frames = BoneFrames::new(&parents, &transforms);
                    let hand = frames.world(arm.hand).expect("posed");
                    let clip = (hand * GlobalTransform::from(body_palm)).translation();
                    let reached = reach_palm(
                        &arm,
                        Some(body_palm),
                        goal,
                        None,
                        Vec3::new(-0.6, -0.7, -0.3),
                        0.5,
                        None,
                        &mut frames,
                    )
                    .expect("arm solved");
                    (clip, reached)
                },
            )
            .expect("system ran");
        let middle = clip.lerp(goal.translation, 0.5);
        assert!(reached.palm.translation().distance(middle) < 5e-3);
    }

    /// The rig's arm solved onto `palm` (turning round `grip`, if any) bent toward `pole`,
    /// guarded by `trunk` or not: what it reached, how deep the solved arm sits in `trunk`'s
    /// volumes, and its bone lengths.
    fn guarded(
        trunk: &ArmGuard,
        use_guard: bool,
        palm: Transform,
        grip: Option<Grip>,
        pole: Vec3,
    ) -> (Reached, f32, [f32; 2]) {
        let mut world = World::new();
        let arm = rig(&mut world);
        let body_palm = Transform::from_xyz(0.0, 0.06, 0.02);
        let measure = trunk.clone();
        let guard = use_guard.then(|| trunk.clone());
        world
            .run_system_once(
                move |parents: Query<&ChildOf>, transforms: Query<&mut Transform>| {
                    let mut frames = BoneFrames::new(&parents, &transforms);
                    let mut memory = ArmMemory::default();
                    let reached = reach_palm(
                        &arm,
                        Some(body_palm),
                        palm,
                        grip.as_ref(),
                        pole,
                        1.0,
                        Some(Recall {
                            memory: &mut memory,
                            step: 10.0,
                            guard: guard.as_ref(),
                        }),
                        &mut frames,
                    )
                    .expect("arm solved");
                    let mut at = |e| frames.world(e).expect("posed").translation();
                    let (shoulder, elbow, wrist) = (at(arm.upper), at(arm.lower), at(arm.hand));
                    let depth = measure.contact(shoulder, elbow, wrist).depth;
                    (
                        reached,
                        depth,
                        [shoulder.distance(elbow), elbow.distance(wrist)],
                    )
                },
            )
            .expect("system ran")
    }

    /// A trunk around the rig: a chest over a belly, each two side-by-side capsules.
    fn trunk() -> ArmGuard {
        use super::super::arm_clearance::{Obstacle, Region};
        use super::super::volumes::Capsule;
        let part = |x: f32, y: [f32; 2], r: f32, region| Obstacle {
            capsule: Capsule {
                a: Vec3::new(x, y[0], 0.0),
                b: Vec3::new(x, y[1], 0.0),
                r,
            },
            region,
        };
        ArmGuard::new(
            &[
                part(0.05, [1.15, 1.35], 0.10, Region::Thorax),
                part(-0.05, [1.15, 1.35], 0.10, Region::Thorax),
                part(0.045, [0.92, 1.14], 0.095, Region::Abdomen),
                part(-0.045, [0.92, 1.14], 0.095, Region::Abdomen),
            ],
            0.075,
            0.042,
        )
    }

    #[test]
    fn a_guarded_arm_swivels_its_elbow_out_of_the_trunk_and_keeps_its_palm() {
        // ART-015 V2 arm clearance: the asked bend folds the elbow back into the chest. The guard
        // makes the solver take a swivel that clears it; the palm still lands where it was asked
        // and the bones keep their lengths.
        let trunk = trunk();
        // In front of the belly's right side; the pole bends the elbow back toward the midline.
        let palm = Transform::from_xyz(-0.2035, 1.1319, 0.2575)
            .with_rotation(Quat::from_xyzw(-0.138, 0.6444, 0.7393, 0.1384).normalize());
        let pole = Vec3::new(0.5, -0.5, -0.7);
        let (free, inside, _) = guarded(&trunk, false, palm, None, pole);
        assert!(free.palm.translation().distance(palm.translation) < 0.005);
        assert!(
            inside > 0.08,
            "the asked bend is inside the trunk: {inside}"
        );
        let (reached, depth, lengths) = guarded(&trunk, true, palm, None, pole);
        assert!(depth <= 0.01, "{depth}");
        assert!(reached.palm.translation().distance(palm.translation) < 0.005);
        assert!((lengths[0] - 0.29).abs() < 1e-3 && (lengths[1] - 0.26).abs() < 1e-3);
    }

    #[test]
    fn every_right_handed_weapons_rest_carries_are_held_with_the_arm_out_of_the_trunk() {
        // Rest poses and arm clearance: each weapon's own standing and seated carries (its palm
        // frame and grip on the weapon, its rest elbow pole), reached by the guarded arm from the
        // rig's shoulder 0.45 m above the pelvis: the hand holds the grip, the arm stays out of
        // the trunk and the bones keep their lengths. (Bows are carried by the left arm.)
        use super::super::weapon_pose::grip_world;
        const PELVIS: Vec3 = Vec3::new(0.0, 0.97, 0.0);
        let trunk = trunk();
        let mut checked = 0;
        for profile in &crate::game::presentation::profile::WEAPONS.profiles {
            if profile.primary != Side::Right {
                continue;
            }
            for seated in [false, true] {
                let mode = profile.rest.mode(seated).expect("a rest");
                for carry in mode.carries().into_iter().filter(|c| c.at == "pelvis") {
                    let frame = profile.palm_primary;
                    let on_weapon = Transform::from_translation(frame.at.unwrap_or(Vec3::ZERO))
                        .with_rotation(frame.rotation);
                    let palm = Transform::from_translation(PELVIS + carry.offset)
                        .with_rotation(carry.rotation * frame.rotation);
                    let weapon = GlobalTransform::from(
                        Transform::from_translation(
                            palm.translation - carry.rotation * on_weapon.translation,
                        )
                        .with_rotation(carry.rotation),
                    );
                    let grip = grip_world(&frame, &on_weapon, &weapon);
                    let pole = mode.elbow.unwrap_or(Vec3::new(-0.6, -0.7, -0.3));
                    let (reached, depth, lengths) = guarded(&trunk, true, palm, grip, pole);
                    let key = &profile.key;
                    assert!(reached.short < 1e-3, "{key} {seated}: out of reach");
                    assert!(
                        reached
                            .palm
                            .translation()
                            .distance(reached.target.translation)
                            < 0.005,
                        "{key} {seated}: palm off its grip"
                    );
                    assert!(
                        depth <= 0.01,
                        "{key} {seated}: arm {depth} m into the trunk"
                    );
                    assert!((lengths[0] - 0.29).abs() < 1e-3 && (lengths[1] - 0.26).abs() < 1e-3);
                    checked += 1;
                }
            }
        }
        assert!(checked >= 10, "{checked} carries checked");
    }

    #[test]
    fn the_guarded_search_finds_the_same_best_as_measuring_every_candidate() {
        // The branch-and-bound only skips candidates whose floor or wrist cost alone cannot win.
        let mut base: Grid = [[f32::MAX; SWIVELS.len()]; ROLLS];
        let mut floors: Grid = [[0.0; SWIVELS.len()]; ROLLS];
        for i in 0..ROLLS {
            for j in 0..SWIVELS.len() {
                floors[i][j] = 0.01 * ((i + j) % 4) as f32;
                base[i][j] = floors[i][j] + 0.02 * ((i * 7 + j * 3) % 11) as f32;
            }
        }
        // The joints carry the candidate's place, so the overlap cost can depend on it.
        let measure =
            |i: usize, j: usize| (base[i][j], (Vec3::ZERO, Vec3::new(i as f32, j as f32, 0.0)));
        let clear = |(_, at): (Vec3, Vec3)| {
            let (i, j) = (at.x as usize, at.y as usize);
            if (i + j) % 3 == 0 {
                0.3
            } else {
                0.01 * j as f32
            }
        };
        let (costs, best) = cheapest(&floors, ROLLS, measure, clear);
        let brute = (0..ROLLS)
            .flat_map(|i| (0..SWIVELS.len()).map(move |j| (i, j)))
            .map(|(i, j)| (i, j, base[i][j] + clear(measure(i, j).1)))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .expect("a grid");
        assert_eq!(
            (best.0, best.1, best.2.to_bits()),
            (brute.0, brute.1, brute.2.to_bits())
        );
        assert_eq!(costs[best.0][best.1].to_bits(), brute.2.to_bits());
    }

    /// The search as it was before its floors: every candidate's chain solved, then the guarded
    /// search in order of wrist cost. The bounded search must choose exactly what it chooses.
    fn exhaustive_choose(arm: &Arm, live: &Live, ask: &Ask) -> (f32, f32) {
        let rolls = ask.grip.map_or([0.0; ROLLS], Grip::rolls);
        let rolls = if ask.grip.is_some() {
            &rolls[..]
        } else {
            &rolls[..1]
        };
        let mut base: Grid = [[f32::MAX; SWIVELS.len()]; ROLLS];
        let mut joints = [[(Vec3::ZERO, Vec3::ZERO); SWIVELS.len()]; ROLLS];
        for (i, &roll) in rolls.iter().enumerate() {
            let turned = ask.grip.map_or(*ask.palm, |g| g.turn(*ask.palm, roll));
            let aim = aim_for(&turned, ask.body_palm, ask.offset, ask.current);
            let axis = (aim.wrist_at - live.root).normalize_or(Vec3::NEG_Y);
            for (j, &swivel) in SWIVELS.iter().enumerate() {
                let (solved, _) = chain(
                    arm,
                    live,
                    aim.wrist_at,
                    Quat::from_axis_angle(axis, swivel) * ask.pole,
                );
                base[i][j] = discomfort(wrist(arm, solved.lower, aim.hand))
                    + SWIVEL_COST * swivel.abs()
                    + ROLL_COST * roll.abs()
                    + ask.last.map_or(0.0, |(r, s)| {
                        MEMORY_COST * ((roll - r).abs() + (swivel - s).abs())
                    });
                joints[i][j] = (solved.elbow, solved.wrist);
            }
        }
        let clear = |i: usize, j: usize| {
            let (elbow, wrist) = joints[i][j];
            ask.guard.map_or(0.0, |guard| {
                CLEAR_COST * penalty(guard.contact(live.root, elbow, wrist).depth)
            })
        };
        let mut order = Vec::new();
        for (i, row) in base.iter().enumerate().take(rolls.len()) {
            for (j, &cost) in row.iter().enumerate() {
                order.push((cost, i, j));
            }
        }
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut costs: Grid = [[f32::MAX; SWIVELS.len()]; ROLLS];
        let mut best = (0, 0, f32::MAX);
        for &(cost, i, j) in &order {
            if cost >= best.2 {
                break;
            }
            costs[i][j] = cost + clear(i, j);
            if costs[i][j] < best.2 {
                best = (i, j, costs[i][j]);
            }
        }
        for i in best.0.saturating_sub(1)..(best.0 + 2).min(rolls.len()) {
            for j in best.1.saturating_sub(1)..(best.1 + 2).min(SWIVELS.len()) {
                if costs[i][j] == f32::MAX {
                    costs[i][j] = base[i][j] + clear(i, j);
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

    /// Deterministic xorshift in `-1..1`.
    struct Noise(u64);

    impl Noise {
        fn next(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 40) as f32 / (1u64 << 23) as f32 - 1.0
        }

        fn unit(&mut self) -> Vec3 {
            Vec3::new(self.next(), self.next(), self.next()).normalize_or(Vec3::X)
        }

        fn turn(&mut self) -> Quat {
            Quat::from_euler(
                EulerRot::YXZ,
                3.0 * self.next(),
                1.5 * self.next(),
                3.0 * self.next(),
            )
        }
    }

    /// An arm in a random pose, asked for a random palm, with or without poles, grip, memory
    /// and guard: the pieces `choose` reads.
    fn random_case(
        noise: &mut Noise,
        case: usize,
    ) -> (
        Arm,
        Live,
        Transform,
        Option<Grip>,
        Option<(f32, f32)>,
        Quat,
        Vec3,
    ) {
        let poles = if case % 2 == 0 {
            [Vec3::ZERO; 2]
        } else {
            [noise.unit(), noise.unit()]
        };
        let arm = Arm {
            side: if case % 3 == 0 {
                Side::Left
            } else {
                Side::Right
            },
            clavicle: Entity::PLACEHOLDER,
            upper: Entity::PLACEHOLDER,
            lower: Entity::PLACEHOLDER,
            hand: Entity::PLACEHOLDER,
            attach: "weapon_right",
            palm: "palm_r",
            wrist_rest: noise.turn(),
            poles,
            upper_len: 0.29,
            lower_len: 0.26,
        };
        let root = Vec3::new(-0.19, 1.42, 0.0);
        let mid = root + noise.unit() * 0.29;
        let tip = mid + noise.unit() * 0.26;
        let live = Live {
            root,
            mid,
            tip,
            upper: Quat::from_rotation_arc(Vec3::Y, (mid - root).normalize()),
            lower: Quat::from_rotation_arc(Vec3::Y, (tip - mid).normalize()),
            upper_parent: noise.turn(),
            hand_scale: Vec3::ONE,
            upper_len: 0.29,
            lower_len: 0.26,
            rest: poles.map(|pole| frame(Vec3::Y, pole).inverse()),
        };
        let palm = Transform::from_translation(root + noise.unit() * (0.35 + 0.3 * noise.next()))
            .with_rotation(noise.turn());
        let grip = (case % 4 != 1).then(|| Grip {
            center: palm.translation + noise.unit() * 0.03,
            axis: noise.unit(),
            roll: (-1.2 + 0.4 * noise.next(), 1.0 + 0.4 * noise.next()),
        });
        let last = (case % 5 != 2).then(|| (noise.next(), noise.next()));
        (arm, live, palm, grip, last, noise.turn(), noise.unit())
    }

    #[test]
    fn the_bounded_search_chooses_bit_for_bit_what_measuring_every_candidate_chooses() {
        let trunk = trunk();
        let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
        let body_palm = Some(Transform::from_xyz(0.0, 0.06, 0.02));
        for case in 0..4_000 {
            let (arm, live, palm, grip, last, current, pole) = random_case(&mut noise, case);
            let ask = Ask {
                palm: &palm,
                grip: grip.as_ref(),
                body_palm,
                offset: Vec3::new(0.0, 0.06, 0.02),
                current,
                pole,
                last,
                guard: (case % 3 != 0).then_some(&trunk),
            };
            let (roll, swivel) = choose(&arm, &live, &ask);
            let (want_roll, want_swivel) = exhaustive_choose(&arm, &live, &ask);
            assert_eq!(
                (roll.to_bits(), swivel.to_bits()),
                (want_roll.to_bits(), want_swivel.to_bits()),
                "case {case}: {roll} {swivel} against {want_roll} {want_swivel}"
            );
        }
    }

    /// The worst case, on demand: random palms are rarely comfortable, so floors seldom reach the
    /// best cost and the bounded search measures about as many chains as the exhaustive one; this
    /// shows what its ordering costs then. Game frames hold reachable grips and the last frame's
    /// choice, where it skips most chains (crowd measurement in the evidence).
    /// `cargo test --release -p tbg-world-client --lib -- arm::tests::search_cost --ignored --nocapture`.
    #[test]
    #[ignore = "timing; run on demand in release"]
    fn search_cost() {
        let trunk = trunk();
        let body_palm = Some(Transform::from_xyz(0.0, 0.06, 0.02));
        let mut noise = Noise(0xC0FF_EE00_1234_5678);
        let cases: Vec<_> = (0..2_000)
            .map(|case| (case, random_case(&mut noise, case)))
            .collect();
        let time = |search: fn(&Arm, &Live, &Ask) -> (f32, f32)| {
            let started = std::time::Instant::now();
            let mut sink = 0.0;
            for _ in 0..5 {
                for (case, (arm, live, palm, grip, last, current, pole)) in &cases {
                    let ask = Ask {
                        palm,
                        grip: grip.as_ref(),
                        body_palm,
                        offset: Vec3::new(0.0, 0.06, 0.02),
                        current: *current,
                        pole: *pole,
                        last: *last,
                        guard: (case % 3 != 0).then_some(&trunk),
                    };
                    let (roll, swivel) = search(arm, live, &ask);
                    sink += roll + swivel;
                }
            }
            (
                started.elapsed().as_secs_f64() * 1e6 / (5.0 * cases.len() as f64),
                sink,
            )
        };
        let (bounded, a) = time(choose);
        let (exhaustive, b) = time(exhaustive_choose);
        assert_eq!(a.to_bits(), b.to_bits());
        println!("arm search: bounded {bounded:.2} us, exhaustive {exhaustive:.2} us per solve");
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
