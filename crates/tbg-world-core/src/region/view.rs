//! Committed AOI projection and entity view lookups for region subscribers.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::spatial::{Cell, ENTER_RADIUS_CM, EXIT_RADIUS_CM, cell_range, in_radius};
use crate::{EntityHandle, EntityView, Position, RegionId, Tick, WorldError};

use super::{MAX_ENTITIES_PER_REGION, RegionState};

impl RegionState {
    pub fn entity_view(&self, handle: EntityHandle) -> Result<EntityView<'_>, WorldError> {
        Ok(self.entity(handle)?.view(self.tick))
    }

    /// Effective action relationships supplied by the authoritative rules.
    pub fn effective_threats(&self, recipient: EntityHandle) -> &[EntityHandle] {
        self.threats.get(&recipient).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn set_effective_threats(
        &mut self,
        recipient: EntityHandle,
        threats: &[EntityHandle],
    ) -> Result<(), WorldError> {
        self.entity(recipient)?.character()?;
        if threats.len() > MAX_ENTITIES_PER_REGION {
            return Err(WorldError::ViewCapacity);
        }
        let unique = threats.iter().copied().collect::<BTreeSet<_>>();
        for &threat in &unique {
            self.entity(threat)?;
        }
        if unique.is_empty() {
            self.threats.remove(&recipient);
        } else {
            self.threats.insert(recipient, unique.into_iter().collect());
        }
        Ok(())
    }

    /// Produces the complete membership of one committed view.
    /// The caller supplies previous membership for this epoch and trusted mandatory relevance.
    pub fn project_view(
        &self,
        recipient: EntityHandle,
        previous: &[EntityHandle],
        required: &[EntityHandle],
    ) -> Result<Vec<EntityView<'_>>, WorldError> {
        self.project_view_with(
            &mut ViewCandidates::default(),
            recipient,
            previous,
            required,
        )
    }

    /// `project_view`, reading each cell range's candidates from `candidates`, which every
    /// view of the same pass shares.
    pub fn project_view_with(
        &self,
        candidates: &mut ViewCandidates,
        recipient: EntityHandle,
        previous: &[EntityHandle],
        required: &[EntityHandle],
    ) -> Result<Vec<EntityView<'_>>, WorldError> {
        let visible = self.project_handles_with(candidates, recipient, previous, required)?;
        let mut rows = Vec::with_capacity(visible.len());
        for handle in visible {
            rows.push(self.visible_entity_view(handle)?);
        }
        Ok(rows)
    }

    /// Produces the handle-ordered membership of one committed view (including any active
    /// encounter corpse) using shared AOI candidates so callers can materialize each entity's
    /// wire row once per tick across every overlapping viewer (C006).
    pub fn project_handles_with(
        &self,
        candidates: &mut ViewCandidates,
        recipient: EntityHandle,
        previous: &[EntityHandle],
        required: &[EntityHandle],
    ) -> Result<Vec<EntityHandle>, WorldError> {
        if previous.len() > MAX_ENTITIES_PER_REGION || required.len() > MAX_ENTITIES_PER_REGION {
            return Err(WorldError::ViewCapacity);
        }
        let entity = self.entity(recipient)?;
        entity.character()?;
        let center = entity.pose.position;
        let retained = in_handle_order(previous);
        let range = cell_range(center, EXIT_RADIUS_CM);
        let nearby = candidates
            .ranges
            .entry((self.id, self.tick, range))
            .or_insert_with(|| self.candidates_within(range))
            .as_ref()
            .map_err(|error| *error)?;
        let mut visible = members(nearby, &retained, center, required.len() + 3);
        let threat = self.creature_threat(recipient);
        admit(
            &mut visible,
            std::iter::once(&recipient)
                .chain(required)
                .chain(threat.iter()),
        );
        if visible.len() > MAX_ENTITIES_PER_REGION {
            return Err(WorldError::ViewCapacity);
        }
        self.admit_corpse_handle(&mut visible, center, &retained);
        Ok(visible)
    }

    /// Resolves any handle returned by `project_handles_with`, including the active encounter
    /// corpse while it lingers.
    pub fn visible_entity_view(&self, handle: EntityHandle) -> Result<EntityView<'_>, WorldError> {
        match self.entity(handle) {
            Ok(entity) => Ok(entity.view(self.tick)),
            Err(error) => {
                if let Some((corpse, until)) = &self.encounter_corpse
                    && self.tick < *until
                    && corpse.handle == handle
                {
                    return Ok(corpse.view(self.tick));
                }
                Err(error)
            }
        }
    }

    /// Adds a lingering encounter corpse handle inside the view's radius, in handle order.
    fn admit_corpse_handle(
        &self,
        visible: &mut Vec<EntityHandle>,
        center: Position,
        retained: &[EntityHandle],
    ) {
        let Some((corpse, until)) = &self.encounter_corpse else {
            return;
        };
        if self.tick >= *until || visible.len() >= MAX_ENTITIES_PER_REGION {
            return;
        }
        let radius = if retained.binary_search(&corpse.handle).is_ok() {
            EXIT_RADIUS_CM
        } else {
            ENTER_RADIUS_CM
        };
        if in_radius(center, corpse.pose.position, radius) {
            let index = visible.partition_point(|&handle| handle < corpse.handle);
            visible.insert(index, corpse.handle);
        }
    }

    /// Every occupant of a cell range with its position, in handle order. A stale occupant
    /// fails the range, as it fails each view that scans it.
    fn candidates_within(
        &self,
        range: (Cell, Cell),
    ) -> Result<Vec<(EntityHandle, Position)>, WorldError> {
        let mut nearby = self
            .spatial
            .within(range)
            .map(|handle| Ok((handle, self.entity(handle)?.pose.position)))
            .collect::<Result<Vec<_>, WorldError>>()?;
        nearby.sort_unstable_by_key(|(handle, _)| *handle);
        nearby.dedup_by_key(|(handle, _)| *handle);
        Ok(nearby)
    }
}

