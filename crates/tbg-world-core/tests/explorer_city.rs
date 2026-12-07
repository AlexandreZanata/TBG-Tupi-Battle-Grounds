//! Explorer City service access and the durable Revision 13 player placement envelope.

use std::collections::BTreeSet;
use tbg_world_core::{Position, content::Catalog, navigation::NavGrid};

#[test]
fn every_counter_can_be_reached_mounted_from_the_plaza() {
    let catalog = Catalog::shipped().unwrap();
    let city = catalog.region("capital").unwrap();
    // The terrain uses a 1.5 m on-center clearance to paint main roads. This
    // also covers the widest owned mount and its Evolution forms.
    let clearance = 150;
    for size in catalog
        .mount()
        .stable_mounts()
        .iter()
        .map(|m| m.footprint_half_extent_cm())
        .chain(
            catalog
                .mount()
                .evolution()
                .iter()
                .map(|s| s.footprint_half_extent_cm()),
        )
    {
        assert!(size <= clearance);
    }
    let grid = NavGrid::build(city, clearance);
    let plaza = city.default_spawn_position();
    // ADR-0050 adds the Frontier Tannery and the Fiber Workshop to the 16 counters; ADR-0051
    // adds the Grand Frontier Ranch; ADR-0056 adds Explorer's Outfitter and Ancestral Armoury.
    assert_eq!(city.settlement_services().len(), 21);
    for service in city.settlement_services() {
        let counter = city.settlement_place(service).unwrap().position();
        assert_eq!(
            city.settlement_at(counter).map(|s| s.id.as_str()),
            Some(service.id.as_str())
        );
        let route = grid.route(city, plaza, counter).expect("connected street");
        assert_eq!(route.last(), Some(&counter), "{} counter", service.id);
        assert!(city.is_safe_zone(counter) && city.is_walkable(counter, clearance));
    }
    assert!(city.settlement_at(Position::new(0, 0)).is_none());
    // The forest's only counter is the sawmill (ADR-0050).
    let forest: Vec<_> = catalog
        .region("outer-forest")
        .unwrap()
        .settlement_services()
        .iter()
        .map(|s| s.id.as_str())
        .collect();
    assert_eq!(forest, ["forest_sawmill"]);
}

#[test]
fn city_preserves_every_previously_legal_capital_save() {
    let catalog = Catalog::shipped().unwrap();
    let city = catalog.region("capital").unwrap();
    // All added solids lie strictly beyond the Revision 13 bounds. Even a
    // footprint flush with an old edge therefore remains valid during rebind.
    let old_solids = BTreeSet::from([
        (1220, 1200, 1780, 1540),
        (-1680, -1980, -820, -1240),
        (1160, -2080, 1940, -1520),
        (2450, -3050, 3100, -2400),
        (2400, 2250, 3000, 2900),
        (-3150, -3050, -2450, -2300),
        (-3500, 1060, -2220, 1140),
        (-1660, 1060, -580, 1140),
        (-660, 1060, -580, 1960),
        (-660, 2540, -580, 3500),
        (620, -540, 740, -420),
        (540, 490, 740, 630),
        (-2120, -1560, -1920, -1400),
        (3090, -615, 3210, -495),
        (3090, 495, 3210, 615),
        (2580, -690, 2780, -530),
    ]);
    let interior: BTreeSet<_> = city
        .obstacles()
        .iter()
        .filter_map(|o| {
            let (a, b) = (o.min(), o.max());
            (a.x_cm <= 3500 && a.z_cm <= 3500 && b.x_cm >= -3500 && b.z_cm >= -3500)
                .then_some((a.x_cm, a.z_cm, b.x_cm, b.z_cm))
        })
        .collect();
    assert_eq!(old_solids, interior);
    // ADR-0065 places irrigation water strictly outside the Revision 13 interior.
    assert!(city.water().iter().all(|w| {
        let (a, b) = (w.min(), w.max());
        !(a.x_cm <= 3500 && a.z_cm <= 3500 && b.x_cm >= -3500 && b.z_cm >= -3500)
    }));
    assert!(
        city.bounds().contains(Position::new(-3500, -3500))
            && city.bounds().contains(Position::new(3500, 3500))
    );
}
