//! The Ancestral Trail's route (`ADR-0067` §7): the next point inside the explorer's region (the
//! goal itself, or the passage that starts the shortest crossing towards its region) and the
//! walkable path to it on the region `NavGrid`. Paths are planned off the frame thread.

use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

use bevy::math::Vec2;
use tbg_world_core::{Position, content::Catalog, navigation::NavGrid};

use super::target::Goal;

/// Clearance of the footprints' path: a walker, not a mount.
pub(super) const EXTENT_CM: i32 = 60;

fn center(low: Position, high: Position) -> Position {
    Position::new(low.x_cm.midpoint(high.x_cm), low.z_cm.midpoint(high.z_cm))
}

/// The point to walk to inside `here`: the goal when it lies in this region, otherwise the
/// trigger centre of the first passage of the fewest crossings to the goal's region.
pub(in crate::game) fn hop(catalog: &Catalog, here: &str, goal: &Goal) -> Option<Position> {
    if goal.region == here {
        return Some(goal.at);
    }
    // Breadth-first over directed passages; each region remembers the first gate that led to it.
    let mut first: BTreeMap<String, Option<Position>> = BTreeMap::from([(here.to_owned(), None)]);
    let mut queue = VecDeque::from([here.to_owned()]);
    while let Some(key) = queue.pop_front() {
        let Some(region) = catalog.region(&key) else {
            continue;
        };
        let inherited = first.get(&key).copied().flatten();
        for gate in region.passages() {
            let next = gate.destination_region();
            if first.contains_key(next) || catalog.region(next).is_none() {
                continue;
            }
            let gate_at =
                inherited.or_else(|| Some(center(gate.trigger().min(), gate.trigger().max())));
            if next == goal.region {
                return gate_at;
            }
            first.insert(next.to_owned(), gate_at);
            queue.push_back(next.to_owned());
        }
    }
    None
}

/// A path request handed to the task pool.
pub(super) struct Request {
    pub catalog: Arc<Catalog>,
    pub region: String,
    pub from: Position,
    pub to: Position,
    /// The grid of an earlier plan in the same region, reused when it still matches.
    pub grid: Option<Arc<NavGrid>>,
}

pub(super) struct Planned {
    pub region: String,
    pub grid: Option<Arc<NavGrid>>,
    /// From the explorer to the hop, in metres.
    pub path: Vec<Vec2>,
}

fn meters(p: Position) -> Vec2 {
    Vec2::new(p.x_cm as f32, p.z_cm as f32) * 0.01
}

/// Plan the walkable path; runs on the async compute pool, never on a frame system.
pub(super) fn plan(request: Request) -> Planned {
    let Request {
        catalog,
        region,
        from,
        to,
        grid,
    } = request;
    let Some(definition) = catalog.region(&region) else {
        return Planned {
            region,
            grid: None,
            path: Vec::new(),
        };
    };
    let grid = grid
        .filter(|g| g.matches(definition, EXTENT_CM))
        .unwrap_or_else(|| Arc::new(NavGrid::build(definition, EXTENT_CM)));
    let legs = grid.route(definition, from, to).unwrap_or_else(|| vec![to]);
    let path = std::iter::once(meters(from))
        .chain(legs.into_iter().map(meters))
        .collect();
    Planned {
        region,
        grid: Some(grid),
        path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::chronicles::trail::target::Goal;

    fn catalog() -> Arc<Catalog> {
        Arc::new(crate::game::catalog::load().expect("bundled catalog"))
    }

    /// ADR-0067 §7: a goal in another region routes through the first passage towards it.
    #[test]
    fn adr0067_cross_region_goal_leads_to_a_passage() {
        let catalog = catalog();
        let region = catalog
            .regions()
            .iter()
            .find(|r| !r.passages().is_empty())
            .expect("a region with a passage");
        let gate = &region.passages()[0];
        let goal = Goal {
            region: gate.destination_region().to_owned(),
            at: Position::new(0, 0),
        };
        let at = hop(&catalog, region.key(), &goal).expect("a hop");
        let (low, high) = (gate.trigger().min(), gate.trigger().max());
        assert!(at.x_cm >= low.x_cm && at.x_cm <= high.x_cm);
        assert!(at.z_cm >= low.z_cm && at.z_cm <= high.z_cm);
        // Same region: the goal itself.
        let here = Goal {
            region: region.key().to_owned(),
            at: Position::new(10, 20),
        };
        assert_eq!(
            hop(&catalog, region.key(), &here),
            Some(Position::new(10, 20))
        );
    }

    /// ADR-0067 §7: the planned path starts at the explorer and ends at the hop when reachable.
    #[test]
    fn adr0067_in_region_path_runs_from_explorer_to_hop() {
        let catalog = catalog();
        let region = catalog.regions().first().expect("a region");
        let from = region.default_spawn_position();
        let to = Position::new(from.x_cm + 800, from.z_cm);
        let planned = plan(Request {
            catalog: catalog.clone(),
            region: region.key().to_owned(),
            from,
            to,
            grid: None,
        });
        assert_eq!(planned.path.first().copied(), Some(meters(from)));
        assert!(planned.path.len() >= 2);
        assert!(planned.grid.is_some());
    }
}
