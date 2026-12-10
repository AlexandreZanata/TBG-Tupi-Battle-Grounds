//! ADR-0069 Frontier Fauna Library contract tests (`C007`, `C014`, `C015`):
//! - A species ships only once every form has a published model in `assets/registry.json`;
//!   until then it is held: no definition, species row, territory, genetics or body anywhere.
//! - Released forms append after the bandits, the ADR-0071 Creature Lab expansion forms
//!   and the ADR-0073 ranch titan coats in their fixed order.
//! - Each species lives in its planned biome with its planned temperament, steps and alpha cadence.
//! - Roadside herds graze 18-30 m beside the worn-trail routes; predators keep 35 m or more away
//!   with an aggro radius of at most 11 m. Routes are planned the way the client wears its trails.

use std::collections::BTreeSet;

use tbg_world_core::{
    Position,
    content::{
        CREATURE_EXPANSION_ORDER, Catalog, ContentId, DefinitionKind, RANCH_TITAN_COATS,
        RegionDefinition, Temperament,
    },
    navigation::NavGrid,
};

/// (region, territory, resident, role). The role decides the route-distance rule.
const PLACEMENTS: [(&str, &str, &str, Role); 12] = [
    (
        "sand-desert",
        "sand-dune-flats",
        "protoceratops",
        Role::Roadside,
    ),
    (
        "sand-desert",
        "sand-oviraptor-nests",
        "oviraptor",
        Role::Nest,
    ),
    (
        "frozen-desert",
        "frozen-mammoth-steppe",
        "woolly-mammoth",
        Role::Roadside,
    ),
    (
        "frozen-desert",
        "frozen-frost-moraine",
        "woolly-rhino",
        Role::Predator,
    ),
    (
        "frozen-desert",
        "frozen-wolf-hollow",
        "dire-wolf",
        Role::Predator,
    ),
    (
        "scorched-lands",
        "scorched-basalt-ledges",
        "megalania",
        Role::Predator,
    ),
    (
        "bandit-city",
        "bandit-outskirt-rocks",
        "megalania",
        Role::Predator,
    ),
    (
        "trail-forest-1",
        "tf1-roadside-meadow",
        "gasparinisaura",
        Role::Roadside,
    ),
    (
        "trail-forest-2",
        "tf2-roadside-browse",
        "mussaurus",
        Role::Roadside,
    ),
    (
        "trail-forest-3",
        "tf3-roadside-scrub",
        "stegouros",
        Role::Roadside,
    ),
    (
        "trail-forest-4",
        "tf4-roadside-ferns",
        "secernosaurus",
        Role::Roadside,
    ),
    (
        "trail-forest-5",
        "tf5-roadside-grove",
        "megatherium",
        Role::Roadside,
    ),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Roadside,
    Nest,
    Predator,
}

/// Release units in ordinal order: each content form and the model asset that presents it.
const UNITS: [(&str, &[(&str, &str)]); 6] = [
    ("protoceratops", &[("protoceratops", "protoceratops")]),
    ("oviraptor", &[("oviraptor", "oviraptor")]),
    (
        "woolly-mammoth",
        &[
            ("woolly-mammoth", "woolly_mammoth"),
            ("woolly-mammoth-alpha", "woolly_mammoth_alpha"),
        ],
    ),
    ("woolly-rhino", &[("woolly-rhino", "woolly_rhino")]),
    ("dire-wolf", &[("dire-wolf", "dire_wolf")]),
    ("megalania", &[("megalania", "megalania")]),
];

/// Units whose every form has a published model bound to its content id.
fn released() -> BTreeSet<&'static str> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/registry.json");
    let text = std::fs::read_to_string(path).expect("asset registry");
    let registry: serde_json::Value = serde_json::from_str(&text).expect("registry JSON");
    let assets = registry["assets"].as_object().expect("registry assets");
    let presents = |key: &str, asset: &str| {
        assets
            .get(asset)
            .and_then(|entry| entry["definitions"].as_array())
            .is_some_and(|definitions| {
                definitions
                    .iter()
                    .any(|d| d["kind"] == "creature" && d["id"] == key)
            })
    };
    UNITS
        .iter()
        .filter(|(_, forms)| forms.iter().all(|(key, asset)| presents(key, asset)))
        .map(|(unit, _)| *unit)
        .collect()
}

/// Worn-trail routes as the client plans them: default spawn to every passage trigger.
fn routes(region: &RegionDefinition) -> Vec<Vec<Position>> {
    let grid = NavGrid::build(region, 150);
    let start = region.default_spawn_position();
    region
        .passages()
        .iter()
        .filter_map(|passage| {
            let b = passage.trigger();
            let goal = Position::new(
                (b.min().x_cm + b.max().x_cm) / 2,
                (b.min().z_cm + b.max().z_cm) / 2,
            );
            grid.route(region, start, goal)
        })
        .map(|legs| std::iter::once(start).chain(legs).collect())
        .collect()
}

