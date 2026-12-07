//! Signed region cell indexing for complete area-of-interest candidates.

use std::collections::{BTreeMap, BTreeSet};

use crate::{EntityHandle, Position};

pub const CELL_SIDE_CM: i32 = 3_200;
pub const ENTER_RADIUS_CM: i32 = 4_800;
pub const EXIT_RADIUS_CM: i32 = 5_600;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Cell {
    pub x: i32,
    pub z: i32,
}

impl Cell {
    pub const fn at(position: Position) -> Self {
        Self {
            x: position.x_cm.div_euclid(CELL_SIDE_CM),
            z: position.z_cm.div_euclid(CELL_SIDE_CM),
        }
    }
}

#[derive(Default)]
pub(crate) struct SpatialIndex {
    cells: BTreeMap<Cell, BTreeSet<EntityHandle>>,
}

impl SpatialIndex {
    pub(crate) fn insert(&mut self, entity: EntityHandle, position: Position) {
        self.cells
            .entry(Cell::at(position))
            .or_default()
            .insert(entity);
    }

    pub(crate) fn remove(&mut self, entity: EntityHandle, position: Position) {
        let cell = Cell::at(position);
        if let Some(handles) = self.cells.get_mut(&cell) {
            handles.remove(&entity);
            if handles.is_empty() {
                self.cells.remove(&cell);
            }
        }
    }

    pub(crate) fn update(&mut self, entity: EntityHandle, from: Position, to: Position) {
        if Cell::at(from) != Cell::at(to) {
            self.remove(entity, from);
            self.insert(entity, to);
        }
    }

    pub(crate) fn occupants(&self, cell: Cell) -> impl Iterator<Item = EntityHandle> + '_ {
        self.cells.get(&cell).into_iter().flatten().copied()
    }

    #[cfg(test)]
    pub(crate) fn candidates(&self, center: Position) -> impl Iterator<Item = EntityHandle> + '_ {
        self.nearby(center, EXIT_RADIUS_CM)
    }

    /// Bounded spatial broad-phase within `radius_cm` (used by Space Blocking collision).
    pub(crate) fn nearby(
        &self,
        center: Position,
        radius_cm: i32,
    ) -> impl Iterator<Item = EntityHandle> + '_ {
        self.within(cell_range(center, radius_cm))
    }

    /// Occupants of every cell in an inclusive range, cell by cell (x, then z).
    pub(crate) fn within(
        &self,
        (min, max): (Cell, Cell),
    ) -> impl Iterator<Item = EntityHandle> + '_ {
        (min.x..=max.x)
            .flat_map(move |x| (min.z..=max.z).flat_map(move |z| self.occupants(Cell { x, z })))
    }
}

/// The inclusive cell range a square of `radius_cm` around `center` touches.
pub(crate) fn cell_range(center: Position, radius_cm: i32) -> (Cell, Cell) {
    let min = Cell::at(Position::new(
        center.x_cm.saturating_sub(radius_cm),
        center.z_cm.saturating_sub(radius_cm),
    ));
    let max = Cell::at(Position::new(
        center.x_cm.saturating_add(radius_cm),
        center.z_cm.saturating_add(radius_cm),
    ));
    (min, max)
}

pub(crate) fn in_radius(center: Position, target: Position, radius_cm: i32) -> bool {
    let dx = i128::from(center.x_cm) - i128::from(target.x_cm);
    let dz = i128::from(center.z_cm) - i128::from(target.z_cm);
    dx * dx + dz * dz <= i128::from(radius_cm) * i128::from(radius_cm)
}
