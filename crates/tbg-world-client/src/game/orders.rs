//! Mouse orders for the local character (ADR-0024).
//!
//! Right click walks to the clicked ground point along a planned route.
//! Left click on a creature targets it, closes to striking reach and strikes
//! whenever the server's cooldown allows; left click on another player
//! follows them. Movement keys cancel any order. Orders only choose the
//! steering intention: the server still decides every step and strike.

use std::time::Duration;

use bevy::prelude::*;
use tbg_world_core::{Direction, MoveProfile, Position, content::RegionDefinition};
use tbg_world_protocol::EntityLife;

use super::{GameCatalog, bodies::Bodies, catalog::footprint, pathing::NavGrid, sync::ClientSync};

type EntityKey = (u64, u64);

/// Moving targets are re-planned at most this often.
const REPLAN_PERIOD: Duration = Duration::from_millis(400);
/// A target that moved this far from the planned goal triggers a new plan.
const REPLAN_DRIFT_CM: i64 = 60;
/// Stop this far inside striking reach so a fleeing target stays in contact.
const ENGAGE_MARGIN_CM: i32 = 45;
/// Request a strike only this far inside reach: the target may move one
/// step before the server resolves it.
const STRIKE_MARGIN_CM: i32 = 25;
/// Following keeps this much space between the two bodies.
const FOLLOW_GAP_CM: i32 = 120;
/// Stop just short of the mouth touching the target's skin.
const TOUCH_SLACK_CM: i32 = 10;
/// Strikes lunge this far, so they may start just beyond touching distance.
const LUNGE_CM: i32 = 30;
/// Beside fleeing prey, keep pace until this much closer than the stop distance.
const PACE_SLACK_CM: i32 = 25;
/// A target faster than this is fleeing (cm per second).
const FLEEING_CM_S: f32 = 120.0;
const MAX_LEAD_S: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Order {
    #[default]
    Idle,
    MoveTo(Position),
    Engage(EntityKey),
    Follow(EntityKey),
}

#[derive(Resource, Default)]
pub(super) struct Orders {
    pub order: Order,
    route: Vec<Position>,
    planned_goal: Option<Position>,
    replan_at: Duration,
    grid: Option<NavGrid>,
    /// The latest move order, for the ground marker.
    pub marker: Option<(Position, Duration)>,
}

impl Orders {
    pub fn give(&mut self, order: Order) {
        self.order = order;
        self.route.clear();
        self.planned_goal = None;
    }

    pub fn cancel(&mut self) {
        self.give(Order::Idle);
    }

    /// The steering vector for this fixed tick.
    pub fn steering(
        &mut self,
        sync: &ClientSync,
        catalog: &GameCatalog,
        bodies: &Bodies,
        now: Duration,
    ) -> (i8, i8) {
        let (Some(from), Some((region, profile))) =
            (sync.local_position(), sync.movement_context(&catalog.0))
        else {
            return (0, 0);
        };
        let Some(goal) = self.goal(sync, catalog, bodies, profile) else {
            self.cancel();
            return (0, 0);
        };
        let remaining = distance(from, goal.at);
        if remaining <= i64::from(goal.stop) {
            if matches!(self.order, Order::MoveTo(_)) {
                self.cancel();
            }
            self.route.clear();
            // ADR-0025: run alongside fleeing prey instead of stopping and
            // starting again; the strike plays on the upper body meanwhile.
            return match goal.fleeing {
                Some((x, z)) if remaining > i64::from(goal.stop - PACE_SLACK_CM) => {
                    Direction::toward(Position::new(0, 0), Position::new(x, z)).components()
                }
                _ => (0, 0),
            };
        }
        self.plan(region, profile, from, goal.lead, now);
        let step = i64::from(profile_step(catalog));
        while self.route.len() > 1 && distance(from, self.route[0]) <= step {
            self.route.remove(0);
        }
        let Some(&waypoint) = self.route.first() else {
            self.cancel();
            return (0, 0);
        };
        let wanted = Direction::toward(from, waypoint).components();
        super::avoidance::steer(
            sync,
            &catalog.0,
            from,
            profile.half_extent_cm(),
            profile_step(catalog),
            wanted,
        )
    }