fn segment_cm(p: Position, a: Position, b: Position) -> f64 {
    let (px, pz) = (f64::from(p.x_cm), f64::from(p.z_cm));
    let (ax, az, bx, bz) = (
        f64::from(a.x_cm),
        f64::from(a.z_cm),
        f64::from(b.x_cm),
        f64::from(b.z_cm),
    );
    let (dx, dz) = (bx - ax, bz - az);
    let len = dx * dx + dz * dz;
    let t = if len == 0.0 {
        0.0
    } else {
        (((px - ax) * dx + (pz - az) * dz) / len).clamp(0.0, 1.0)
    };
    ((px - ax - t * dx).powi(2) + (pz - az - t * dz).powi(2)).sqrt()
}

fn route_distance_cm(p: Position, routes: &[Vec<Position>]) -> f64 {
    routes
        .iter()
        .flat_map(|route| route.windows(2).map(move |w| segment_cm(p, w[0], w[1])))
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn adr0069_c007_released_forms_append_after_the_expansion_and_held_forms_ship_nowhere() {
    let catalog = Catalog::shipped().expect("shipped catalog");
    let genetics = catalog.genetics().expect("genetics");
    let physics = catalog.physics().expect("physics");
    let released = released();
    // ADR-0071 took the ordinals after the bandits before any of these forms had shipped.
    let expansion = CREATURE_EXPANSION_ORDER
        .iter()
        .filter(|key| {
            catalog
                .content_ref(ContentId {
                    kind: DefinitionKind::Creature,
                    key,
                })
                .is_some()
        })
        .count();
    let titan_coats = RANCH_TITAN_COATS
        .iter()
        .filter(|key| catalog.mount().stable_mount(key).is_some())
        .count();
    let mut ordinal = 53 + u16::try_from(expansion + titan_coats).unwrap();
    for (unit, forms) in UNITS {
        for (key, _) in forms {
            let id = ContentId {
                kind: DefinitionKind::Creature,
                key,
            };
            if released.contains(unit) {
                assert_eq!(catalog.content_ref(id), Some(ordinal), "{key}");
                ordinal += 1;
                continue;
            }
            assert_eq!(catalog.content_ref(id), None, "{key} is held");
            assert!(catalog.species(key).is_none(), "{key} is held");
            assert!(genetics.wildlife(key).is_none(), "{key} is held");
            assert!(physics.profile(key).is_none(), "{key} is held");
            for region in catalog.regions() {
                assert!(
                    region
                        .territories()
                        .iter()
                        .all(|t| t.residents().iter().all(|r| r.species_key() != *key)),
                    "{key} is held but has a territory in {}",
                    region.key()
                );
            }
        }
    }
    assert_eq!(catalog.public_definition_count(), ordinal - 1);
}

#[test]
fn adr0069_c014_released_species_live_in_their_biomes_with_planned_behaviour() {
    let catalog = Catalog::shipped().expect("shipped catalog");
    let genetics = catalog.genetics().expect("genetics");
    let physics = catalog.physics().expect("physics");
    let released = released();
    // (key, region, temperament, walk, run)
    for (key, region, temperament, walk, run) in [
        (
            "protoceratops",
            "sand-desert",
            Temperament::Defensive,
            5,
            13,
        ),
        ("oviraptor", "sand-desert", Temperament::Defensive, 7, 19),
        (
            "woolly-mammoth",
            "frozen-desert",
            Temperament::Defensive,
            6,
            14,
        ),
        (
            "woolly-rhino",
            "frozen-desert",
            Temperament::Territorial,
            6,
            16,
        ),
        (
            "dire-wolf",
            "frozen-desert",
            Temperament::Territorial,
            9,
            25,
        ),
        (
            "megalania",
            "scorched-lands",
            Temperament::Territorial,
            5,
            15,
        ),
        ("megalania", "bandit-city", Temperament::Territorial, 5, 15),
    ]
    .into_iter()
    .filter(|(key, ..)| released.contains(*key))
    {
        let sp = catalog
            .region(region)
            .and_then(|r| r.species().iter().find(|s| s.key() == key))
            .unwrap_or_else(|| panic!("{key} lives in {region}"));
        assert_eq!(sp.temperament(), temperament, "{key}");
        assert_eq!((sp.step_cm(), sp.run_step_cm()), (walk, run), "{key}");
        assert!(sp.bandit().is_none(), "{key}");
        assert!(genetics.wildlife(key).is_some(), "{key} genetics");
        assert!(physics.profile(key).is_some(), "{key} body");
    }
    if !released.contains("woolly-mammoth") {
        return;
    }
    let mammoth = catalog.species("woolly-mammoth").expect("mammoth").1;
    let alpha = mammoth.elite().expect("the steppe herd has a bull");
    assert_eq!(alpha.key(), "woolly-mammoth-alpha");
    assert_eq!(alpha.temperament(), Temperament::Territorial);
    assert!(alpha.footprint_half_extent_cm() >= mammoth.footprint_half_extent_cm());
    assert!(alpha.max_hp() > mammoth.max_hp());
    // Nine regular spawns, then the alpha: every tenth spawn of the herd.
    assert_eq!(mammoth.elite_every_spawns(), 9);
    assert!(genetics.wildlife("woolly-mammoth-alpha").is_some());
    assert!(physics.profile("woolly-mammoth-alpha").is_some());
}

#[test]
fn adr0069_c015_herds_graze_beside_routes_and_predators_keep_away() {
    let catalog = Catalog::shipped().expect("shipped catalog");
    let genetics = catalog.genetics().expect("genetics");
    let released = released();
    for (region_key, territory_key, resident, role) in PLACEMENTS {
        let region = catalog.region(region_key).expect("region");
        let held = UNITS.iter().any(|(unit, _)| *unit == resident) && !released.contains(resident);
        if held {
            assert!(
                region
                    .territories()
                    .iter()
                    .all(|t| t.key() != territory_key)
                    && region.map_places().iter().all(|p| p.id != territory_key),
                "{territory_key} belongs to a held species"
            );
            continue;
        }
        let territory = region
            .territories()
            .iter()
            .find(|t| t.key() == territory_key)
            .unwrap_or_else(|| panic!("{territory_key}"));
        assert_eq!(territory.residents().len(), 1, "{territory_key}");
        assert_eq!(territory.residents()[0].species_key(), resident);
        assert!(
            region.map_places().iter().any(|p| p.id == territory_key),
            "{territory_key} is on the map"
        );
        assert!(
            genetics.levels(territory_key, resident).is_some(),
            "{territory_key} levels"
        );
        let sp = region
            .species()
            .iter()
            .find(|s| s.key() == resident)
            .expect("resident species");
        let aggro = std::iter::once(sp)
            .chain(sp.elite())
            .map(|form| form.tuning().aggro_cm)
            .max()
            .unwrap_or(0);
        let home = region
            .spawn_pad_position(territory.home_pad_key())
            .expect("home pad");
        let distance = route_distance_cm(home, &routes(region));
        let habitat = f64::from(territory.habitat_half_extent_cm());
        match role {
            Role::Roadside => {
                assert!(
                    (1800.0..=3000.0).contains(&distance),
                    "{territory_key} is {distance:.0} cm from the route"
                );
                assert_ne!(sp.temperament(), Temperament::Territorial, "{resident}");
                // An alpha that may lead the herd never reaches the road from its habitat.
                assert!(
                    distance >= habitat + f64::from(aggro) + 300.0,
                    "{territory_key} alpha reaches the route"
                );
            }
            Role::Nest => assert_eq!(aggro, 0, "{resident} never aggroes"),
            Role::Predator => {
                assert!(
                    distance >= 3500.0,
                    "{territory_key} is {distance:.0} cm from the route"
                );
                assert!(aggro <= 1100, "{resident} aggro {aggro}");
            }
        }
    }
}

#[test]
fn adr0069_trail_herds_match_each_trail_level_band() {
    let catalog = Catalog::shipped().expect("shipped catalog");
    let genetics = catalog.genetics().expect("genetics");
    let mut previous = 0;
    for (region_key, territory_key, resident, _) in PLACEMENTS
        .iter()
        .filter(|(region, ..)| region.starts_with("trail-forest-"))
    {
        let region = catalog.region(region_key).expect("trail");
        let (low, high) = genetics
            .levels(territory_key, resident)
            .and_then(|levels| levels.bounds())
            .expect("trail herd levels");
        assert!(
            low > previous,
            "{territory_key} levels rise along the trail"
        );
        previous = low;
        // The herd sits inside the band of the trail's other residents.
        let others: Vec<(u16, u16)> = region
            .territories()
            .iter()
            .filter(|t| t.key() != *territory_key)
            .flat_map(|t| {
                t.residents()
                    .iter()
                    .filter_map(|r| genetics.levels(t.key(), r.species_key()))
                    .filter_map(|levels| levels.bounds())
            })
            .collect();
        let floor = others.iter().map(|b| b.0).min().expect("trail residents");
        let ceiling = others.iter().map(|b| b.1).max().expect("trail residents");
        assert!(
            floor <= low && high <= ceiling + 1,
            "{territory_key} {low}-{high} outside {floor}-{ceiling}"
        );
    }
}
