//! Build atlas itineraries from directed catalog passages. Only snapshots advance a crossing.

use std::collections::{BTreeMap, VecDeque};
use tbg_world_core::{
    Direction, MoveProfile, Position, RegionId,
    content::{Bounds, Catalog, PassageDefinition, RegionDefinition},
    navigation::arrive_cm,
};

#[derive(Clone, Copy, Debug)]
struct RoadSeam {
    point: Position,
    outward: (i32, i32),
}

impl RoadSeam {
    fn new(region: &RegionDefinition, passage: &PassageDefinition) -> Option<Self> {
        let point = region.road_seam_goal(passage)?;
        let bounds = region.bounds();
        let outward = (
            i32::from(point.x_cm == bounds.max().x_cm) - i32::from(point.x_cm == bounds.min().x_cm),
            i32::from(point.z_cm == bounds.max().z_cm) - i32::from(point.z_cm == bounds.min().z_cm),
        );
        Some(Self { point, outward })
    }

    fn approach(self, region: &RegionDefinition, from: Position, profile: MoveProfile) -> Approach {
        let (x, z) = self.outward;
        let inset = profile.half_extent_cm();
        let dx = self.point.x_cm - from.x_cm;
        let dz = self.point.z_cm - from.z_cm;
        let forward = dx * x + dz * z;
        let edge = Position::new(from.x_cm + forward * x, from.z_cm + forward * z);
        if forward <= inset + arrive_cm(profile) && region.sweep_axis(from, edge, inset) {
            // The pilot stops at the last interior point. Keep walking through the real seam.
            return Approach::Steer(Direction::toward(Position::new(0, 0), Position::new(x, z)));
        }
        if forward < inset {
            // A manual approach may already be in the opening but off the route's center.
            return Approach::Steer(Direction::toward(
                Position::new(0, 0),
                Position::new(-x, -z),
            ));
        }
        Approach::MoveTo(Position::new(
            self.point.x_cm - x * inset,
            self.point.z_cm - z * inset,
        ))
    }
}

#[derive(Clone, Copy, Debug)]
struct Crossing {
    source: RegionId,
    next: RegionId,
    trigger: Bounds,
    arrival: Position,
    road: bool,
    seam: Option<RoadSeam>,
}

impl Crossing {
    fn new(catalog: &Catalog, source: RegionId, gate: &PassageDefinition) -> Option<Self> {
        let from = catalog.region_by_id(source)?;
        let region = catalog.region(gate.destination_region())?;
        Some(Self {
            source,
            next: catalog.region_id(region.key())?,
            trigger: gate.trigger(),
            arrival: region.spawn_pad_position(gate.destination_pad())?,
            road: !gate.is_portal(),
            seam: RoadSeam::new(from, gate),
        })
    }

    fn goal(self) -> Position {
        self.seam
            .map_or_else(|| self.trigger_center(), |seam| seam.point)
    }

    fn trigger_center(self) -> Position {
        let low = self.trigger.min();
        let high = self.trigger.max();
        Position::new(low.x_cm.midpoint(high.x_cm), low.z_cm.midpoint(high.z_cm))
    }

    fn exit_point(
        self,
        region: &RegionDefinition,
        from: Position,
        profile: MoveProfile,
    ) -> Option<Position> {
        let low = self.trigger.min();
        let high = self.trigger.max();
        // Leave enough space for the pilot's arrival tolerance to stay outside the trigger.
        let margin = profile.step_cm() + 1;
        [
            Position::new(low.x_cm.saturating_sub(margin), from.z_cm),
            Position::new(high.x_cm.saturating_add(margin), from.z_cm),
            Position::new(from.x_cm, low.z_cm.saturating_sub(margin)),
            Position::new(from.x_cm, high.z_cm.saturating_add(margin)),
        ]
        .into_iter()
        .filter(|&at| {
            !self.trigger.contains(at)
                && region.sweep_axis(from, at, profile.half_extent_cm())
                && !region
                    .passages()
                    .iter()
                    .any(|passage| passage.trigger().contains(at))
        })
        .min_by_key(|at| from.x_cm.abs_diff(at.x_cm) + from.z_cm.abs_diff(at.z_cm))
    }
}

