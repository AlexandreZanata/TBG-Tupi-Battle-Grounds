//! Where the tracked quest leads (`ADR-0067` §7, C-W01): the NPC to return to once it is ready,
//! otherwise the waypoint of the first open objective of the shown step (`npc`, `place`,
//! `territory`, `passage` or `point`), falling back to the objective's kind and target. Pure
//! presentation over the server's counts.

use tbg_world_core::{
    Position,
    content::{Catalog, RegionDefinition},
};

use crate::game::chronicles::{
    catalog::{Objective, Quest, WaypointAt},
    npcs::NpcDirectory,
    state::{ActiveQuest, QuestState, query},
};

/// A point in a named region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::game) struct Goal {
    pub region: String,
    pub at: Position,
}

fn center(low: Position, high: Position) -> Position {
    Position::new(low.x_cm.midpoint(high.x_cm), low.z_cm.midpoint(high.z_cm))
}

fn npc_goal(npcs: &NpcDirectory, id: &str) -> Option<Goal> {
    let npc = npcs.get(id)?;
    Some(Goal {
        region: npc.region_key.clone(),
        at: npc.at,
    })
}

fn territory_center(region: &RegionDefinition, id: &str) -> Option<Position> {
    let territory = region.territories().iter().find(|t| t.key() == id)?;
    region.spawn_pad_position(territory.home_pad_key())
}

fn resolve(at: &WaypointAt, region: &RegionDefinition, npcs: &NpcDirectory) -> Option<Goal> {
    let point = match at {
        WaypointAt::Npc(id) => return npc_goal(npcs, id),
        WaypointAt::Place(id) => region
            .map_places()
            .iter()
            .find(|p| &p.id == id)
            .map(|p| p.position())?,
        WaypointAt::Territory(id) => territory_center(region, id)?,
        WaypointAt::Passage(id) => {
            let gate = region.passages().iter().find(|p| p.key() == id)?;
            center(gate.trigger().min(), gate.trigger().max())
        }
        WaypointAt::Point { x_cm, z_cm } => Position::new(*x_cm, *z_cm),
    };
    Some(Goal {
        region: region.key().to_owned(),
        at: point,
    })
}

/// The kind/target fallback when an objective names no waypoint.
fn by_kind(
    objective: &Objective,
    quest: &Quest,
    region: &RegionDefinition,
    catalog: &Catalog,
    npcs: &NpcDirectory,
) -> Option<Goal> {
    match objective.kind.as_str() {
        "interact_with_npc" => npc_goal(npcs, &objective.target),
        "deliver_item" => quest
            .turn_in
            .as_deref()
            .or(quest.giver.as_deref())
            .and_then(|id| npc_goal(npcs, id)),
        "kill_creature" | "tame_creature" => {
            let home = region.territories().iter().find(|t| {
                t.residents()
                    .iter()
                    .any(|r| r.species_key() == objective.target)
            })?;
            Some(Goal {
                region: region.key().to_owned(),
                at: region.spawn_pad_position(home.home_pad_key())?,
            })
        }
        "visit_region" => {
            let target = catalog.region(&objective.target)?;
            Some(Goal {
                region: target.key().to_owned(),
                at: target.default_spawn_position(),
            })
        }
        _ => None,
    }
}

/// The goal of the tracked quest, or `None` when nothing on the map stands for it.
pub(in crate::game) fn goal(
    quest: &Quest,
    state: QuestState,
    row: Option<&ActiveQuest>,
    catalog: &Catalog,
    npcs: &NpcDirectory,
    here: &str,
) -> Option<Goal> {
    match state {
        QuestState::Ready => {
            let id = quest.turn_in.as_deref().or(quest.giver.as_deref())?;
            return npc_goal(npcs, id);
        }
        QuestState::Active => {}
        _ => return None,
    }
    let step = query::shown_step(quest, row);
    let (_, objective, _) =
        query::counts(quest, row).find(|(s, o, count)| *s == step && *count < o.count)?;
    let region_key = objective
        .waypoint
        .as_ref()
        .map(|w| w.region.as_str())
        .or(objective.region.as_deref())
        .or(quest.region.as_deref())
        .unwrap_or(here);
    let region = catalog.region(region_key)?;
    objective
        .waypoint
        .as_ref()
        .and_then(|w| resolve(&w.at, region, npcs))
        .or_else(|| by_kind(objective, quest, region, catalog, npcs))
}
