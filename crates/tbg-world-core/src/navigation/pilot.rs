//! The click-to-move pilot (ADR-0026): turns a goal into one steering
//! vector per tick.
//!
//! Routes are planned with a margin around static geometry and around
//! living bodies, and every leg is walked with the server's own integrator
//! from the character's actual position before the pilot commits to it, so
//! the authority never cuts a planned step. Rigid (legacy) bodies are walls;
//! yielding bodies (ADR-0044 Dynamic Body Contact, which the server pushes or
//! slides past) only add cost to the cells they cover, so a detour is taken
//! when it is short and a crowd is shouldered through when it is not. Plans are kept until the goal
//! drifts, a body steps into the leg or a leg ends; they are never chosen
//! anew each tick, which is what made characters tremble. If the character
//! still makes no headway, the pilot drops the bodies and finishes on
//! static geometry, and if even that stalls it stops: an order always ends.

use std::collections::VecDeque;

use super::{
    body::Body,
    grid::{NavGrid, SearchBuffers, pull},
    walk::{distance, follow, line_clear, walk},
};
use crate::{Direction, MoveProfile, Position, content::RegionDefinition};

/// Space kept from living bodies when planning.
const BODY_CLEARANCE_CM: i32 = 12;
/// A moving goal this far from the planned one triggers a new plan.
const DRIFT_CM: i64 = 60;
/// Plans are at least this many ticks apart unless the route ran out.
const REPLAN_TICKS: u32 = 8;
/// Bodies are looked for along this much of the current leg.
const LOOKAHEAD_CM: i64 = 600;
const BODY_CHECK_TICKS: u32 = 4;
/// Stuck: over this many steering ticks the character covered less than a
/// quarter of the distance it was steered.
const STUCK_WINDOW: usize = 20;
/// How far a character standing inside the planning margin looks for a cell.
const START_RINGS: i32 = 8;
/// Partial routes may be extended this often in one tick.
const EXTENSIONS_PER_TICK: usize = 3;

/// One tick's inputs.
#[derive(Clone, Copy)]
pub struct PilotRequest<'a> {
    pub region: &'a RegionDefinition,
    pub profile: MoveProfile,
    /// The predicted position the next step starts from.
    pub from: Position,
    pub goal: Position,
    /// Living bodies to plan around; the caller leaves out its target.
    pub bodies: &'a [Body],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PilotStep {
    Steer(Direction),
    /// At the goal, or at the reachable point nearest it.
    Arrived,
    /// No headway is possible from here.
    Unreachable,
}

#[derive(Default)]
pub struct Pilot {
    grid: Option<NavGrid>,
    buffers: SearchBuffers,
    route: Vec<Position>,
    planned_goal: Option<Position>,
    /// The route ends at the goal or at the reachable point nearest it.
    complete: bool,
    ticks_since_plan: u32,
    leg_checked: bool,
    /// Where the current leg began; the pilot follows the line from here.
    leg_start: Option<Position>,
    /// Positions at which the pilot steered, newest last.
    trail: VecDeque<Position>,
    static_only: bool,
}

/// Waypoints count as reached this close: a full step from farther away
/// lands within it, so a leg never overshoots back and forth.
pub fn arrive_cm(profile: MoveProfile) -> i32 {
    profile.step_cm() / 2 + 1
}

impl Pilot {
    /// Forget the order; the grid stays built.
    pub fn reset(&mut self) {
        self.idle();
        self.static_only = false;
    }

    /// The caller steered without the pilot this tick.
    pub fn idle(&mut self) {
        self.route.clear();
        self.planned_goal = None;
        self.trail.clear();
    }

    /// The remaining waypoints, for debugging overlays and tests.
    pub fn route(&self) -> &[Position] {
        &self.route
    }