/// Build walking routes without activating optional portal shortcuts.
fn connections(catalog: &Catalog, start: RegionId) -> BTreeMap<RegionId, Option<Crossing>> {
    let mut visited = BTreeMap::from([(start, None)]);
    let mut queue = VecDeque::from([start]);
    while let Some(source) = queue.pop_front() {
        let Some(region) = catalog.region_by_id(source) else {
            continue;
        };
        for gate in region.passages().iter().filter(|gate| !gate.is_portal()) {
            if let Some(crossing) = Crossing::new(catalog, source, gate)
                && let std::collections::btree_map::Entry::Vacant(entry) =
                    visited.entry(crossing.next)
            {
                entry.insert(Some(crossing));
                queue.push_back(crossing.next);
            }
        }
    }
    visited
}

#[cfg(test)]
pub(super) fn connected_sectors(catalog: &Catalog, start: RegionId) -> Vec<RegionId> {
    connections(catalog, start).into_keys().collect()
}

enum RoadEntry {
    New,
    Leaving(Position),
    Entering,
}

pub(super) enum Approach {
    MoveTo(Position),
    Steer(Direction),
    Wait,
    NoExit,
}

pub(super) struct Itinerary {
    crossings: VecDeque<Crossing>,
    destination: RegionId,
    point: Position,
    road_entry: RoadEntry,
}

impl Itinerary {
    pub(super) fn plan(
        catalog: &Catalog,
        source: RegionId,
        region: RegionId,
        point: Position,
        passage: Option<&PassageDefinition>,
    ) -> Option<Self> {
        let parents = connections(catalog, source);
        let mut crossings = VecDeque::new();
        let mut cursor = region;
        while cursor != source {
            let crossing = (*parents.get(&cursor)?)?;
            crossings.push_front(crossing);
            cursor = crossing.source;
        }
        // A clicked gate names a particular exit, even when two gates lead to the same sector.
        let (destination, point) = if let Some(gate) = passage {
            let crossing = Crossing::new(catalog, region, gate)?;
            crossings.push_back(crossing);
            (crossing.next, crossing.arrival)
        } else {
            (region, point)
        };
        Some(Self {
            crossings,
            destination,
            point,
            road_entry: RoadEntry::New,
        })
    }

    pub(super) fn current(&self) -> RegionId {
        self.crossings
            .front()
            .map_or(self.destination, |c| c.source)
    }

    pub(super) fn goal(&self) -> Position {
        self.crossings
            .front()
            .copied()
            .map_or(self.point, Crossing::goal)
    }

    pub(super) fn approach(
        &mut self,
        region: &RegionDefinition,
        profile: MoveProfile,
        from: Position,
        baseline: Position,
    ) -> Approach {
        let Some(crossing) = self.crossings.front().copied() else {
            return Approach::MoveTo(self.point);
        };
        if let Some(seam) = crossing.seam {
            return seam.approach(region, from, profile);
        }
        if crossing.road && matches!(self.road_entry, RoadEntry::New) {
            self.road_entry = if crossing.trigger.contains(baseline) {
                let Some(exit) = crossing.exit_point(region, baseline, profile) else {
                    return Approach::NoExit;
                };
                RoadEntry::Leaving(exit)
            } else {
                RoadEntry::Entering
            };
        }
        if let RoadEntry::Leaving(exit) = self.road_entry {
            if crossing.trigger.contains(from) {
                return Approach::MoveTo(exit);
            }
            // The server must observe an exit before it can recognize a new entry.
            if crossing.trigger.contains(baseline) {
                return Approach::Wait;
            }
            self.road_entry = RoadEntry::Entering;
        }
        if crossing.trigger.contains(from) {
            Approach::Wait
        } else {
            Approach::MoveTo(crossing.trigger_center())
        }
    }

    /// A confirmed jump into an unrelated region invalidates the old itinerary.
    pub(super) fn enter(&mut self, actual: RegionId) -> bool {
        if self.crossings.front().is_some_and(|c| c.next == actual) {
            self.crossings.pop_front();
            self.road_entry = RoadEntry::New;
        }
        self.current() == actual
    }

    /// Future sectors draw from the arrival pad. The current sector uses the pilot's real path.
    pub(super) fn preview(&self, region: RegionId) -> Option<(Option<Position>, Position, bool)> {
        let mut entry = None;
        for crossing in &self.crossings {
            if crossing.source == region {
                return Some((entry, crossing.goal(), true));
            }
            entry = Some(crossing.arrival);
        }
        (self.destination == region).then_some((entry, self.point, false))
    }
}
