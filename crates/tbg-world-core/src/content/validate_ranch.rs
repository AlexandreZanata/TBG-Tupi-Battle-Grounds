//! Semantic validation of the Grand Frontier Ranch contract (ADR-0051).

use std::collections::BTreeSet;

use super::geometry::Bounds;
use super::validate::invalid;
use super::{
    CatalogError, CatalogErrorClass as Error, ExhibitFamily, ExhibitPen, ExhibitSlot, PenPurpose,
    PenStatus, RegionDefinition, StructureKind, valid_key,
};
use crate::Position;

/// A slot keeps this much of the pen around its center for the body and the turn.
const SLOT_INSET_CM: i32 = 120;
/// The wander area stays clear of the fence by this margin.
const ROAM_INSET_CM: i32 = 80;
/// A visitor inspects from close enough to read the animal (RANCH-A4).
const INSPECT_REACH_CM: i32 = 800;
/// The plaque sits on the fence line, beside the inspection point.
const SIGN_FENCE_CM: i32 = 120;
const SIGN_INSPECT_CM: i32 = 300;
const WORKER_HALF_EXTENT_CM: i32 = 25;
const WORKER_STEP_CM: i32 = 40;
const MAX_STOP_SECONDS: u16 = 120;

pub(in crate::content) fn validate(
    region: &RegionDefinition,
    supported: &dyn Fn(ExhibitFamily) -> bool,
) -> Result<(), CatalogError> {
    let Some(ranch) = region.ranch() else {
        return Ok(());
    };
    let err = |field| invalid(Error::InvalidDefinition, region.key(), field);
    let served = region
        .settlement_services()
        .iter()
        .any(|s| s.id == ranch.service_key());
    if !valid_key(ranch.key()) || !served || ranch.pens().is_empty() {
        return Err(err("ranch"));
    }
    let mut pens = BTreeSet::new();
    let mut slots = BTreeSet::new();
    let mut fenced: Vec<(ExhibitFamily, Bounds)> = Vec::new();
    for pen in ranch.pens() {
        let footprint = enclosure(region, pen).ok_or_else(|| err("ranch.pens.structure_id"))?;
        if !valid_key(pen.key()) || !pens.insert(pen.key()) || !pen_shape_ok(pen, footprint) {
            return Err(err("ranch.pens"));
        }
        if let Some(family) = pen.family() {
            // RANCH-A1: only a family with real mount support may be shown as stock.
            if pen.status() == PenStatus::Open && !supported(family) {
                return Err(err("ranch.pens.family"));
            }
            fenced.push((family, footprint));
        }
        for slot in pen.slots() {
            if !valid_key(slot.key()) || !slots.insert(slot.key()) {
                return Err(err("ranch.slots.id"));
            }
            if !slot_ok(region, footprint, pen.family(), slot) {
                return Err(err("ranch.slots"));
            }
        }
        if !spaced(pen) {
            return Err(err("ranch.slots.spacing"));
        }
    }
    let mixed = fenced.iter().any(|(family, a)| {
        fenced.iter().any(|(other, b)| {
            family.diet() != other.diet()
                && gap(*a, *b) < family.diet_gap_cm().max(other.diet_gap_cm())
        })
    });
    if mixed {
        return Err(err("ranch.pens.diet"));
    }
    validate_workers(region)
}

/// The pen's enclosure footprint, which must be its own authoritative obstacle.
fn enclosure(region: &RegionDefinition, pen: &ExhibitPen) -> Option<Bounds> {
    let structure = region
        .structures()
        .iter()
        .find(|s| s.key() == pen.structure_key() && s.kind() == StructureKind::Enclosure)?;
    let footprint = structure.footprint()?;
    region.obstacles().contains(&footprint).then_some(footprint)
}

fn pen_shape_ok(pen: &ExhibitPen, footprint: Bounds) -> bool {
    let (min, max) = (footprint.min(), footprint.max());
    let side = (max.x_cm - min.x_cm).min(max.z_cm - min.z_cm);
    match (pen.purpose(), pen.family()) {
        (PenPurpose::Breeding, None) => pen.slots().is_empty(),
        (PenPurpose::Breeding, Some(_)) | (_, None) => false,
        // Working pens show working animals, so their family must already be open.
        (PenPurpose::Training | PenPurpose::Recovery, Some(family)) => {
            pen.status() == PenStatus::Open && side >= family.min_pen_side_cm()
        }
        (PenPurpose::Exhibit, Some(family)) => side >= family.min_pen_side_cm(),
    }
}

