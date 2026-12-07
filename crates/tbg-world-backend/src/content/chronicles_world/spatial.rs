//! Spatial Chronicles checks: objective targets, waypoints, kill spawns, guaranteed drops and risk notices against the world map.

use super::super::{
    BackendCatalog, ObjectiveDef, QuestDef, QuestObjectiveKind as K, RiskNotice, Waypoint,
    WaypointTarget, canonical_id_key,
};
use super::Problems;
use super::map::{Pos, RegionMap, Tier, WorldMap};

/// Whether the declared notice honestly warns about the required one. Lawless risk must be
/// named as such: a competitive notice does not tell the explorer that others may loot them.
pub(super) fn covers(declared: RiskNotice, required: RiskNotice) -> bool {
    match required {
        RiskNotice::Safe => true,
        RiskNotice::Wild => declared >= RiskNotice::Wild,
        RiskNotice::Lawless => declared == RiskNotice::Lawless,
        RiskNotice::Competitive => declared == RiskNotice::Competitive,
    }
}

/// Checks every objective of one quest and the quest's risk notice.
pub(super) fn check_quest(
    catalog: &BackendCatalog,
    world: &WorldMap,
    def: &QuestDef,
    out: &mut Problems,
) {
    let mut required = RiskNotice::Safe;
    let mut raise = |tier: Tier| required = required.max(tier.notice());
    if let Some(r) = &def.region
        && !world.regions.contains_key(r)
    {
        out.add(&def.id, format!("region {r} is not a world region"));
    }
    for (_, o) in def.objectives() {
        let at = |m: String| format!("objective {}: {m}", o.id);
        if let Some(r) = &o.region
            && !world.regions.contains_key(r)
        {
            out.add(
                &def.id,
                at(format!("region filter {r} is not a world region")),
            );
            continue;
        }
        match objective_tier(catalog, world, o) {
            Ok(Some(tier)) => raise(tier),
            Ok(None) => {}
            Err(m) => out.add(&def.id, at(m)),
        }
        if let Some(wp) = &o.waypoint {
            if o.region.as_ref().is_some_and(|r| *r != wp.region) {
                out.add(
                    &def.id,
                    at(format!(
                        "waypoint lies in {} outside the objective region",
                        wp.region
                    )),
                );
            }
            match waypoint(world, wp) {
                Ok((region, pos)) => raise(region.tier_at(pos)),
                Err(m) => out.add(&def.id, at(format!("waypoint {m}"))),
            }
        }
    }
    if !covers(def.risk, required) {
        out.add(
            &def.id,
            format!(
                "declares {:?} risk but its objectives demand {required:?}",
                def.risk
            ),
        );
    }
}

/// Resolves a waypoint to its region and floor point.
pub(super) fn waypoint<'a>(
    world: &'a WorldMap,
    wp: &Waypoint,
) -> Result<(&'a RegionMap, Pos), String> {
    let region = world
        .regions
        .get(&wp.region)
        .ok_or_else(|| format!("region {} does not exist", wp.region))?;
    let pos = match &wp.at {
        WaypointTarget::Npc(id) => world
            .residents
            .get(id)
            .filter(|r| r.region == wp.region)
            .map(|r| r.pos),
        WaypointTarget::Place(id) => region.place(id),
        WaypointTarget::Territory(id) => region.territory(id),
        WaypointTarget::Passage(id) => region.passage(id),
        WaypointTarget::Point { x_cm, z_cm } => Some((*x_cm, *z_cm)),
    }
    .ok_or_else(|| format!("{:?} does not resolve in {}", wp.at, wp.region))?;
    // Named markers may sit on a building; a literal point must be somewhere one can stand.
    let literal = matches!(wp.at, WaypointTarget::Point { .. });
    if !region.in_bounds(pos) || (literal && !region.walkable(pos)) {
        return Err(format!("{:?} is outside bounds or not walkable", wp.at));
    }
    Ok((region, pos))
}

