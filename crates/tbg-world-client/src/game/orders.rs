//! Mouse orders for the local character (ADR-0024, ADR-0026).
//!
//! Right click walks to the clicked ground point. Left click on a creature
//! targets it, closes to striking reach and strikes whenever the server's
//! cooldown allows; left click on another player follows them. Movement keys
//! cancel any order. Orders only choose the goal; the core pilot plans the
//! route and chooses one steering vector per sent step, and the server still
//! decides every step and strike.

#[cfg(test)]
mod engage_tests;
mod travel;
#[cfg(test)]
use travel::connected_sectors;

use bevy::prelude::*;
use tbg_world_core::{
    Direction, MoveProfile, Position, RegionId,
    content::{Catalog, PassageDefinition},
    navigation::{Pilot, PilotRequest, PilotStep, arrive_cm},
};
use tbg_world_protocol::EntityLife;

use super::{
    GameCatalog, bodies::Bodies, catalog::footprint, obstacles::living_bodies, sync::ClientSync,
};

type EntityKey = (u64, u64);

/// Stop this far inside ranged weapon reach so fleeing targets stay shootable.
const RANGED_ENGAGE_MARGIN_CM: i32 = 150;
/// Fire a ranged shot only this far inside weapon reach so movement does not spoil it.
const RANGED_SHOOT_MARGIN_CM: i32 = 50;
/// Request a melee strike only this far inside reach: the target may move one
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
    /// Walk to the left of the own parked mount, then mount it (ADR-0027).
    MountAt(EntityKey),
}

#[derive(Resource, Default)]
pub(super) struct Orders {
    pub order: Order,
    pub melee_brawl: bool,
    pilot: Pilot,
    travel: Option<travel::Itinerary>,
    /// A mount order reached its mount; the mounting system sends the request.
    pub mount_ready: bool,
    /// The latest move order, for the ground marker.
    pub marker: Option<(Position, std::time::Duration)>,
}

impl Orders {
    pub fn pilot_route(&self) -> &[Position] {
        self.pilot.route()
    }
    pub fn give(&mut self, order: Order) {
        self.travel = None;
        self.marker = None;
        self.set_leg(order);
    }

    fn set_leg(&mut self, order: Order) {
        self.order = order;
        self.melee_brawl = false;
        self.mount_ready = false;
        self.pilot.reset();
    }

    pub fn travel_to(
        &mut self,
        catalog: &Catalog,
        source: RegionId,
        region: RegionId,
        point: Position,
        gate: Option<&PassageDefinition>,
    ) -> bool {
        let Some(plan) = travel::Itinerary::plan(catalog, source, region, point, gate) else {
            return false;
        };
        self.give(Order::MoveTo(plan.goal()));
        self.travel = Some(plan);
        true
    }

    pub fn travel_preview(&self, region: RegionId) -> Option<(Option<Position>, Position, bool)> {
        self.travel.as_ref()?.preview(region)
    }

    pub fn cancel_travel(&mut self) {
        if self.travel.is_some() {
            self.cancel();
        }
    }

    fn enter_region(&mut self, actual: RegionId) {
        let Some(plan) = &mut self.travel else { return };
        if actual == plan.current() {
            return;
        }
        if !plan.enter(actual) {
            self.cancel();
            return;
        }
        let next = plan.goal();
        self.set_leg(Order::MoveTo(next));
        self.marker = None;
    }

    pub fn cancel(&mut self) {
        self.give(Order::Idle);
    }