/// C006 AOI candidates of each cell range a projection pass reads, built on first use and
/// shared by every view over the same range. Keep one per pass: it holds positions, not
/// borrows, so a region may change between views, and a pass that changes one starts a new set.
#[derive(Default)]
pub struct ViewCandidates {
    ranges:
        BTreeMap<(RegionId, Tick, (Cell, Cell)), Result<Vec<(EntityHandle, Position)>, WorldError>>,
}

/// Views publish their membership in handle order; only a caller's unsorted list is sorted.
fn in_handle_order(previous: &[EntityHandle]) -> Cow<'_, [EntityHandle]> {
    if previous.is_sorted() {
        Cow::Borrowed(previous)
    } else {
        let mut handles = previous.to_vec();
        handles.sort_unstable();
        Cow::Owned(handles)
    }
}

/// C006 hysteresis over handle-ordered candidates: a retained entity stays until the exit
/// radius, a new one enters at the enter radius. Both lists ascend by handle, so one merge
/// walk answers membership and the result comes out sorted.
fn members(
    nearby: &[(EntityHandle, Position)],
    retained: &[EntityHandle],
    center: Position,
    spare: usize,
) -> Vec<EntityHandle> {
    let mut visible = Vec::with_capacity(nearby.len() + spare);
    let mut kept = retained.iter().peekable();
    for &(handle, position) in nearby {
        while kept.next_if(|&&earlier| earlier < handle).is_some() {}
        let radius = if kept.peek() == Some(&&handle) {
            EXIT_RADIUS_CM
        } else {
            ENTER_RADIUS_CM
        };
        if in_radius(center, position, radius) {
            visible.push(handle);
        }
    }
    visible
}

/// Adds each handle the sorted list lacks, keeping it sorted and without duplicates.
fn admit<'a>(visible: &mut Vec<EntityHandle>, handles: impl Iterator<Item = &'a EntityHandle>) {
    for &handle in handles {
        if let Err(index) = visible.binary_search(&handle) {
            visible.insert(index, handle);
        }
    }
}

#[cfg(test)]
mod tests {
    //! C006: the vector projection, alone or sharing one candidate set per pass, keeps the
    //! tree-set projection's membership, order and rows.

    use std::collections::BTreeSet;

    use crate::spatial::{ENTER_RADIUS_CM, EXIT_RADIUS_CM, in_radius};
    use crate::{
        CharacterId, CharacterRevision, ClientSeq, Direction, EntityHandle, EntityView, Position,
        RegionActivation, RegionId, RegionRunId, RegionState, WorldError, WorldId, WorldState,
        content::Catalog,
    };

    use super::MAX_ENTITIES_PER_REGION;

