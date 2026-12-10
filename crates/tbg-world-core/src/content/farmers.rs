//! Bounded settlement roles, walking routes and two-sided material offers.
use super::{CatalogError, CatalogErrorClass, RegionDefinition, validate::invalid};
use crate::Position;
use serde::Deserialize;

pub const FARMER_IDS: [&str; 3] = ["farmer-grower", "farmer-storekeeper", "farmer-carter"];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FarmerDefinition {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub gender: Option<super::NpcGender>,
    #[serde(default)]
    pub age_band: Option<super::NpcAgeBand>,
    #[serde(default)]
    pub temperament: Option<String>,
    #[serde(default)]
    pub voice_profile_id: Option<String>,
    pub path: [[i32; 2]; 2],
    pub work_ticks: u16,
    /// Material ordinal and quantity credited to the player.
    pub give: [u8; 2],
    /// Material ordinal and quantity debited from the player.
    pub take: [u8; 2],
}
impl FarmerDefinition {
    pub fn point(&self, i: usize) -> Position {
        let [x, z] = self.path[i];
        Position::new(x, z)
    }
}
pub(super) fn validate(region: &RegionDefinition) -> Result<(), CatalogError> {
    let invalid_role = || {
        invalid(
            CatalogErrorClass::InvalidDefinition,
            region.key(),
            "farmers",
        )
    };
    if !region.farmers().is_empty() && (region.key() != "capital" || region.farmers().len() != 3) {
        return Err(invalid_role());
    }
    for (f, id) in region.farmers().iter().zip(FARMER_IDS) {
        let [a, b] = f.path;
        if f.id != id
            || f.name.is_empty()
            || f.name.len() > 32
            || !super::npc_voice::valid(
                f.gender,
                f.age_band,
                f.temperament.as_deref(),
                f.voice_profile_id.as_deref(),
            )
            || !(50..=500).contains(&f.work_ticks)
            || f.give[0] >= 3
            || f.take[0] >= 3
            || f.give[0] == f.take[0]
            || !(1..=12).contains(&f.give[1])
            || !(1..=12).contains(&f.take[1])
            || a == b
            || a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])) > 800
        {
            return Err(invalid_role());
        }
        // Stepping every centimetre also validates the footprint on the whole route.
        let dx = b[0] - a[0];
        let dz = b[1] - a[1];
        let length = dx.abs().max(dz.abs());
        for i in 0..=length {
            let p = Position::new(a[0] + i * dx / length, a[1] + i * dz / length);
            if !region.is_walkable(p, 25) || !region.is_safe_zone(p) {
                return Err(invalid_role());
            }
        }
    }
    Ok(())
}
