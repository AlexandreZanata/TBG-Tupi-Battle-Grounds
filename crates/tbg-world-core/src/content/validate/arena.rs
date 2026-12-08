//! Semantic validation of a region's Ancestral Arena: field, preparation points and tuning (ADR-0070).

use super::super::definition::{ArenaDefinition, MAX_DUEL_MARKS, RegionSource};
use super::super::geometry::Area;
use super::super::{CatalogError, CatalogErrorClass as Error};
use super::invalid;
use crate::Position;

/// Smallest and largest field semi-axis an arena may author (8 m and 60 m).
const FIELD_RADIUS_CM: std::ops::RangeInclusive<i32> = 800..=6_000;
/// Two start marks of a lane must stand at least 8 m apart so no blow lands at the gong.
const MIN_MARK_GAP_CM: i64 = 800;

pub(super) fn validate(region: &RegionSource, mount_extent_cm: i32) -> Result<(), CatalogError> {
    let Some(arena) = region.arena.as_ref() else {
        return Ok(());
    };
    let error = |class, field| invalid(class, &region.id, field);
    let (rx, rz) = arena.field().radii_cm();
    if !FIELD_RADIUS_CM.contains(&rx) || !FIELD_RADIUS_CM.contains(&rz) {
        return Err(error(Error::InvalidGeometry, "arena.field"));
    }
    let margin = arena.tuning().entry_margin_cm();
    let center = arena.field().center();
    let reach = Area::swept(center, center, 0).expanded(rx.max(rz).saturating_add(margin));
    if !region.bounds.wide().contains(reach) {
        return Err(error(Error::InvalidGeometry, "arena.field"));
    }
    validate_tuning(arena).map_err(|field| error(Error::InvalidTuning, field))?;
    let walkable = |p: Position| region_walkable(region, p, mount_extent_cm);
    for side in 0..2 {
        let prep = arena.preparation(side);
        if arena.field().contains_with_margin(prep, margin) || !walkable(prep) {
            return Err(error(Error::InvalidGeometry, "arena.preparation"));
        }
        let mark = arena.team_mark(side);
        if !arena.field().contains(mark) || !walkable(mark) {
            return Err(error(Error::InvalidGeometry, "arena.team_marks"));
        }
    }
    let lanes = arena.duel_marks();
    if lanes.is_empty() || lanes.len() > MAX_DUEL_MARKS {
        return Err(error(Error::SizeLimit, "arena.duel_marks"));
    }
    for lane in lanes {
        let [a, b] = lane.sides();
        let fits = [a, b]
            .iter()
            .all(|&p| arena.field().contains(p) && walkable(p));
        if !fits || squared_gap(a, b) < MIN_MARK_GAP_CM * MIN_MARK_GAP_CM {
            return Err(error(Error::InvalidGeometry, "arena.duel_marks"));
        }
    }
    Ok(())
}

fn validate_tuning(arena: &ArenaDefinition) -> Result<(), &'static str> {
    let tuning = arena.tuning();
    let checks: [(bool, &'static str); 7] = [
        (
            (20..=400).contains(&tuning.countdown_ticks()),
            "arena.tuning.countdown_ticks",
        ),
        (
            (600..=12_000).contains(&tuning.bout_limit_ticks()),
            "arena.tuning.bout_limit_ticks",
        ),
        (
            (0..=1_200).contains(&tuning.rejoin_ticks()),
            "arena.tuning.rejoin_ticks",
        ),
        (
            (100..=2_400).contains(&tuning.invite_ticks()),
            "arena.tuning.invite_ticks",
        ),
        (
            (100..=1_200).contains(&tuning.clearance_ticks()),
            "arena.tuning.clearance_ticks",
        ),
        (
            (0..=1_500).contains(&tuning.entry_margin_cm()),
            "arena.tuning.entry_margin_cm",
        ),
        (
            (2..=8).contains(&tuning.max_group_side()),
            "arena.tuning.max_group_side",
        ),
    ];
    match checks.iter().find(|(ok, _)| !ok) {
        Some((_, field)) => Err(field),
        None => Ok(()),
    }
}

fn squared_gap(a: Position, b: Position) -> i64 {
    let dx = i64::from(a.x_cm) - i64::from(b.x_cm);
    let dz = i64::from(a.z_cm) - i64::from(b.z_cm);
    dx * dx + dz * dz
}

/// A mounted body fits at `p`: inside the bounds and clear of obstacles and water.
fn region_walkable(region: &RegionSource, p: Position, extent_cm: i32) -> bool {
    let body = Area::swept(p, p, extent_cm.max(0));
    region.bounds.wide().contains(body)
        && region
            .obstacles
            .iter()
            .chain(region.water.iter())
            .all(|blocked| !blocked.wide().intersects(body))
}
