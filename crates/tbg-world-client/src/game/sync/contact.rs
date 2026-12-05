//! Local prediction of simple body contacts (ADR-0044).
//!
//! The server resolves every living body's contact with one deterministic solver. The
//! client runs that same solver on each predicted step against the bodies of the last
//! snapshot, held where they were seen, and keeps only its own result: walking into a
//! heavy body slides along it and walking into a light one shares the correction, as
//! the authority will decide, so reconciliation has little left to correct. Other
//! explorers' positions stay authoritative; nothing here is sent or shown for them.

use tbg_world_core::{
    MovePose, Position,
    contact::{BodyPhysics, ContactBody, ContactSolver, SolverTuning},
    content::{BodyPhysicsProfile, Catalog, ContactMode, DefinitionKind, RegionDefinition},
};
use tbg_world_protocol::{EntityLife, EntityRow};

use super::types::{ACTION_DISMOUNTING, ACTION_MOUNTING, decode_facing};

/// Only bodies this close can meet the local character during one replay.
const NEAR_CM: i64 = 1_200;

#[derive(Default)]
pub(super) struct ContactField {
    tuning: Option<SolverTuning>,
    /// The local body's shape and physics; its poses are filled in per step.
    local: Option<ContactBody>,
    others: Vec<ContactBody>,
    bodies: Vec<ContactBody>,
    solver: ContactSolver,
}

impl ContactField {
    /// Take the bodies of a full snapshot; legacy catalogs predict no contacts.
    pub(super) fn rebuild(
        &mut self,
        catalog: &Catalog,
        rows: &[EntityRow],
        local_id: u64,
        local_extent_cm: i32,
    ) {
        self.local = None;
        self.others.clear();
        let Some(physics) = catalog
            .physics()
            .filter(|physics| physics.contact().mode == ContactMode::Dynamic)
        else {
            self.tuning = None;
            return;
        };
        self.tuning = Some(physics.contact().solver());
        let rider_kg = physics
            .profile(catalog.mount().rider().key())
            .map_or(0, |rider| rider.mass_kg);
        let parked = physics.contact().parked_mobility_permille;
        let Some(local) = rows.iter().find(|row| row.entity_id == local_id) else {
            return;
        };
        let near = |row: &EntityRow| {
            let dx = i64::from(row.x_cm) - i64::from(local.x_cm);
            let dz = i64::from(row.z_cm) - i64::from(local.z_cm);
            dx * dx + dz * dz <= NEAR_CM * NEAR_CM
        };
        self.local = body(catalog, local, rider_kg, parked, local_extent_cm);
        self.others.extend(
            rows.iter()
                .filter(|row| row.entity_id != local_id && row.life != EntityLife::Defeated)
                .filter(|row| near(row))
                .filter_map(|row| {
                    let extent = super::super::catalog::footprint(catalog, row.content_ref)?;
                    body(catalog, row, rider_kg, parked, extent)
                }),
        );
    }

    /// Resolve one predicted step `from` → `proposed` against the held bodies.
    pub(super) fn step(
        &mut self,
        geometry: &RegionDefinition,
        from: MovePose,
        proposed: MovePose,
    ) -> MovePose {
        let (Some(tuning), Some(local)) = (self.tuning, self.local) else {
            return proposed;
        };
        if self.others.is_empty() {
            return proposed;
        }
        let ghost = |at: Position| geometry.in_anti_blocking_zone(at);
        self.bodies.clear();
        self.bodies.push(ContactBody {
            start: from.position,
            start_facing: from.facing,
            proposed: proposed.position,
            facing: proposed.facing,
            ghost: ghost(from.position) || ghost(proposed.position),
            ..local
        });
        self.bodies
            .extend(self.others.iter().map(|other| ContactBody {
                ghost: other.ghost && ghost(other.start),
                ..*other
            }));
        let resolved = self.solver.solve(&self.bodies, tuning, |a, b, extent| {
            geometry.sweep_axis(a, b, extent)
        });
        resolved.first().map_or(proposed, |own| MovePose {
            position: own.position,
            facing: own.facing,
        })
    }
}

/// One snapshot row as a contact body, as the authority builds it (ADR-0044).
fn body(
    catalog: &Catalog,
    row: &EntityRow,
    rider_kg: u32,
    parked_permille: u16,
    extent_cm: i32,
) -> Option<ContactBody> {
    let id = catalog.definition_id(row.content_ref)?;
    let profile: BodyPhysicsProfile = catalog.physics()?.profile(id.key)?;
    let ridden = id.kind == DefinitionKind::Mount && row.rider.is_some();
    let mut physics = BodyPhysics {
        mass_kg: profile
            .mass_kg
            .saturating_add(if ridden { rider_kg } else { 0 }),
        mobility_permille: profile.mobility_permille,
        resistance_permille: profile.resistance_permille,
        friction_permille: profile.friction_permille,
        max_push_cm_per_tick: profile.max_push_cm_per_tick,
    };
    if id.kind == DefinitionKind::Mount && row.rider.is_none() {
        physics.mobility_permille =
            (u32::from(physics.mobility_permille) * u32::from(parked_permille) / 1_000) as u16;
    }
    if matches!(row.action, ACTION_MOUNTING | ACTION_DISMOUNTING) {
        physics.mobility_permille = 0;
    }
    let at = Position::new(row.x_cm, row.z_cm);
    let facing = decode_facing(row.facing)?;
    Some(ContactBody {
        start: at,
        start_facing: facing,
        proposed: at,
        facing,
        shape: profile.body,
        extent_cm,
        physics,
        // Marks an explorer (never a parked mount); `step` ghosts it only inside an
        // anti-blocking zone, as the authority does.
        ghost: id.kind == DefinitionKind::Rider || ridden,
    })
}
