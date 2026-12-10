//! Build atlas itineraries from directed catalog passages. Only snapshots advance a crossing.

use std::collections::{BTreeMap, VecDeque};
use tbg_world_core::{
    Position, RegionId,
    content::{Bounds, Catalog, PassageDefinition},
};

#[derive(Clone, Copy, Debug)]
struct Crossing {
    source: RegionId,
    next: RegionId,
    trigger: Bounds,
    arrival: Position,
}

impl Crossing {
    fn new(catalog: &Catalog, source: RegionId, gate: &PassageDefinition) -> Option<Self> {
        let region = catalog.region(gate.destination_region())?;
        Some(Self {
            source,
            next: catalog.region_id(region.key())?,
            trigger: gate.trigger(),
            arrival: region.spawn_pad_position(gate.destination_pad())?,
        })
    }

    fn center(self) -> Position {
        let low = self.trigger.min();
        let high = self.trigger.max();
        Position::new(low.x_cm.midpoint(high.x_cm), low.z_cm.midpoint(high.z_cm))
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

pub(super) struct Itinerary {
    crossings: VecDeque<Crossing>,
    destination: RegionId,
    point: Position,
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
            .map_or(self.point, Crossing::center)
    }

    pub(super) fn waiting_inside(&self, at: Position) -> bool {
        self.crossings
            .front()
            .is_some_and(|c| c.trigger.contains(at))
    }

    /// A confirmed jump into an unrelated region invalidates the old itinerary.
    pub(super) fn enter(&mut self, actual: RegionId) -> bool {
        if self.crossings.front().is_some_and(|c| c.next == actual) {
            self.crossings.pop_front();
        }
        self.current() == actual
    }

    /// Future sectors draw from the arrival pad. The current sector uses the pilot's real path.
    pub(super) fn preview(&self, region: RegionId) -> Option<(Option<Position>, Position, bool)> {
        let mut entry = None;
        for crossing in &self.crossings {
            if crossing.source == region {
                return Some((entry, crossing.center(), true));
            }
            entry = Some(crossing.arrival);
        }
        (self.destination == region).then_some((entry, self.point, false))
    }
}