    /// The steering vector for the next sent step.
    pub fn steering(
        &mut self,
        sync: &ClientSync,
        catalog: &GameCatalog,
        bodies: &Bodies,
    ) -> (i8, i8) {
        let (Some(from), Some((region, profile))) =
            (sync.local_position(), sync.movement_context(&catalog.0))
        else {
            self.pilot.idle();
            return (0, 0);
        };
        if self.travel.is_some() {
            if let Some(actual) = catalog.0.region_id(region.key()) {
                self.enter_region(actual);
            }
            let baseline = sync.local_baseline_position().unwrap_or(from);
            match self
                .travel
                .as_mut()
                .map(|plan| plan.approach(region, profile, from, baseline))
            {
                Some(travel::Approach::MoveTo(point)) if self.order != Order::MoveTo(point) => {
                    self.set_leg(Order::MoveTo(point));
                }
                Some(travel::Approach::Steer(direction)) => {
                    self.pilot.idle();
                    return direction.components();
                }
                Some(travel::Approach::Wait) => {
                    self.pilot.idle();
                    return (0, 0);
                }
                Some(travel::Approach::NoExit) => {
                    self.cancel();
                    return (0, 0);
                }
                _ => {}
            }
        }
        let Some(goal) = self.goal(sync, catalog, bodies, profile) else {
            self.cancel();
            return (0, 0);
        };
        let remaining = distance(from, goal.at);
        let blocked_shot =
            matches!(self.order, Order::Engage(_)) && !region.clear_attack_line(from, goal.at);
        if remaining <= i64::from(goal.stop) && !blocked_shot {
            if matches!(self.order, Order::Engage(_))
                && sync.needs_turn_for_shot(&catalog.0, goal.at)
            {
                return Direction::toward(from, goal.at).components();
            }
            if matches!(self.order, Order::MoveTo(_)) {
                self.cancel();
                return (0, 0);
            }
            if matches!(self.order, Order::MountAt(_)) {
                self.mount_ready = true;
                self.pilot.idle();
                return (0, 0);
            }
            self.pilot.idle();
            // ADR-0025: run alongside fleeing prey instead of stopping and
            // starting again; the strike plays on the upper body meanwhile.
            return match goal.fleeing {
                Some((x, z))
                    if remaining > i64::from(goal.stop - PACE_SLACK_CM)
                        && (i64::from(x) * (i64::from(goal.at.x_cm) - i64::from(from.x_cm))
                            + i64::from(z) * (i64::from(goal.at.z_cm) - i64::from(from.z_cm)))
                            > 0 =>
                {
                    Direction::toward(Position::new(0, 0), Position::new(x, z)).components()
                }
                _ => (0, 0),
            };
        }
        let except = match self.order {
            Order::Engage(key) | Order::Follow(key) | Order::MountAt(key) => Some(key),
            _ => None,
        };
        let obstacles = living_bodies(sync, &catalog.0, except);
        let step = self.pilot.step(&PilotRequest {
            region,
            profile,
            from,
            goal: goal.lead,
            bodies: &obstacles,
        });
        match step {
            PilotStep::Steer(direction) => direction.components(),
            // At the reachable point nearest a blocked click, or no headway:
            // a move order ends; a chase waits for its target to move.
            PilotStep::Arrived | PilotStep::Unreachable => {
                debug!("Order {:?} at {from:?}: {step:?}", self.order);
                match self.order {
                    Order::MoveTo(_) => self.cancel(),
                    // As close as the ground allows: the server judges the reach.
                    Order::MountAt(_) => self.mount_ready = true,
                    _ => self.pilot.reset(),
                }
                (0, 0)
            }
        }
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
            Order::MountAt(key) => {
                let at = mount_side(sync, catalog, key)?;
                return Some(Goal {
                    at,
                    lead: at,
                    stop: arrive_cm(profile),
                    fleeing: None,
                });
            }
            Order::MoveTo(point) => {
                return Some(Goal {
                    at: point,
                    lead: point,
                    stop: arrive_cm(profile),
                    fleeing: None,
                });
            }
            Order::Engage(key) => (key, true),
            Order::Follow(key) => (key, false),
        };
        // An engaged target that stops being live (defeated, or returning to
        // its territory) ends the order: it cannot be struck, and the server
        // drops the selection, so chasing on would stand idle beside it.
        let row = sync.row(key).filter(|row| {
            if engage {
                sync.can_target(&catalog.0, key)
            } else {
                row.life != EntityLife::Defeated
            }
        })?;
        let (at, other) = contact_point(catalog, &row, sync.local_position()?);
        let weapon = sync
            .usable_weapon()
            .and_then(|id| weapon_reach(catalog, id, own, other));
        let stop = if engage {
            match weapon.filter(|_| !self.melee_brawl) {
                // ADR-0028 / ADR-0030: engaging closes into active weapon range.
                Some(weapon) => {
                    (weapon - RANGED_ENGAGE_MARGIN_CM).max(own + other + TOUCH_SLACK_CM)
                }
                // Auto-Farm, or no weapon in hand (ADR-0049): close into the mount's reach, and
                // no farther than where the mouth meets the skin (ADR-0025), since the strike
                // waits for that touch; stopping at the server's reach left the claw idle.
                None => melee_stop(sync, catalog, bodies, key, own, other),
            }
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
        let row = sync.row(key).filter(|_| sync.can_target(&catalog.0, key))?;
        let from = sync.local_position()?;
        let (region, profile) = sync.movement_context(&catalog.0)?;
        let (to, other) = contact_point(catalog, &row, from);
        let server = reach(catalog, profile.half_extent_cm(), other) - STRIKE_MARGIN_CM;
        let lunge = sync
            .local_key()
            .and_then(|local| bodies.touch_distance(local, key))
            .map(|meters| (meters * 100.0) as i32 + LUNGE_CM);
        let reach = lunge.map_or(server, |lunge| lunge.min(server));
        (distance(from, to) <= i64::from(reach) && region.clear_attack_line(from, to))
            .then_some(key)
    }