    /// The projection as it was before the vector rewrite, kept verbatim as the reference.
    fn reference<'a>(
        region: &'a RegionState,
        recipient: EntityHandle,
        previous: &[EntityHandle],
        required: &[EntityHandle],
    ) -> Result<Vec<EntityView<'a>>, WorldError> {
        let entity = region.entity(recipient)?;
        entity.character()?;
        let center = entity.pose.position;
        let retained: BTreeSet<_> = previous.iter().copied().collect();
        let mut visible = BTreeSet::from([recipient]);
        for handle in region.spatial.candidates(center) {
            let radius = if retained.contains(&handle) {
                EXIT_RADIUS_CM
            } else {
                ENTER_RADIUS_CM
            };
            if in_radius(center, region.entity(handle)?.pose.position, radius) {
                visible.insert(handle);
            }
        }
        visible.extend(required.iter().copied());
        if let Some(threat) = region.creature_threat(recipient) {
            visible.insert(threat);
        }
        if visible.len() > MAX_ENTITIES_PER_REGION {
            return Err(WorldError::ViewCapacity);
        }
        visible
            .into_iter()
            .map(|handle| region.entity_view(handle))
            .collect()
    }

    fn world(catalog: &Catalog) -> WorldState {
        let activations: Vec<_> = catalog
            .ordered_regions()
            .iter()
            .map(|definition| {
                let region = catalog.region_id(definition.key()).unwrap();
                RegionActivation {
                    region,
                    catalog_key: definition.key(),
                    run: RegionRunId::new(u128::from(region.get())).unwrap(),
                }
            })
            .collect();
        WorldState::with_regions(WorldId::FIRST, catalog, &activations, 7).unwrap()
    }

    #[test]
    fn c006_vector_projection_matches_the_tree_set_projection() {
        let catalog = Catalog::shipped().unwrap();
        let capital = RegionId::FIRST;
        let definition = catalog.region("capital").unwrap();
        let mut world = world(&catalog);
        let mut seed = 0x2545_F491_4F6C_DD1D_u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut leases = Vec::new();
        let mut ordinal = 1;
        while leases.len() < 64 {
            let place = Position::new(
                (next() % 14_000) as i32 - 7_000,
                (next() % 14_000) as i32 - 7_000,
            );
            if !definition.is_walkable(place, 100) {
                continue;
            }
            let Ok(actor) = world.spawn_character(
                capital,
                CharacterId::new(ordinal).unwrap(),
                CharacterRevision::FIRST,
                place,
            ) else {
                continue;
            };
            ordinal += 1;
            leases.push(world.attach_control(actor).unwrap());
        }
        let mut previous = vec![Vec::new(); leases.len()];
        let mut compared = 0;
        for tick in 1..=40_u64 {
            for (i, lease) in leases.iter().enumerate() {
                let x = (next() % 3) as i8 - 1;
                let z = (next() % 3) as i8 - 1;
                if let Some(direction) = Direction::new(x, z) {
                    let _ = world.enqueue_movement(
                        *lease,
                        ClientSeq::new(tick * 100 + i as u64).unwrap(),
                        direction,
                    );
                }
            }
            let due = world
                .region(capital)
                .unwrap()
                .tick()
                .checked_next()
                .unwrap();
            world.step(capital, due).unwrap();
            let region = world.region(capital).unwrap();
            let mut shared = super::ViewCandidates::default();
            let everyone: Vec<_> = leases.iter().map(|lease| lease.entity()).collect();
            for (i, lease) in leases.iter().enumerate() {
                let recipient = lease.entity();
                let mut unsorted: Vec<EntityHandle> = previous[i].clone();
                unsorted.reverse();
                let required = [everyone[(i + 7) % everyone.len()]];
                for (retained, required) in [
                    (&previous[i][..], &[][..]),
                    (&unsorted[..], &[][..]),
                    (&previous[i][..], &required[..]),
                ] {
                    let expected = reference(region, recipient, retained, required);
                    let actual = region.project_view(recipient, retained, required);
                    assert_eq!(actual, expected, "tick {tick}, recipient {i}");
                    let pass = region.project_view_with(&mut shared, recipient, retained, required);
                    assert_eq!(pass, expected, "tick {tick}, recipient {i}, shared pass");
                    compared += 1;
                }
                previous[i] = region
                    .project_view(recipient, &previous[i], &[])
                    .unwrap()
                    .iter()
                    .map(|view| view.handle)
                    .collect();
            }
        }
        assert_eq!(compared, 40 * 64 * 3);
    }
}