    pub fn step(&mut self, request: &PilotRequest<'_>) -> PilotStep {
        self.ticks_since_plan = self.ticks_since_plan.saturating_add(1);
        if self.stuck(request) {
            if self.static_only {
                self.reset();
                return PilotStep::Unreachable;
            }
            // Moving bodies kept turning the plan: finish on static
            // geometry, where every leg is walked exactly (N4).
            self.static_only = true;
            self.idle();
        }
        let bodies = if self.static_only {
            &[][..]
        } else {
            request.bodies
        };
        if self.needs_plan(request, bodies) && !self.plan(request, bodies) {
            self.idle();
            return PilotStep::Unreachable;
        }
        let direction = match self.waypoint(request, bodies) {
            Leg::Next(waypoint) => follow(
                self.leg_start.unwrap_or(request.from),
                waypoint,
                request.from,
            ),
            // Never steer at a point closer than half a step: the full step
            // would overshoot it and the next one come back (the tremble).
            Leg::Hold => Direction::NEUTRAL,
            Leg::Done => {
                self.idle();
                return PilotStep::Arrived;
            }
        };
        self.trail.push_back(request.from);
        if self.trail.len() > STUCK_WINDOW + 1 {
            self.trail.pop_front();
        }
        PilotStep::Steer(direction)
    }

    fn stuck(&self, request: &PilotRequest<'_>) -> bool {
        let steered = STUCK_WINDOW as i64 * i64::from(request.profile.step_cm());
        self.trail.len() > STUCK_WINDOW
            && self
                .trail
                .front()
                .is_some_and(|old| distance(*old, request.from) * 4 < steered)
    }

    fn needs_plan(&mut self, request: &PilotRequest<'_>, bodies: &[Body]) -> bool {
        let Some(planned) = self.planned_goal.filter(|_| !self.route.is_empty()) else {
            return true;
        };
        let rested = self.ticks_since_plan >= REPLAN_TICKS;
        if planned != request.goal && self.route.len() == 1 && self.complete {
            // A direct leg follows a moving goal every tick while it stays clear.
            let arrive = arrive_cm(request.profile);
            let clear = walk(
                request.region,
                request.profile,
                request.from,
                request.goal,
                arrive,
                &rigid(bodies, request),
            )
            .is_some()
                && clear_of_yielding(request, request.goal, bodies);
            if clear {
                self.route[0] = request.goal;
                self.planned_goal = Some(request.goal);
                self.leg_start = Some(request.from);
                self.leg_checked = true;
                return false;
            }
            return rested;
        }
        if rested && distance(planned, request.goal) > DRIFT_CM {
            return true;
        }
        rested
            && !bodies.is_empty()
            && self.ticks_since_plan.is_multiple_of(BODY_CHECK_TICKS)
            && self.leg_meets_body(request, bodies)
    }

    /// A body now stands on the next stretch of the current leg.
    fn leg_meets_body(&self, request: &PilotRequest<'_>, bodies: &[Body]) -> bool {
        let Some(&next) = self.route.first() else {
            return false;
        };
        let length = distance(request.from, next).max(1);
        let reach = length.min(LOOKAHEAD_CM);
        let toward = |from: i32, to: i32| {
            (i64::from(from) + (i64::from(to) - i64::from(from)) * reach / length) as i32
        };
        let ahead = Position::new(
            toward(request.from.x_cm, next.x_cm),
            toward(request.from.z_cm, next.z_cm),
        );
        let radius = request.profile.half_extent_cm();
        !line_clear(
            request.region,
            0,
            request.from,
            ahead,
            &outside(bodies, request),
            radius,
        )
    }

    /// The waypoint to steer at, advancing past reached ones and checking
    /// each new leg with the exact integrator.
    fn waypoint(&mut self, request: &PilotRequest<'_>, bodies: &[Body]) -> Leg {
        let arrive = i64::from(arrive_cm(request.profile));
        for _ in 0..EXTENSIONS_PER_TICK {
            while self
                .route
                .first()
                .is_some_and(|point| distance(request.from, *point) <= arrive)
            {
                self.route.remove(0);
                self.leg_checked = false;
            }
            match self.route.first().copied() {
                Some(next) if self.leg_checked || self.leg_walks(request, bodies, next) => {
                    if !self.leg_checked {
                        self.leg_start = Some(request.from);
                        self.leg_checked = true;
                    }
                    return Leg::Next(next);
                }
                None if self.complete => return Leg::Done,
                // A leg that no longer walks, or a partial route that ran out.
                _ => {
                    if !self.plan(request, bodies) || self.route.is_empty() {
                        return Leg::Done;
                    }
                }
            }
        }
        // Plans keep failing here: stand still; stuck detection ends the order.
        Leg::Hold
    }

    fn leg_walks(&self, request: &PilotRequest<'_>, bodies: &[Body], to: Position) -> bool {
        walk(
            request.region,
            request.profile,
            request.from,
            to,
            arrive_cm(request.profile),
            &rigid(bodies, request),
        )
        .is_some()
    }