    /// Where to go, where to aim and how close is close enough.
    fn goal(
        &self,
        sync: &ClientSync,
        catalog: &GameCatalog,
        bodies: &Bodies,
        profile: MoveProfile,
    ) -> Option<Goal> {
        let own = profile.half_extent_cm();
        let (key, engage) = match self.order {
            Order::Idle => return None,
            Order::MoveTo(point) => {
                return Some(Goal {
                    at: point,
                    lead: point,
                    stop: profile_step(catalog) / 2 + 1,
                    fleeing: None,
                });
            }
            Order::Engage(key) => (key, true),
            Order::Follow(key) => (key, false),
        };
        let row = sync
            .row(key)
            .filter(|row| row.life != EntityLife::Defeated)?;
        let other = footprint(&catalog.0, row.content_ref).unwrap_or(0);
        let at = Position::new(row.x_cm, row.z_cm);
        let stop = if engage {
            let server = reach(catalog, own, other) - ENGAGE_MARGIN_CM;
            let touch = sync
                .local_key()
                .and_then(|local| bodies.touch_distance(local, key))
                .map(|meters| (meters * 100.0) as i32 - TOUCH_SLACK_CM);
            touch
                .map_or(server, |touch| touch.min(server))
                .max(own + other)
        } else {
            own + other + FOLLOW_GAP_CM
        };
        // Aim where a moving target will be when we arrive, within half a second.
        let velocity = sync.velocity(key).unwrap_or_default();
        let speed = velocity.0.hypot(velocity.1);
        let own_speed = (profile_step(catalog) * 20) as f32;
        let lead_s = (distance(sync.local_position()?, at) as f32 / own_speed).min(MAX_LEAD_S);
        let lead = Position::new(
            at.x_cm + (velocity.0 * lead_s) as i32,
            at.z_cm + (velocity.1 * lead_s) as i32,
        );
        let fleeing = (speed > FLEEING_CM_S).then_some((velocity.0 as i32, velocity.1 as i32));
        Some(Goal {
            at,
            lead,
            stop: stop.max(1),
            fleeing,
        })
    }

    fn plan(
        &mut self,
        region: &RegionDefinition,
        profile: MoveProfile,
        from: Position,
        goal: Position,
        now: Duration,
    ) {
        let drifted = self
            .planned_goal
            .is_none_or(|planned| distance(planned, goal) > REPLAN_DRIFT_CM);
        if !self.route.is_empty() && !(drifted && now >= self.replan_at) {
            return;
        }
        let extent = profile.half_extent_cm();
        if !self
            .grid
            .as_ref()
            .is_some_and(|grid| grid.matches(region, extent))
        {
            self.grid = Some(NavGrid::build(region, extent));
        }
        self.route = self
            .grid
            .as_ref()
            .and_then(|grid| grid.route(region, from, goal))
            .unwrap_or_default();
        self.planned_goal = Some(goal);
        self.replan_at = now + REPLAN_PERIOD;
        debug!("Route to {goal:?}: {} legs", self.route.len());
    }

    /// The engaged target, when the mouth can reach it (with the strike's
    /// lunge) and the server will accept the strike.
    pub fn strike_target(
        &self,
        sync: &ClientSync,
        catalog: &GameCatalog,
        bodies: &Bodies,
    ) -> Option<EntityKey> {
        let Order::Engage(key) = self.order else {
            return None;
        };
        let row = sync.row(key).filter(|row| row.life == EntityLife::Live)?;
        let from = sync.local_position()?;
        let (region, profile) = sync.movement_context(&catalog.0)?;
        let other = footprint(&catalog.0, row.content_ref).unwrap_or(0);
        let to = Position::new(row.x_cm, row.z_cm);
        let server = reach(catalog, profile.half_extent_cm(), other) - STRIKE_MARGIN_CM;
        let lunge = sync
            .local_key()
            .and_then(|local| bodies.touch_distance(local, key))
            .map(|meters| (meters * 100.0) as i32 + LUNGE_CM);
        let reach = lunge.map_or(server, |lunge| lunge.min(server));
        (distance(from, to) <= i64::from(reach) && region.clear_attack_line(from, to))
            .then_some(key)
    }
}

struct Goal {
    /// Where the target is now.
    at: Position,
    /// Where to steer: ahead of a moving target.
    lead: Position,
    stop: i32,
    /// A fleeing target's velocity in cm per second.
    fleeing: Option<(i32, i32)>,
}

/// C012-I01 with ADR-0024: range plus both half extents.
pub(super) fn reach(catalog: &GameCatalog, own_cm: i32, other_cm: i32) -> i32 {
    catalog.0.attack().tuning().range_cm + own_cm + other_cm
}

fn profile_step(catalog: &GameCatalog) -> i32 {
    catalog.0.mount().step_cm()
}

fn distance(from: Position, to: Position) -> i64 {
    let dx = i64::from(to.x_cm) - i64::from(from.x_cm);
    let dz = i64::from(to.z_cm) - i64::from(from.z_cm);
    (dx * dx + dz * dz).isqrt()
}

/// The ground point under the cursor, in authoritative centimeters.
pub(super) fn ground_point(
    camera: &Camera,
    transform: &GlobalTransform,
    cursor: Vec2,
) -> Option<Position> {
    let ray = camera.viewport_to_world(transform, cursor).ok()?;
    let distance = ray.intersect_plane(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y))?;
    let point = ray.get_point(distance);
    Some(Position::new(
        (point.x * 100.0).round() as i32,
        (point.z * 100.0).round() as i32,
    ))
}
