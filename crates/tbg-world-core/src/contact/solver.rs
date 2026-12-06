//! Dynamic Body Contact: bounded, mass-weighted positional separation (ADR-0044).
//!
//! Kinematic and inspired by position-based dynamics, on the X/Z plane only. Each body
//! arrives with the pose it held at the start of the tick and the pose its own intent
//! proposed (already checked against static geometry). The solver finds overlapping pairs
//! in the contact grid and, for a few iterations, moves both bodies of each pair apart
//! along the contact normal in proportion to their weights, never beyond a per-tick push
//! budget and never through static geometry. It has no velocity, so nothing bounces.
//! A pair that still ends deeper than it started returns its movers to their start pose,
//! which is always valid: penetration never grows from one tick to the next.

use super::grid::{ContactGrid, GridStats};
use super::shape::{BodyShape, Bounds, PlacedBody, Separation, separation, unit};
use crate::{Facing, Position};

const UNIT: i64 = 1_000;
const FALLBACK_PASSES: usize = 3;
const MAX_SWEEP_SAMPLES: i64 = 4;
/// A yielding body pressing into another slides along its surface by up to this share of
/// its own step, as MOTION08's tangent slide did, instead of stopping dead against a flank.
const SLIDE_PERMILLE: i64 = 820;

/// How one body answers contact this tick, resolved from its catalog profile and state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyPhysics {
    pub mass_kg: u32,
    /// Share of a push the body can take at all; zero never moves it.
    pub mobility_permille: u16,
    /// How firmly it holds its ground: lowers its share of every correction.
    pub resistance_permille: u16,
    /// Coulomb-like drag between sliding surfaces, relative to the overlap.
    pub friction_permille: u16,
    /// The farthest other bodies may displace it in one tick, before mass boosts.
    pub max_push_cm_per_tick: u16,
}

