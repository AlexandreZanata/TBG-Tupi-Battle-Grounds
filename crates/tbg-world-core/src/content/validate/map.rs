//! Validate safe-zone geometry and bounded localized labels before exposing a region.

use super::super::{CatalogError, CatalogErrorClass as Error, definition::RegionSource, valid_key};
use super::invalid;
use std::collections::BTreeSet;

pub(super) fn validate(region: &RegionSource) -> Result<(), CatalogError> {
    if [&region.pt_br, &region.en_us]
        .into_iter()
        .flatten()
        .any(|s| s.trim().is_empty() || s.chars().count() > 56 || s.chars().any(char::is_control))
    {
        return Err(invalid(
            Error::InvalidDefinition,
            &region.id,
            "region.label",
        ));
    }
    for zone in &region.safe_zones {
        if !zone.is_ordered() || !region.bounds.wide().contains(zone.wide()) {
            return Err(invalid(Error::InvalidGeometry, &region.id, "safe_zones"));
        }
    }
    for zone in &region.arrival_sanctuaries {
        if !zone.is_ordered() || !region.bounds.wide().contains(zone.wide()) {
            return Err(invalid(
                Error::InvalidGeometry,
                &region.id,
                "arrival_sanctuaries",
            ));
        }
    }
    for zone in &region.red_zones {
        if !zone.is_ordered() || !region.bounds.wide().contains(zone.wide()) {
            return Err(invalid(Error::InvalidGeometry, &region.id, "red_zones"));
        }
        // Anti-camping invariant (ADR-0057): red zones never overlap portal triggers.
        if region
            .passages
            .iter()
            .any(|p| p.trigger().wide().intersects(zone.wide()))
        {
            return Err(invalid(Error::InvalidGeometry, &region.id, "red_zones"));
        }
    }
    let mut keys = BTreeSet::new();
    for place in &region.map_places {
        if !valid_key(&place.id) || !valid_key(&place.icon) {
            return Err(invalid(Error::InvalidKey, &region.id, "map_places.id"));
        }
        if !keys.insert(&place.id) {
            return Err(invalid(
                Error::DuplicateDefinition,
                &region.id,
                "map_places.id",
            ));
        }
        if !region.bounds.contains(place.position()) || place.radius_cm == 0 {
            return Err(invalid(
                Error::InvalidGeometry,
                &region.id,
                "map_places.position",
            ));
        }
        if [&place.pt_br, &place.en_us].into_iter().any(|s| {
            s.trim().is_empty() || s.chars().count() > 56 || s.chars().any(char::is_control)
        }) {
            return Err(invalid(
                Error::InvalidDefinition,
                &region.id,
                "map_places.label",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Position;
    const CAPITAL: &str = include_str!("../../../../../content/regions/capital.json");
    const OUTER_FOREST: &str = include_str!("../../../../../content/regions/outer-forest.json");
    #[test]
    fn d1_safe_bounds_are_inclusive_and_reject_an_outside_edge() {
        let capital: RegionSource = serde_json::from_str(CAPITAL).unwrap();
        let region = super::super::region::validate_region(capital, 40).unwrap();
        // ADR-0057: Explorer City is 100% Green including the eastern gate corridor.
        assert!(region.is_safe_zone(Position::new(2250, 0)));
        assert!(region.is_safe_zone(Position::new(3200, 0)));
        assert_eq!(
            region.risk_tier(Position::new(3200, 0)),
            crate::RiskTier::Green
        );
        assert!(
            region
                .arrival_positions()
                .into_iter()
                .all(|position| region.is_safe_zone(position))
        );
        let forest: RegionSource = serde_json::from_str(OUTER_FOREST).unwrap();
        let forest_region = super::super::region::validate_region(forest, 40).unwrap();
        assert!(forest_region.is_safe_zone(Position::new(-2700, 2000)));
        assert!(!forest_region.is_safe_zone(Position::new(-2699, 2000)));
        assert_eq!(
            forest_region.risk_tier(Position::new(1200, -2400)),
            crate::RiskTier::Yellow
        );
        let mut json: serde_json::Value = serde_json::from_str(CAPITAL).unwrap();
        json["safe_zones"][0]["max_z_cm"] = serde_json::json!(region.bounds().max().z_cm + 1);
        let outside: RegionSource = serde_json::from_value(json).unwrap();
        assert_eq!(validate(&outside).unwrap_err().field, "safe_zones");
    }
}
