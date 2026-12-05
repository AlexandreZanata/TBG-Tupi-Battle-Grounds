//! Grand Frontier Ranch (ADR-0051): the district extends Explorer City without moving it, every
//! exhibit is inspected from the safe promenade, and only families with mount support are shown.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tbg_world_core::Position;
use tbg_world_core::content::{
    Catalog, CatalogError, Diet, ExhibitFamily, ExhibitState, PenPurpose, PenStatus,
    SHIPPED_DEFINITIONS, SHIPPED_MANIFEST,
};
use tbg_world_core::navigation::NavGrid;

const CAPITAL: &str = "regions/capital.json";

/// Loads the shipped catalog with one edit to the capital definition.
fn load_changed_capital(edit: impl FnOnce(&mut Value)) -> Result<Catalog, CatalogError> {
    let original = SHIPPED_DEFINITIONS
        .iter()
        .find(|file| file.path == CAPITAL)
        .unwrap();
    let mut definition: Value = serde_json::from_slice(original.bytes).unwrap();
    edit(&mut definition);
    let bytes = serde_json::to_vec(&definition).unwrap();
    let mut files = SHIPPED_DEFINITIONS.to_vec();
    files.iter_mut().find(|f| f.path == CAPITAL).unwrap().bytes = &bytes;
    let mut manifest: Value = serde_json::from_slice(SHIPPED_MANIFEST).unwrap();
    let entry = manifest["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["path"] == CAPITAL)
        .unwrap();
    entry["sha256"] = json!(format!("{:x}", Sha256::digest(&bytes)));
    Catalog::load(&serde_json::to_vec(&manifest).unwrap(), &files)
}

fn pen<'a>(capital: &'a mut Value, id: &str) -> &'a mut Value {
    capital["ranch"]["pens"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|pen| pen["id"] == id)
        .unwrap()
}

#[test]
fn ranch_a1_only_families_with_mount_support_are_on_show() {
    let catalog = Catalog::shipped().unwrap();
    let ranch = catalog.region("capital").unwrap().ranch().expect("ranch");
    let stable: Vec<_> = catalog
        .mount()
        .stable_mounts()
        .iter()
        .map(|m| m.key().to_owned())
        .collect();
    let supported = |family: ExhibitFamily| {
        family
            .stable_prefix()
            .is_none_or(|prefix| stable.iter().any(|key| key.starts_with(prefix)))
    };
    let (mut shown, mut prepared) = (BTreeSet::new(), BTreeSet::new());
    for pen in ranch.pens() {
        match (pen.purpose(), pen.status(), pen.family()) {
            (PenPurpose::Exhibit, PenStatus::Open, Some(family)) => {
                assert!(supported(family), "{family:?} has no mount support");
                assert!(!pen.slots().is_empty());
                shown.insert(family);
            }
            (PenPurpose::Exhibit, PenStatus::Prepared, Some(family)) => {
                assert!(!supported(family), "{family:?} should open its pen");
                prepared.insert(family);
            }
            (PenPurpose::Breeding, PenStatus::Prepared, None) => assert!(pen.slots().is_empty()),
            (PenPurpose::Training | PenPurpose::Recovery, PenStatus::Open, Some(family)) => {
                assert!(supported(family));
            }
            other => panic!("unexpected pen {}: {other:?}", pen.key()),
        }
        // Before the commercial stage nothing is ever available or sold.
        let state = ExhibitState::before_commerce(pen.status());
        assert!(!matches!(
            state,
            ExhibitState::Available | ExhibitState::Sold
        ));
    }
    use ExhibitFamily::*;
    assert_eq!(shown, BTreeSet::from([Raptor, Carnotaurus, Ankylosaurus]));
    assert_eq!(prepared, BTreeSet::from([Parasaurolophus, Triceratops]));

    // A wild family cannot be turned into stock by opening its pen.
    let opened = load_changed_capital(|c| pen(c, "pen-parasaurolophus")["status"] = json!("open"));
    assert_eq!(opened.unwrap_err().field, "ranch.pens.family");
}

#[test]
fn ranch_a2_predators_and_herbivores_never_share_a_fence() {
    let catalog = Catalog::shipped().unwrap();
    let city = catalog.region("capital").unwrap();
    let ranch = city.ranch().unwrap();
    let diets: BTreeSet<_> = ranch
        .pens()
        .iter()
        .filter_map(|p| p.family())
        .map(|f| f.diet() == Diet::Predator)
        .collect();
    assert_eq!(diets.len(), 2, "both diets are housed");
    // Making the carnotaurus pen a herbivore pen puts it beside the raptors.
    let mixed =
        load_changed_capital(|c| pen(c, "pen-carnotaurus")["family"] = json!("ankylosaurus"));
    assert_eq!(mixed.unwrap_err().field, "ranch.pens.diet");
}

#[test]
fn ranch_a4_every_exhibit_is_inspected_on_foot_from_the_city() {
    let catalog = Catalog::shipped().unwrap();
    let city = catalog.region("capital").unwrap();
    let ranch = city.ranch().unwrap();
    let grid = NavGrid::build(city, 45);
    let plaza = city.default_spawn_position();
    let slots: Vec<_> = ranch.pens().iter().flat_map(|p| p.slots()).collect();
    assert_eq!(slots.len(), 13);
    for slot in slots {
        let inspect = slot.inspection_point();
        let route = grid.route(city, plaza, inspect).expect("promenade");
        assert_eq!(route.last(), Some(&inspect), "{}", slot.key());
        assert!(city.is_safe_zone(inspect));
        // The animal stands behind its pen's authoritative wall, out of anyone's reach.
        assert!(!city.is_walkable(slot.position(), 1), "{}", slot.key());
    }
    // The merchant counter is the ranch's own settlement service.
    let service = city
        .settlement_services()
        .iter()
        .find(|s| s.id == ranch.service_key())
        .unwrap();
    let counter = city.settlement_place(service).unwrap().position();
    assert!(grid.route(city, plaza, counter).is_some());
}

#[test]
fn district_leaves_every_passage_and_arrival_reachable() {
    let catalog = Catalog::shipped().unwrap();
    let city = catalog.region("capital").unwrap();
    let grid = NavGrid::build(city, 150);
    let plaza = city.default_spawn_position();
    assert!(city.bounds().contains(Position::new(0, -9000)));
    for passage in city.passages() {
        let (min, max) = (passage.trigger().min(), passage.trigger().max());
        let centre = Position::new((min.x_cm + max.x_cm) / 2, (min.z_cm + max.z_cm) / 2);
        assert!(
            grid.route(city, plaza, centre).is_some(),
            "passage at {centre:?}"
        );
    }
}
