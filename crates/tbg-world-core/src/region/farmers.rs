//! Advance the three authored farm workers and authorize nearby service interactions.
use super::RegionState;
use crate::content::FarmerDefinition;
use crate::{
    ControlLease, EntityAction, Facing, MoveProfile, Position, Tick, WorldError, entity::EntityKind,
};

impl RegionState {
    pub(crate) fn configure_farmers(&mut self) -> Result<(), WorldError> {
        let roles = self.definition.farmers().to_vec();
        for (i, role) in roles.iter().enumerate() {
            let handle = self.spawn(
                EntityKind::Farmer(i as u8),
                role.point(0),
                &role.id,
                MoveProfile::new(5, 25).ok_or(WorldError::InvalidContent)?,
                1,
            )?;
            self.farmers.push(handle);
        }
        Ok(())
    }

    pub(super) fn advance_farmers(&mut self, tick: Tick) {
        for (index, &handle) in self.farmers.iter().enumerate() {
            let f = &self.definition.farmers()[index];
            let a = f.point(0);
            let b = f.point(1);
            let dx = b.x_cm - a.x_cm;
            let dz = b.z_cm - a.z_cm;
            let travel = (dx.abs().max(dz.abs()) as u64).div_ceil(5);
            let work = u64::from(f.work_ticks);
            let half = work + travel;
            let phase = (tick.get() % (2 * half) + 35 * index as u64) % (2 * half);
            let outward = phase < half;
            let during = phase % half;
            let offset = during.saturating_sub(work);
            let distance = if outward { offset } else { travel - offset };
            let next = Position::new(
                a.x_cm + dx * distance as i32 / travel as i32,
                a.z_cm + dz * distance as i32 / travel as i32,
            );
            let Some(e) = self.entities.get_mut(&handle.id) else {
                continue;
            };
            let from = e.pose.position;
            if let Some(face) = Facing::from_displacement(
                i64::from(next.x_cm - from.x_cm),
                i64::from(next.z_cm - from.z_cm),
            ) {
                e.pose.facing = face;
            }
            e.pose.position = next;
            e.action = if during < work {
                EntityAction::Working
            } else {
                EntityAction::None
            };
            e.action_until = tick.checked_next().unwrap_or(tick);
            self.spatial.update(handle, from, next);
        }
    }

    pub fn farmer_in_reach(&self, lease: ControlLease, farmer: u8) -> Option<&FarmerDefinition> {
        let actor = self.entity(lease.entity()).ok()?;
        let character = actor.character().ok()?;
        character.verify(lease).ok()?;
        if character.passage_fenced || actor.vitals.hp == 0 {
            return None;
        }
        if !self.definition.settlement_services().is_empty()
            && !self
                .definition
                .settlement_services()
                .iter()
                .any(|s| s.id == "resource_farm" && s.offers("farmer"))
        {
            return None;
        }
        let idx = usize::from(farmer.checked_sub(1)?);
        let worker = self.entity(*self.farmers.get(idx)?).ok()?;
        if !matches!(worker.kind,EntityKind::Farmer(n) if usize::from(n)==idx) {
            return None;
        }
        let p = actor.pose.position;
        let q = worker.pose.position;
        let x = i64::from(p.x_cm) - i64::from(q.x_cm);
        let z = i64::from(p.z_cm) - i64::from(q.z_cm);
        (x * x + z * z <= 350 * 350 && self.definition.clear_attack_line(p, q))
            .then(|| &self.definition.farmers()[idx])
    }
}