    /// ADR-0028 / ADR-0030: engaged target when within active weapon reach and clear line of sight.
    pub fn shoot_target(&self, sync: &ClientSync, catalog: &GameCatalog) -> Option<EntityKey> {
        let Order::Engage(key) = self.order else {
            return None;
        };
        let row = sync.row(key).filter(|_| sync.can_target(&catalog.0, key))?;
        let from = sync.local_position()?;
        let (region, profile) = sync.movement_context(&catalog.0)?;
        let (to, other) = contact_point(catalog, &row, from);
        let weapon_id = sync.usable_weapon()?;
        if sync.needs_turn_for_shot(&catalog.0, Position::new(row.x_cm, row.z_cm)) {
            return None;
        }
        let reach = weapon_reach(catalog, weapon_id, profile.half_extent_cm(), other)?
            - RANGED_SHOOT_MARGIN_CM;
        (distance(from, to) <= i64::from(reach) && region.clear_attack_line(from, to))
            .then_some(key)
    }
}

fn contact_point(
    catalog: &GameCatalog,
    row: &tbg_world_protocol::EntityRow,
    from: Position,
) -> (Position, i32) {
    let center = Position::new(row.x_cm, row.z_cm);
    let trunk = catalog
        .0
        .definition_id(row.content_ref)
        .and_then(|id| catalog.0.species(id.key))
        .and_then(|(_, s)| {
            s.trunk_contact(
                tbg_world_core::MovePose {
                    position: center,
                    facing: super::sync::decode_facing(row.facing)?,
                },
                from,
            )
        });
    trunk.unwrap_or_else(|| (center, footprint(&catalog.0, row.content_ref).unwrap_or(0)))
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

/// Where the rider stands to climb on: the parked mount's left side, at the
/// dismount offset (ADR-0027), so the climb starts where the clip begins.
fn mount_side(sync: &ClientSync, catalog: &GameCatalog, key: EntityKey) -> Option<Position> {
    let row = sync.row(key).filter(|row| row.life == EntityLife::Parked)?;
    let rider = catalog.0.mount().rider();
    let offset = tbg_world_core::collision::dismount_clearance_cm(
        rider.dismount_offset_cm(),
        footprint(&catalog.0, row.content_ref)?,
        rider.footprint_half_extent_cm(),
    ) as f32;
    let yaw = f32::from(row.facing) * std::f32::consts::FRAC_PI_4;
    // Facing +Z with +Y up, the left hand is at +X (ART-007 asset axes).
    let (x, z) = (yaw.cos(), -yaw.sin());
    Some(Position::new(
        row.x_cm + (x * offset).round() as i32,
        row.z_cm + (z * offset).round() as i32,
    ))
}

/// C012-I01 with ADR-0024: range plus both half extents.
pub(super) fn reach(catalog: &GameCatalog, own_cm: i32, other_cm: i32) -> i32 {
    catalog.0.attack().tuning().range_cm + own_cm + other_cm
}

/// Where a melee chase stops: inside the server's reach (C012-I01) and just short of the mouth
/// touching the target, which `strike_target` requires with the lunge (ADR-0025).
fn melee_stop(
    sync: &ClientSync,
    catalog: &GameCatalog,
    bodies: &Bodies,
    key: EntityKey,
    own_cm: i32,
    other_cm: i32,
) -> i32 {
    let server = reach(catalog, own_cm, other_cm) - STRIKE_MARGIN_CM;
    let touch = sync
        .local_key()
        .and_then(|local| bodies.touch_distance(local, key))
        .map(|meters| (meters * 100.0) as i32 - TOUCH_SLACK_CM);
    touch
        .map_or(server, |touch| touch.min(server))
        .max(own_cm + other_cm + TOUCH_SLACK_CM)
}

/// ADR-0028 / ADR-0030: the held weapon's reach plus both half extents; `None` for no weapon,
/// so an empty hand never engages from a crossbow's distance (ADR-0049).
pub(super) fn weapon_reach(
    catalog: &GameCatalog,
    weapon_id: u8,
    own_cm: i32,
    other_cm: i32,
) -> Option<i32> {
    let weapon = catalog.0.mount().weapon_by_id(weapon_id)?;
    Some(weapon.range_cm() + own_cm + other_cm)
}

fn profile_step(catalog: &GameCatalog) -> i32 {
    catalog.0.mount().step_cm()
}

fn distance(from: Position, to: Position) -> i64 {
    let dx = i64::from(to.x_cm) - i64::from(from.x_cm);
    let dz = i64::from(to.z_cm) - i64::from(from.z_cm);
    (dx * dx + dz * dz).isqrt()
}

/// The dressed ground point under the cursor, in authoritative centimeters (ADR-0068).
pub(super) fn ground_point(
    camera: &Camera,
    transform: &GlobalTransform,
    cursor: Vec2,
    ground: &super::world_dressing::Dressing,
) -> Option<Position> {
    let ray = camera.viewport_to_world(transform, cursor).ok()?;
    let point = ground.ray_hit(ray)?;
    Some(Position::new(
        (point.x * 100.0).round() as i32,
        (point.z * 100.0).round() as i32,
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tbg_world_protocol::{EntityLife, ServerMsg};

    use super::*;
    use crate::game::sync::tests::{fixture_catalog, ms, row, snapshot, start};

    #[test]
    fn an_engage_order_ends_when_its_target_stops_being_live() {
        let catalog = GameCatalog(Arc::new(fixture_catalog()));
        let bodies = Bodies::default();
        // The default fixture row is a player mount. Returning creatures, unlike
        // peers inside the Outpost, are valid hunting targets before they retreat.
        let mut animal = row(2, 1, 1_500);
        animal.content_ref = catalog
            .0
            .content_ref(tbg_world_core::content::ContentId {
                kind: tbg_world_core::content::DefinitionKind::Creature,
                key: "forest-creature",
            })
            .unwrap();
        let mut sync = start(&catalog.0, &[row(1, 1, 0), animal]);
        let mut orders = Orders::default();
        orders.give(Order::Engage((2, 1)));
        assert_ne!(
            orders.steering(&sync, &catalog, &bodies),
            (0, 0),
            "the chase starts"
        );
        let mut returning = animal;
        returning.life = EntityLife::Returning;
        sync.receive(
            &catalog.0,
            ServerMsg::Snapshot(snapshot(1, 2, 1, &[row(1, 1, 0), returning])),
            ms(50),
        )
        .unwrap();
        assert_eq!(orders.steering(&sync, &catalog, &bodies), (0, 0));
        assert_eq!(
            orders.order,
            Order::Idle,
            "no idle stand beside an unstrikable target"
        );
    }
    #[test]
    fn atlas_route_waits_for_the_destination_snapshot_then_restarts_the_pilot() {
        // C017-I03 / C017-I07: reaching a trigger does not establish a destination.
        use tbg_world_protocol::RegionBegin;
        let catalog = GameCatalog(Arc::new(fixture_catalog()));
        let home = catalog.0.region_id("capital").unwrap();
        let forest = catalog.0.region_id("outer-forest").unwrap();
        let home_definition = catalog.0.region_by_id(home).unwrap();
        let forest_definition = catalog.0.region_by_id(forest).unwrap();
        let gate = home_definition
            .passages()
            .iter()
            .find(|gate| !gate.is_portal() && gate.destination_region() == forest_definition.key())
            .unwrap();
        let goal = forest_definition.map_places()[0].position();
        let bodies = Bodies::default();
        let mut orders = Orders::default();
        assert!(orders.travel_to(&catalog.0, home, forest, goal, None));
        let seam = home_definition.road_seam_goal(gate).unwrap();
        assert_eq!(orders.travel_preview(home).unwrap().1, seam);
        let mut player = row(1, 1, gate.trigger().min().x_cm - 100);
        player.z_cm = seam.z_cm;
        let mut sync = start(&catalog.0, &[player]);
        assert_ne!(orders.steering(&sync, &catalog, &bodies), (0, 0));
        let (_, profile) = sync.movement_context(&catalog.0).unwrap();
        let near = seam.x_cm - profile.half_extent_cm() - arrive_cm(profile);
        let approach = orders.order;
        player.x_cm = near;
        sync.receive(
            &catalog.0,
            ServerMsg::Snapshot(snapshot(1, 2, 1, &[player])),
            ms(50),
        )
        .unwrap();
        assert_eq!(orders.steering(&sync, &catalog, &bodies), (127, 0));
        assert_eq!(orders.order, approach);
        sync.receive(
            &catalog.0,
            ServerMsg::RegionBegin(RegionBegin {
                region_epoch: 2,
                region_id: forest.get(),
                self_entity_id: 1,
                self_entity_generation: 2,
                begin_tick: 2,
            }),
            ms(100),
        )
        .unwrap();
        assert_eq!(orders.steering(&sync, &catalog, &bodies), (0, 0));
        assert_eq!(orders.order, approach);
        let arrival = forest_definition
            .spawn_pad_position(gate.destination_pad())
            .unwrap();
        let mut entered = row(1, 2, arrival.x_cm);
        entered.z_cm = arrival.z_cm;
        sync.receive(
            &catalog.0,
            ServerMsg::Snapshot(snapshot(2, 1, 2, &[entered])),
            ms(100),
        )
        .unwrap();
        assert_ne!(orders.steering(&sync, &catalog, &bodies), (0, 0));
        assert_eq!(orders.order, Order::MoveTo(goal));
        assert!(orders.travel_preview(home).is_none());
        orders.cancel_travel();
        assert_eq!(orders.order, Order::Idle);
        assert!(orders.pilot_route().is_empty());
        assert!(orders.travel_preview(forest).is_none());
    }

    #[test]
    fn atlas_road_route_started_inside_the_old_trigger_keeps_walking_outward() {
        // C017-I01: the region seam now governs crossing, including from inside the landmark.
        let catalog = GameCatalog(Arc::new(fixture_catalog()));
        let home = catalog.0.region("capital").unwrap();
        let forest = catalog.0.region("outer-forest").unwrap();
        let gate = home
            .passages()
            .iter()
            .find(|p| p.destination_region() == forest.key())
            .unwrap();
        let home_id = catalog.0.region_id(home.key()).unwrap();
        let forest_id = catalog.0.region_id(forest.key()).unwrap();
        let mut orders = Orders::default();
        let bodies = Bodies::default();
        assert!(orders.travel_to(
            &catalog.0,
            home_id,
            forest_id,
            forest.default_spawn_position(),
            None
        ));
        let entrance = orders.travel_preview(home_id).unwrap().1;
        let min_x = gate.trigger().min().x_cm;
        let max_x = gate.trigger().max().x_cm;
        let mut player = row(1, 1, min_x.midpoint(max_x));
        player.z_cm = entrance.z_cm;
        let mut sync = start(&catalog.0, &[player]);
        assert!(orders.steering(&sync, &catalog, &bodies).0 > 0);
        let Order::MoveTo(approach) = orders.order else {
            panic!("the route should still be walking to the seam")
        };
        assert!(approach.x_cm > max_x);
        player.x_cm = entrance.x_cm;
        player.z_cm += 200;
        sync.receive(
            &catalog.0,
            ServerMsg::Snapshot(snapshot(1, 2, 1, &[player])),
            ms(50),
        )
        .unwrap();
        assert_eq!(orders.steering(&sync, &catalog, &bodies), (127, 0));
        assert_eq!(orders.order, Order::MoveTo(approach));
    }

    #[test]
    fn atlas_route_follows_directed_catalog_gates_across_all_four_regions() {
        let catalog = fixture_catalog();
        let keys = [
            "capital",
            "outer-forest",
            "river-basin",
            "ancient-highlands",
        ];
        let ids = keys.map(|k| catalog.region_id(k).unwrap());
        assert!(
            ids.into_iter()
                .all(|id| connected_sectors(&catalog, ids[0]).contains(&id))
        );
        let final_point = catalog
            .region_by_id(ids[3])
            .unwrap()
            .default_spawn_position();
        let mut orders = Orders::default();
        assert!(orders.travel_to(&catalog, ids[0], ids[3], final_point, None));
        for pair in ids.windows(2) {
            let source = catalog.region_by_id(pair[0]).unwrap();
            let gate = source
                .passages()
                .iter()
                .find(|p| p.destination_region() == catalog.region_by_id(pair[1]).unwrap().key())
                .unwrap();
            let (_, at, exit) = orders.travel_preview(pair[0]).unwrap();
            assert!(exit);
            assert!(
                source
                    .road_seam_goal(gate)
                    .map_or_else(|| gate.trigger().contains(at), |seam| seam == at)
            );
            assert_eq!(orders.order, Order::MoveTo(at));
            orders.enter_region(pair[1]);
        }
        assert_eq!(orders.order, Order::MoveTo(final_point));
        let gate = catalog
            .region_by_id(ids[3])
            .unwrap()
            .passages()
            .first()
            .unwrap();
        let target = catalog.region_id(gate.destination_region()).unwrap();
        assert!(orders.travel_to(&catalog, ids[3], ids[3], final_point, Some(gate)));
        assert!(orders.travel_preview(ids[3]).unwrap().2);
        orders.enter_region(target);
        let pad = catalog
            .region_by_id(target)
            .unwrap()
            .spawn_pad_position(gate.destination_pad())
            .unwrap();
        assert_eq!(orders.order, Order::MoveTo(pad));
        orders.give(Order::Engage((10, 1)));
        assert!(orders.travel_preview(target).is_none());
        assert_eq!(orders.order, Order::Engage((10, 1)));
    }

    #[test]
    fn island_walks_reach_the_glacier_and_only_explicit_orders_use_portals() {
        let catalog = fixture_catalog();
        let city = catalog.region_id("capital").unwrap();
        let arena = catalog.region_id("ancestral-arena").unwrap();
        let frozen = catalog.region_id("frozen-desert").unwrap();
        let city_definition = catalog.region_by_id(city).unwrap();
        let goal = city_definition.default_spawn_position();
        let arena_gate = city_definition
            .passages()
            .iter()
            .find(|p| p.is_portal() && p.destination_region() == "ancestral-arena")
            .unwrap();
        let mut orders = Orders::default();
        assert!(orders.travel_to(&catalog, city, frozen, goal, None));
        let road_goal = orders.travel_preview(city).unwrap().1;
        assert!(
            city_definition
                .passages()
                .iter()
                .any(|p| city_definition.road_seam_goal(p) == Some(road_goal))
        );
        assert!(!orders.travel_to(&catalog, city, arena, goal, None));
        assert!(orders.travel_to(&catalog, city, city, goal, Some(arena_gate)));
        let portal_goal = orders.travel_preview(city).unwrap().1;
        assert!(arena_gate.trigger().contains(portal_goal));
    }
}
