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

use super::{GameCatalog, catalog::footprint, pathing::NavGrid, sync::ClientSync};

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
        now: Duration,
    ) -> (i8, i8) {
        let (Some(from), Some((region, profile))) =
            (sync.local_position(), sync.movement_context(&catalog.0))
        else {
            return (0, 0);
        };
        let Some((goal, stop_cm)) = self.goal(sync, catalog, profile) else {
            self.cancel();
            return (0, 0);
        };
        let remaining = distance(from, goal);
        if remaining <= i64::from(stop_cm) {
            if matches!(self.order, Order::MoveTo(_)) {
                self.cancel();
            }
            self.route.clear();
            return (0, 0);
        }
        self.plan(region, profile, from, goal, now);
        let step = i64::from(profile_step(catalog));
        while self.route.len() > 1 && distance(from, self.route[0]) <= step {
            self.route.remove(0);
        }
        let Some(&waypoint) = self.route.first() else {
            self.cancel();
            return (0, 0);
        };
        Direction::toward(from, waypoint).components()
    }

    /// Where to go and how close is close enough.
    fn goal(
        &self,
        sync: &ClientSync,
        catalog: &GameCatalog,
        profile: MoveProfile,
    ) -> Option<(Position, i32)> {
        let own = profile.half_extent_cm();
        match self.order {
            Order::Idle => None,
            Order::MoveTo(point) => Some((point, profile_step(catalog) / 2 + 1)),
            Order::Engage(key) | Order::Follow(key) => {
                let row = sync
                    .row(key)
                    .filter(|row| row.life != EntityLife::Defeated)?;
                let other = footprint(&catalog.0, row.content_ref).unwrap_or(0);
                let stop = if matches!(self.order, Order::Engage(_)) {
                    reach(catalog, own, other) - ENGAGE_MARGIN_CM
                } else {
                    own + other + FOLLOW_GAP_CM
                };
                Some((Position::new(row.x_cm, row.z_cm), stop.max(1)))
            }
        }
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

    /// The engaged target, when it is alive and within striking reach.
    pub fn strike_target(&self, sync: &ClientSync, catalog: &GameCatalog) -> Option<EntityKey> {
        let Order::Engage(key) = self.order else {
            return None;
        };
        let row = sync.row(key).filter(|row| row.life == EntityLife::Live)?;
        let from = sync.local_position()?;
        let (region, profile) = sync.movement_context(&catalog.0)?;
        let other = footprint(&catalog.0, row.content_ref).unwrap_or(0);
        let to = Position::new(row.x_cm, row.z_cm);
        let reach = reach(catalog, profile.half_extent_cm(), other) - STRIKE_MARGIN_CM;
        (distance(from, to) <= i64::from(reach) && region.clear_attack_line(from, to))
            .then_some(key)
    }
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