fn slot_ok(
    region: &RegionDefinition,
    footprint: Bounds,
    family: Option<ExhibitFamily>,
    slot: &ExhibitSlot,
) -> bool {
    let at = slot.position();
    let roam = slot.roam();
    let inspect = slot.inspection_point();
    let (sign, sign_yaw) = slot.sign();
    let titan_turn = family.and_then(ExhibitFamily::titan_turn_clearance_cm);
    let slot_inset = titan_turn.unwrap_or(SLOT_INSET_CM);
    let roam_inset = titan_turn.unwrap_or(ROAM_INSET_CM);
    let angles = [slot.yaw_deg(), sign_yaw]
        .iter()
        .all(|yaw| (-180..=180).contains(yaw));
    // The inspector sees the animal across its own fence and nothing else.
    let sight = region
        .obstacles()
        .iter()
        .filter(|obstacle| **obstacle != footprint)
        .all(|obstacle| !obstacle.intersects_segment(inspect, at));
    angles
        && sight
        && inset_contains(footprint, at, slot_inset)
        && roam.min().x_cm < roam.max().x_cm
        && roam.min().z_cm < roam.max().z_cm
        && roam.contains(at)
        && inset_contains(footprint, roam.min(), roam_inset)
        && inset_contains(footprint, roam.max(), roam_inset)
        && !footprint.contains(inspect)
        && region.is_walkable(inspect, 45)
        && region.is_safe_zone(inspect)
        && within(inspect, at, INSPECT_REACH_CM)
        && fence_distance(footprint, sign) <= SIGN_FENCE_CM
        && within(sign, inspect, SIGN_INSPECT_CM)
}

fn spaced(pen: &ExhibitPen) -> bool {
    let Some(family) = pen.family() else {
        return true;
    };
    let slots = pen.slots();
    slots.iter().enumerate().all(|(i, a)| {
        slots[i + 1..]
            .iter()
            .all(|b| !within(a.position(), b.position(), family.slot_spacing_cm() - 1))
    })
}

fn validate_workers(region: &RegionDefinition) -> Result<(), CatalogError> {
    let err = |field| invalid(Error::InvalidDefinition, region.key(), field);
    let Some(ranch) = region.ranch() else {
        return Ok(());
    };
    let mut ids = BTreeSet::new();
    for worker in ranch.workers() {
        let name = worker.name();
        if !valid_key(worker.key())
            || !ids.insert(worker.key())
            || name.trim().is_empty()
            || name.chars().count() > 40
            || name.chars().any(char::is_control)
            || !valid_key(worker.model())
            || worker.route().len() < 2
        {
            return Err(err("ranch.workers"));
        }
        let route = worker.route();
        for (i, stop) in route.iter().enumerate() {
            let next = route[(i + 1) % route.len()].position();
            if stop.seconds() > MAX_STOP_SECONDS
                || !region.is_safe_zone(stop.position())
                || !walkable_leg(region, stop.position(), next)
            {
                return Err(err("ranch.workers.route"));
            }
        }
    }
    Ok(())
}

/// Every sample of a straight leg leaves room for a worker's body.
fn walkable_leg(region: &RegionDefinition, from: Position, to: Position) -> bool {
    let dx = i64::from(to.x_cm) - i64::from(from.x_cm);
    let dz = i64::from(to.z_cm) - i64::from(from.z_cm);
    let steps = (dx.abs().max(dz.abs()) / i64::from(WORKER_STEP_CM)).max(1);
    (0..=steps).all(|i| {
        let at = Position::new(
            (i64::from(from.x_cm) + dx * i / steps) as i32,
            (i64::from(from.z_cm) + dz * i / steps) as i32,
        );
        region.is_walkable(at, WORKER_HALF_EXTENT_CM)
    })
}

fn inset_contains(area: Bounds, at: Position, inset: i32) -> bool {
    let (min, max) = (area.min(), area.max());
    (min.x_cm + inset..=max.x_cm - inset).contains(&at.x_cm)
        && (min.z_cm + inset..=max.z_cm - inset).contains(&at.z_cm)
}

/// Chebyshev gap between two rectangles; zero when they touch or overlap.
fn gap(a: Bounds, b: Bounds) -> i32 {
    let dx = (b.min().x_cm - a.max().x_cm).max(a.min().x_cm - b.max().x_cm);
    let dz = (b.min().z_cm - a.max().z_cm).max(a.min().z_cm - b.max().z_cm);
    dx.max(dz).max(0)
}

/// How far a point lies from the rectangle's outline, inside or out.
fn fence_distance(area: Bounds, at: Position) -> i32 {
    let (min, max) = (area.min(), area.max());
    if area.contains(at) {
        (at.x_cm - min.x_cm)
            .min(max.x_cm - at.x_cm)
            .min(at.z_cm - min.z_cm)
            .min(max.z_cm - at.z_cm)
    } else {
        let dx = (min.x_cm - at.x_cm).max(at.x_cm - max.x_cm).max(0);
        let dz = (min.z_cm - at.z_cm).max(at.z_cm - max.z_cm).max(0);
        dx.max(dz)
    }
}

/// Whether two points lie within `reach` of each other, in widened integers.
fn within(a: Position, b: Position, reach: i32) -> bool {
    let dx = i64::from(a.x_cm) - i64::from(b.x_cm);
    let dz = i64::from(a.z_cm) - i64::from(b.z_cm);
    dx * dx + dz * dz <= i64::from(reach) * i64::from(reach)
}