/// The risk tier an objective's own target implies, if any.
fn objective_tier(
    catalog: &BackendCatalog,
    world: &WorldMap,
    o: &ObjectiveDef,
) -> Result<Option<Tier>, String> {
    let place_region = || {
        o.region
            .as_deref()
            .or(o.waypoint.as_ref().map(|w| w.region.as_str()))
            .and_then(|r| world.regions.get(r))
            .ok_or_else(|| format!("{:?} needs a region to resolve {}", o.kind, o.target))
    };
    let tier = match o.kind {
        K::VisitRegion => {
            let r = world
                .regions
                .get(&o.target)
                .ok_or_else(|| format!("region {} does not exist", o.target))?;
            r.default_tier()
        }
        K::ReachLocation | K::DiscoverArea => {
            let r = place_region()?;
            let pos = r
                .place(&o.target)
                .ok_or_else(|| format!("place {} is not on the {} map", o.target, r.id))?;
            r.tier_at(pos)
        }
        K::VisitBuilding => {
            let r = place_region()?;
            let pos = r
                .building(&o.target)
                .ok_or_else(|| format!("building {} does not stand in {}", o.target, r.id))?;
            r.tier_at(pos)
        }
        K::UsePassage => {
            let r = place_region()?;
            let pos = r
                .passage(&o.target)
                .ok_or_else(|| format!("passage {} does not exist in {}", o.target, r.id))?;
            r.tier_at(pos)
        }
        K::InteractWithNpc => {
            let npc = world
                .residents
                .get(&o.target)
                .ok_or_else(|| format!("resident {} does not exist", o.target))?;
            if o.region.as_ref().is_some_and(|r| *r != npc.region) {
                return Err(format!("resident {} lives in {}", o.target, npc.region));
            }
            world.regions[&npc.region].tier_at(npc.pos)
        }
        K::KillCreature | K::KillAlpha | K::KillBandit => kill_tier(world, o)?,
        _ => return drop_check(catalog, world, o).map(|()| None),
    };
    drop_check(catalog, world, o)?;
    Ok(Some(tier))
}

/// The most lenient tier where a kill objective can be completed; the target must spawn at a
/// reachable point of the objective's region (or anywhere when unfiltered).
fn kill_tier(world: &WorldMap, o: &ObjectiveDef) -> Result<Tier, String> {
    let wildcard = o.target == "*";
    let key = canonical_id_key(&o.target);
    let mut matched = false;
    let mut best: Option<Tier> = None;
    for region in world.scope(o.region.as_deref()) {
        for (sp, info) in region.species_info() {
            let fits = match o.kind {
                K::KillCreature => wildcard || sp == key,
                K::KillAlpha => info.elite && (wildcard || sp == key),
                _ => match &info.bandit_org {
                    None => false,
                    Some(org) => wildcard || *org == o.target || sp == key,
                },
            };
            if !fits {
                continue;
            }
            matched = true;
            for pos in region.spawn_points(&sp) {
                if region.walkable(pos) {
                    let tier = region.tier_at(pos);
                    best = Some(best.map_or(tier, |b| b.min(tier)));
                }
            }
        }
    }
    let scope = o.region.as_deref().unwrap_or("the world");
    match (matched, best) {
        (false, _) => Err(format!(
            "{:?} target {} does not live in {scope}",
            o.kind, o.target
        )),
        (true, None) => Err(format!(
            "{:?} target {} never spawns at a reachable point of {scope}",
            o.kind, o.target
        )),
        (true, Some(tier)) => Ok(tier),
    }
}

/// A guaranteed drop needs a creature that spawns in scope and whose loot holds the item.
fn drop_check(catalog: &BackendCatalog, world: &WorldMap, o: &ObjectiveDef) -> Result<(), String> {
    let Some(from) = &o.guaranteed_drop_from else {
        return Ok(());
    };
    let creature = catalog
        .creatures
        .get(from)
        .ok_or_else(|| format!("guaranteed_drop_from {from} is not a creature"))?;
    let in_loot = catalog
        .loot_tables
        .get(&creature.loot_table_id)
        .is_some_and(|t| {
            t.guaranteed
                .iter()
                .chain(&t.entries)
                .chain(&t.bonus)
                .any(|e| e.item_id == o.target)
        });
    if !in_loot {
        return Err(format!("{from}'s loot never holds {}", o.target));
    }
    let key = canonical_id_key(from);
    let spawns = world
        .scope(o.region.as_deref())
        .iter()
        .any(|r| r.spawn_points(&key).into_iter().any(|p| r.walkable(p)));
    if !spawns {
        return Err(format!("{from} never spawns where the drop is expected"));
    }
    Ok(())
}