    fn plan(&mut self, request: &PilotRequest<'_>, bodies: &[Body]) -> bool {
        let PilotRequest {
            region,
            profile,
            from,
            goal,
            ..
        } = *request;
        let arrive = arrive_cm(profile);
        let direct = clear_of_yielding(request, goal, bodies);
        let (bodies, walls) = (outside(bodies, request), rigid(bodies, request));
        self.ticks_since_plan = 0;
        self.planned_goal = Some(goal);
        self.leg_checked = false;
        if direct && walk(region, profile, from, goal, arrive, &walls).is_some() {
            self.route = vec![goal];
            self.complete = true;
            self.leg_start = Some(from);
            self.leg_checked = true;
            return true;
        }
        // The margin covers the integrator's axis-by-axis steps and a leg
        // that starts up to half a step from its planned anchor.
        let wide = profile.half_extent_cm() + profile.step_cm();
        if !self
            .grid
            .as_ref()
            .is_some_and(|grid| grid.matches(region, wide))
        {
            self.grid = Some(NavGrid::build(region, wide));
        }
        let Some(grid) = self.grid.as_ref() else {
            return false;
        };
        let blocked = grid.stamp(&walls, wide + BODY_CLEARANCE_CM);
        let yielding: Vec<Body> = bodies.iter().copied().filter(Body::yielding).collect();
        let tolls = grid.stamp(&yielding, wide + BODY_CLEARANCE_CM);
        let walks = |to: Position| walk(region, profile, from, to, arrive, &walls).is_some();
        let own = grid
            .cell(from)
            .filter(|cell| grid.is_free(*cell, &blocked) && walks(grid.center(*cell)));
        let Some(start) = own.or_else(|| {
            grid.open_near(grid.clamped_cell(from), START_RINGS, &blocked)
                .into_iter()
                .find(|cell| walks(grid.center(*cell)))
        }) else {
            return false;
        };
        let Some(target) = grid.goal_cell(goal, start, &blocked) else {
            return false;
        };
        let path = grid.search(start, target, &blocked, &tolls, &mut self.buffers);
        let mut points: Vec<Position> = path.cells.iter().map(|cell| grid.center(*cell)).collect();
        // The goal itself ends the route only where the planning margin fits,
        // so its last leg is as safe as every other.
        let exact_goal =
            path.complete && grid.cell(goal) == Some(target) && region.is_walkable(goal, wide);
        if exact_goal && let Some(last) = points.last_mut() {
            *last = goal;
        }
        let anchor = grid.center(start);
        let mut route = pull(anchor, points.get(1..).unwrap_or_default(), |a, b| {
            line_clear(region, wide, a, b, &bodies, wide + BODY_CLEARANCE_CM)
        });
        if route.is_empty() {
            route.push(points.first().copied().unwrap_or(anchor));
        }
        // Join the character to the route: straight to its first turn when
        // the integrator allows it, else through the start cell, which it
        // walks to by construction.
        if !walks(route[0]) {
            route.insert(0, anchor);
        }
        self.route = route;
        // A search cut short by its budget is extended when its end is reached.
        self.complete = !path.partial || path.cells.len() <= 1;
        true
    }
}

enum Leg {
    Next(Position),
    Hold,
    Done,
}

/// Rigid bodies outside the character: the only bodies a walked leg may not touch.
fn rigid(bodies: &[Body], request: &PilotRequest<'_>) -> Vec<Body> {
    let mut walls = outside(bodies, request);
    walls.retain(|body| !body.yielding());
    walls
}

/// No yielding body stands on the straight line to `to`, so a direct leg is natural.
fn clear_of_yielding(request: &PilotRequest<'_>, to: Position, bodies: &[Body]) -> bool {
    let mut yielding = outside(bodies, request);
    yielding.retain(Body::yielding);
    yielding.is_empty()
        || line_clear(
            request.region,
            0,
            request.from,
            to,
            &yielding,
            request.profile.half_extent_cm(),
        )
}

/// Bodies the character already touches are left out, so it can walk out.
fn outside(bodies: &[Body], request: &PilotRequest<'_>) -> Vec<Body> {
    let radius = request.profile.half_extent_cm() + BODY_CLEARANCE_CM;
    bodies
        .iter()
        .copied()
        .filter(|body| !body.touches(request.from, radius))
        .collect()
}
