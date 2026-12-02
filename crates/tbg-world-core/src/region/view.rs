//! Committed AOI projection and entity view lookups for region subscribers.

use std::collections::BTreeSet;

use crate::spatial::{ENTER_RADIUS_CM, EXIT_RADIUS_CM, in_radius};
use crate::{EntityHandle, EntityView, WorldError};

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
        if previous.len() > MAX_ENTITIES_PER_REGION || required.len() > MAX_ENTITIES_PER_REGION {
            return Err(WorldError::ViewCapacity);
        }
        let entity = self.entity(recipient)?;
        entity.character()?;
        let center = entity.pose.position;
        let retained: BTreeSet<_> = previous.iter().copied().collect();
        let mut visible = BTreeSet::from([recipient]);
        for handle in self.spatial.candidates(center) {
            let radius = if retained.contains(&handle) {
                EXIT_RADIUS_CM
            } else {
                ENTER_RADIUS_CM
            };
            if in_radius(center, self.entity(handle)?.pose.position, radius) {
                visible.insert(handle);
            }
        }
        visible.extend(required.iter().copied());
        if let Some(threat) = self.creature_threat(recipient) {
            visible.insert(threat);
        }
        if visible.len() > MAX_ENTITIES_PER_REGION {
            return Err(WorldError::ViewCapacity);
        }
        let mut rows: Vec<_> = visible
            .into_iter()
            .map(|handle| self.entity_view(handle))
            .collect::<Result<_, _>>()?;
        if let Some((corpse, until)) = &self.encounter_corpse
            && self.tick < *until
            && rows.len() < MAX_ENTITIES_PER_REGION
        {
            let radius = if retained.contains(&corpse.handle) {
                EXIT_RADIUS_CM
            } else {
                ENTER_RADIUS_CM
            };
            if in_radius(center, corpse.pose.position, radius) {
                let index = rows.partition_point(|row| row.handle < corpse.handle);
                rows.insert(index, corpse.view(self.tick));
            }
        }
        Ok(rows)
    }
}