/// One body's input for one tick.
#[derive(Clone, Copy, Debug)]
pub struct ContactBody {
    pub start: Position,
    pub start_facing: Facing,
    /// The pose its own intent reached through static geometry.
    pub proposed: Position,
    pub facing: Facing,
    pub shape: BodyShape,
    /// The navigation footprint used by static geometry checks.
    pub extent_cm: i32,
    pub physics: BodyPhysics,
    /// Passes through every other body this tick (a chokepoint safeguard).
    pub ghost: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SolverTuning {
    pub cell_side_cm: i32,
    pub iterations: u8,
    /// Surfaces settle this far apart; closer counts as contact.
    pub skin_cm: i32,
    /// A heavier partner multiplies the push budget by its mass ratio, up to this.
    pub push_boost_max_permille: u16,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ContactStats {
    pub grid: GridStats,
    /// Pairs in contact at the first iteration.
    pub contacts: u32,
    pub iterations: u32,
    /// Fast pairs pulled back to their first touch to avoid tunnelling.
    pub swept_pairs: u32,
    /// Bodies returned to their start pose by the conservative fallback.
    pub reverted: u32,
    /// The deepest overlap left after the tick, in cm.
    pub residual_cm: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Resolved {
    pub position: Position,
    pub facing: Facing,
}

#[derive(Clone, Copy)]
struct Work {
    at: (i64, i64),
    placed: PlacedBody,
    own: (i64, i64),
    weight: u64,
    used: i64,
    reverted: bool,
}

/// Reusable buffers: one solver serves every tick of a region without reallocating.
#[derive(Default)]
pub struct ContactSolver {
    grid: ContactGrid,
    work: Vec<Work>,
    bounds: Vec<Bounds>,
    touched: Vec<bool>,
    out: Vec<Resolved>,
    stats: ContactStats,
}

impl ContactSolver {
    pub fn stats(&self) -> ContactStats {
        self.stats
    }

    /// Resolve one tick; the result has one entry per body, in input order.
    pub fn solve(
        &mut self,
        bodies: &[ContactBody],
        tuning: SolverTuning,
        mut can_sweep: impl FnMut(Position, Position, i32) -> bool,
    ) -> &[Resolved] {
        self.prepare(bodies, tuning);
        self.grid.build_filtered(
            &self.bounds,
            |index| !bodies[index].ghost,
            i64::from(tuning.cell_side_cm.max(1)),
        );
        self.stats = ContactStats {
            grid: self.grid.stats(),
            ..ContactStats::default()
        };
        if !self.grid.pairs().is_empty() {
            self.touched.clear();
            self.touched.resize(self.grid.pairs().len(), false);
            self.sweep(bodies, &mut can_sweep);
            let mut step = Step {
                bodies,
                tuning,
                can_sweep: &mut can_sweep,
            };
            for iteration in 0..tuning.iterations.clamp(1, 8) {
                self.stats.iterations = u32::from(iteration) + 1;
                if !self.iterate(&mut step, iteration == 0) {
                    break;
                }
            }
            self.fallback(bodies);
        }
        self.finish(bodies);
        &self.out
    }

    fn prepare(&mut self, bodies: &[ContactBody], tuning: SolverTuning) {
        self.work.clear();
        self.bounds.clear();
        for body in bodies {
            let placed = body.shape.placed(body.proposed, body.facing);
            let bounds = if body.ghost {
                placed.bounds()
            } else {
                let start = body.shape.placed(body.start, body.start_facing);
                let reach = i64::from(body.physics.max_push_cm_per_tick)
                    * i64::from(tuning.push_boost_max_permille.max(1_000))
                    / UNIT
                    + i64::from(tuning.skin_cm.max(0));
                placed.bounds().union(start.bounds()).grown(reach)
            };
            self.bounds.push(bounds);
            self.work.push(Work {
                at: xz(body.proposed),
                placed,
                own: delta(body.start, body.proposed),
                weight: weight(body.physics),
                used: 0,
                reverted: false,
            });
        }
    }

    /// Pull fast pairs back to the sample before they first met, so a step longer than
    /// the bodies are thick never carries one through the other.
    fn sweep(
        &mut self,
        bodies: &[ContactBody],
        can_sweep: &mut impl FnMut(Position, Position, i32) -> bool,
    ) {
        for &(i, j) in self.grid.pairs() {
            let (i, j) = (usize::from(i), usize::from(j));
            let (a, b) = (&bodies[i], &bodies[j]);
            if a.ghost || b.ghost {
                continue;
            }
            let (wa, wb) = (self.work[i], self.work[j]);
            let relative = length((wa.own.0 - wb.own.0, wa.own.1 - wb.own.1));
            let thickness = i64::from(a.shape.min_radius_cm() + b.shape.min_radius_cm());
            if relative <= thickness {
                continue;
            }
            let samples = (relative / thickness.max(1) + 1).clamp(2, MAX_SWEEP_SAMPLES);
            let at = |body: &ContactBody, own: (i64, i64), part: i64| {
                offset(body.start, own, part, samples)
            };
            let final_gap = separation(&wa.placed, &wb.placed).gap_cm;
            for part in 1..samples {
                let (pa, pb) = (at(a, wa.own, part), at(b, wb.own, part));
                let gap =
                    separation(&a.shape.placed(pa, a.facing), &b.shape.placed(pb, b.facing)).gap_cm;
                if gap < 0 && gap < final_gap {
                    self.stats.swept_pairs += 1;
                    for (index, body, own) in [(i, a, wa.own), (j, b, wb.own)] {
                        let back = at(body, own, part - 1);
                        let back = if can_sweep(body.start, back, body.extent_cm) {
                            back
                        } else {
                            body.start
                        };
                        let work = &mut self.work[index];
                        work.placed = body.shape.placed(back, body.facing);
                        work.at = xz(back);
                    }
                    break;
                }
            }
        }
    }

    /// One pass over every pair; false once no pair is in contact.
    fn iterate<F: FnMut(Position, Position, i32) -> bool>(
        &mut self,
        step: &mut Step<'_, F>,
        first: bool,
    ) -> bool {
        let mut any = false;
        for index in 0..self.grid.pairs().len() {
            let (i, j) = self.grid.pairs()[index];
            let (i, j) = (usize::from(i), usize::from(j));
            if step.bodies[i].ghost || step.bodies[j].ghost {
                continue;
            }
            let split = separation(&self.work[i].placed, &self.work[j].placed);
            if split.gap_cm >= i64::from(step.tuning.skin_cm) {
                continue;
            }
            any = true;
            if first {
                self.stats.contacts += 1;
            }
            let fresh = !self.touched[index];
            self.touched[index] = true;
            self.resolve(step, (i, j), split, fresh);
        }
        any
    }

    fn resolve<F: FnMut(Position, Position, i32) -> bool>(
        &mut self,
        step: &mut Step<'_, F>,
        (i, j): (usize, usize),
        split: Separation,
        fresh: bool,
    ) {
        let depth = i64::from(step.tuning.skin_cm) - split.gap_cm;
        let normal = split
            .normal
            .unwrap_or_else(|| fallback_normal(step.bodies, i, j));
        let (wi, wj) = (self.work[i].weight, self.work[j].weight);
        if wi + wj == 0 {
            return;
        }
        let share_i = (i128::from(depth) * i128::from(wi) / i128::from(wi + wj)) as i64;
        // The body that should move more goes first; what it cannot take passes on.
        let (first, second, towards, first_share) = if share_i * 2 >= depth {
            (i, j, normal, share_i)
        } else {
            (j, i, neg(normal), depth - share_i)
        };
        let moved = self.push(step, first, towards, first_share, second);
        let moved_second = self.push(step, second, neg(towards), depth - moved, first);
        let left = depth - moved - moved_second;
        if left > 0 {
            self.push(step, first, towards, left, second);
        }
        if fresh {
            self.slide(step, i, j, normal);
            self.slide(step, j, i, neg(normal));
            self.friction(step, (i, j), normal, depth);
        }
    }

    /// A mover pressing into a body that holds it keeps sliding along that body's surface.
    /// Only the side that yields (at least half the pair's weight) slides; it continues the
    /// way it was already sliding, or goes round on the side it stands, so two walkers
    /// meeting head-on pass each other.
    fn slide<F: FnMut(Position, Position, i32) -> bool>(
        &mut self,
        step: &mut Step<'_, F>,
        body: usize,
        other: usize,
        away: (i64, i64),
    ) {
        let (own, weight, partner) = (
            self.work[body].own,
            self.work[body].weight,
            self.work[other].weight,
        );
        let into = -(own.0 * away.0 + own.1 * away.1) / UNIT;
        if into <= 0 || weight * 2 < weight + partner {
            return;
        }
        let tangent = (-away.1, away.0);
        let natural = (own.0 * tangent.0 + own.1 * tangent.1) / UNIT;
        let extra = length(own) * SLIDE_PERMILLE / UNIT - natural.abs();
        if extra <= 0 {
            return;
        }
        // Head-on: go round on the side the body already stands, measured from the middle
        // of the other's volume (the shorter way round a long trunk), else keep right.
        let at = self.work[body].at;
        let hull = self.work[other].placed.bounds();
        let center = ((hull.min_x + hull.max_x) / 2, (hull.min_z + hull.max_z) / 2);
        let side = tangent.0 * (at.0 - center.0) + tangent.1 * (at.1 - center.1);
        let sign = [natural.signum(), side.signum(), 1]
            .into_iter()
            .find(|&sign| sign != 0)
            .unwrap_or(1);
        let wanted = (
            round_div(tangent.0 * sign * extra, UNIT),
            round_div(tangent.1 * sign * extra, UNIT),
        );
        self.shift(step, body, wanted, other);
    }

    /// Move a body `amount` cm along a unit normal; returns how far it really went along it.
    fn push<F: FnMut(Position, Position, i32) -> bool>(
        &mut self,
        step: &mut Step<'_, F>,
        body: usize,
        normal: (i64, i64),
        amount: i64,
        partner: usize,
    ) -> i64 {
        if amount <= 0 {
            return 0;
        }
        let mut wanted = (
            round_div(normal.0 * amount, UNIT),
            round_div(normal.1 * amount, UNIT),
        );
        if wanted == (0, 0) {
            wanted = if normal.0.abs() >= normal.1.abs() {
                (normal.0.signum(), 0)
            } else {
                (0, normal.1.signum())
            };
        }
        let moved = self.shift(step, body, wanted, partner);
        (moved.0 * normal.0 + moved.1 * normal.1) / UNIT
    }

    /// Displace a body within its budget, sliding along static geometry axis by axis.
    fn shift<F: FnMut(Position, Position, i32) -> bool>(
        &mut self,
        step: &mut Step<'_, F>,
        index: usize,
        (mut dx, mut dz): (i64, i64),
        partner: usize,
    ) -> (i64, i64) {
        let body = &step.bodies[index];
        let work = self.work[index];
        let budget = budget(
            body,
            length(work.own),
            step.bodies[partner].physics.mass_kg,
            step.tuning.push_boost_max_permille,
        );
        let room = budget - work.used;
        let wanted = length((dx, dz));
        if room <= 0 || wanted == 0 {
            return (0, 0);
        }
        if wanted > room {
            dx = dx * room / wanted;
            dz = dz * room / wanted;
        }
        let Some(from) = position(work.at) else {
            return (0, 0);
        };
        let across = axis_move(step.can_sweep, from, (dx, 0), body.extent_cm);
        let to = axis_move(step.can_sweep, across, (0, dz), body.extent_cm);
        let moved = delta(from, to);
        let work = &mut self.work[index];
        work.at = xz(to);
        work.placed = work.placed.translated(moved.0, moved.1);
        work.used += length(moved);
        moved
    }

    /// Damp the pair's relative sliding in proportion to how hard they press together.
    fn friction<F: FnMut(Position, Position, i32) -> bool>(
        &mut self,
        step: &mut Step<'_, F>,
        (i, j): (usize, usize),
        normal: (i64, i64),
        depth: i64,
    ) {
        let (a, b) = (self.work[i], self.work[j]);
        let relative = (a.own.0 - b.own.0, a.own.1 - b.own.1);
        let along = (relative.0 * normal.0 + relative.1 * normal.1) / UNIT;
        let tangent = (
            relative.0 - normal.0 * along / UNIT,
            relative.1 - normal.1 * along / UNIT,
        );
        let Some(direction) = unit(tangent.0, tangent.1) else {
            return;
        };
        let mu = (i64::from(step.bodies[i].physics.friction_permille)
            + i64::from(step.bodies[j].physics.friction_permille))
            / 2;
        let drag = length(tangent).min(depth * mu / UNIT);
        if drag == 0 || a.weight + b.weight == 0 {
            return;
        }
        let drag_i =
            (i128::from(drag) * i128::from(a.weight) / i128::from(a.weight + b.weight)) as i64;
        let scale = |share: i64| (direction.0 * share / UNIT, direction.1 * share / UNIT);
        let (back, along_j) = (scale(drag_i), scale(drag - drag_i));
        self.shift(step, i, (-back.0, -back.1), j);
        self.shift(step, j, along_j, i);
    }

    /// Return movers of any pair left deeper than it began to their start pose.
    fn fallback(&mut self, bodies: &[ContactBody]) {
        for _ in 0..FALLBACK_PASSES {
            let mut changed = false;
            for index in 0..self.grid.pairs().len() {
                let (i, j) = self.grid.pairs()[index];
                let (i, j) = (usize::from(i), usize::from(j));
                if bodies[i].ghost || bodies[j].ghost {
                    continue;
                }
                let now = separation(&self.work[i].placed, &self.work[j].placed).gap_cm;
                if now >= 0 {
                    continue;
                }
                let before = separation(&start_of(&bodies[i]), &start_of(&bodies[j])).gap_cm;
                if now >= before {
                    continue;
                }
                for body in [i, j] {
                    changed |= self.revert(bodies, body);
                }
            }
            if !changed {
                break;
            }
        }
    }

    fn revert(&mut self, bodies: &[ContactBody], index: usize) -> bool {
        let body = &bodies[index];
        let work = &mut self.work[index];
        if work.reverted || (work.at == xz(body.start) && body.facing == body.start_facing) {
            return false;
        }
        work.reverted = true;
        work.at = xz(body.start);
        work.placed = start_of(body);
        self.stats.reverted += 1;
        true
    }

    fn finish(&mut self, bodies: &[ContactBody]) {
        let mut residual = 0;
        for &(i, j) in self.grid.pairs() {
            let (i, j) = (usize::from(i), usize::from(j));
            if !(bodies[i].ghost || bodies[j].ghost) {
                let gap = separation(&self.work[i].placed, &self.work[j].placed).gap_cm;
                residual = residual.max(-gap);
            }
        }
        self.stats.residual_cm = u32::try_from(residual.max(0)).unwrap_or(u32::MAX);
        self.out.clear();
        for (body, work) in bodies.iter().zip(&self.work) {
            self.out.push(Resolved {
                position: position(work.at).unwrap_or(body.start),
                facing: if work.reverted {
                    body.start_facing
                } else {
                    body.facing
                },
            });
        }
    }
}

struct Step<'a, F> {
    bodies: &'a [ContactBody],
    tuning: SolverTuning,
    can_sweep: &'a mut F,
}

/// Correction share per unit of penetration: mobile, yielding and light bodies move most.
fn weight(physics: BodyPhysics) -> u64 {
    if physics.mass_kg == 0 {
        return 0;
    }
    let mobility = u64::from(physics.mobility_permille.min(1_000));
    let yielding = 1_000 - u64::from(physics.resistance_permille.min(1_000));
    mobility * yielding * 1_000 / u64::from(physics.mass_kg)
}

/// How far other bodies may move this one this tick: its own step back, plus its push
/// allowance scaled by mobility and boosted by a heavier partner's mass ratio.
fn budget(body: &ContactBody, own: i64, partner_mass: u32, boost_max: u16) -> i64 {
    let physics = body.physics;
    // Thousandths of a centimetre until the end, so low mobility still adds up.
    let base =
        i64::from(physics.max_push_cm_per_tick) * i64::from(physics.mobility_permille.min(1_000));
    let ratio = (i64::from(partner_mass) * UNIT / i64::from(physics.mass_kg.max(1)))
        .clamp(UNIT, i64::from(boost_max).max(UNIT));
    own + base * ratio / (UNIT * UNIT)
}

/// The direction to separate bodies whose centrelines touch: from their start offset,
/// else a fixed axis, so coincident centres still part deterministically.
fn fallback_normal(bodies: &[ContactBody], i: usize, j: usize) -> (i64, i64) {
    let (a, b) = (xz(bodies[i].start), xz(bodies[j].start));
    unit(a.0 - b.0, a.1 - b.1).unwrap_or((UNIT, 0))
}

/// One axis of a push through static geometry; a blocked push still creeps up to the
/// obstacle by halving, so a body pressed against a wall ends against it.
fn axis_move<F: FnMut(Position, Position, i32) -> bool>(
    can_sweep: &mut F,
    from: Position,
    mut part: (i64, i64),
    extent_cm: i32,
) -> Position {
    while part != (0, 0) {
        if let Some(to) = position((i64::from(from.x_cm) + part.0, i64::from(from.z_cm) + part.1))
            && can_sweep(from, to, extent_cm)
        {
            return to;
        }
        part = (part.0 / 2, part.1 / 2);
    }
    from
}

fn start_of(body: &ContactBody) -> PlacedBody {
    body.shape.placed(body.start, body.start_facing)
}

fn offset(start: Position, own: (i64, i64), part: i64, parts: i64) -> Position {
    let (x, z) = xz(start);
    position((x + own.0 * part / parts, z + own.1 * part / parts)).unwrap_or(start)
}

fn xz(position: Position) -> (i64, i64) {
    (i64::from(position.x_cm), i64::from(position.z_cm))
}

fn position((x, z): (i64, i64)) -> Option<Position> {
    Some(Position::new(
        i32::try_from(x).ok()?,
        i32::try_from(z).ok()?,
    ))
}

fn delta(from: Position, to: Position) -> (i64, i64) {
    let (a, b) = (xz(from), xz(to));
    (b.0 - a.0, b.1 - a.1)
}

fn length((x, z): (i64, i64)) -> i64 {
    (x * x + z * z).isqrt()
}

fn neg((x, z): (i64, i64)) -> (i64, i64) {
    (-x, -z)
}

fn round_div(value: i64, by: i64) -> i64 {
    (value + value.signum() * by / 2) / by
}
