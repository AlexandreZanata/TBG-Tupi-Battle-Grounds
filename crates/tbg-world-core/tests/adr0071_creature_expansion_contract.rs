//! ADR-0071 Creature Lab expansion contract tests (`C007`, `C014`, `C015`):
//! - A species ships only once its model is published in `assets/registry.json`; until then it
//!   is held: no definition, species row, territory, genetics or body anywhere.
//! - Released forms append after the bandits from ordinal 53 in `CREATURE_EXPANSION_ORDER`.
//! - Each species lives in its planned region with its planned temperament and steps. Passive
//!   species never strike, only territorial species charge, and none uses a planted contact.
//! - Herds keep 18 m or more from the worn-trail routes. Predators keep 35 m or more away; in
//!   the two older hunting grounds their habitat plus aggro plus 3 m stays off the route
//!   instead. No predator aggroes beyond 11 m and no habitat overlaps another one.

use std::collections::BTreeSet;

use Temperament::{Defensive, Passive, Territorial};
use tbg_world_core::{
    Position,
    content::{
        CREATURE_EXPANSION_ORDER, CREATURE_EXPANSION_REVISION, Catalog, ContentId, DefinitionKind,
        RegionDefinition, SpeciesDefinition, Temperament,
    },
    navigation::NavGrid,
};

/// (form, region, territory, temperament, walk cm, run cm) in ordinal order. The model asset id
/// is the form id with underscores.
const SPECIES: [(&str, &str, &str, Temperament, i32, i32); 30] = [
    (
        "protypotherium",
        "trail-forest-1",
        "tf1-burrow-flats",
        Passive,
        5,
        14,
    ),
    (
        "ubirajara",
        "trail-forest-1",
        "tf1-ribbon-thicket",
        Passive,
        6,
        17,
    ),
    (
        "chilesaurus",
        "trail-forest-1",
        "tf1-fern-hollow",
        Passive,
        8,
        17,
    ),
    (
        "noasaurus",
        "trail-forest-1",
        "tf1-claw-scrub",
        Territorial,
        7,
        18,
    ),
    (
        "talenkauen",
        "trail-forest-2",
        "tf2-talenkauen-glade",
        Defensive,
        8,
        18,
    ),
    (
        "protocyon",
        "trail-forest-2",
        "tf2-pack-run",
        Territorial,
        9,
        26,
    ),
    (
        "borhyaena",
        "trail-forest-2",
        "tf2-bone-hollow",
        Territorial,
        7,
        19,
    ),
    (
        "hippidion",
        "trail-forest-3",
        "tf3-horse-plain",
        Passive,
        9,
        26,
    ),
    (
        "macrauchenia",
        "trail-forest-3",
        "tf3-longneck-browse",
        Passive,
        9,
        20,
    ),
    (
        "unenlagia",
        "trail-forest-3",
        "tf3-halfbird-rise",
        Territorial,
        8,
        21,
    ),
    (
        "thylacosmilus",
        "trail-forest-3",
        "tf3-sabre-thicket",
        Territorial,
        8,
        22,
    ),
    (
        "dinodontosaurus",
        "trail-forest-4",
        "tf4-tusk-wallow",
        Defensive,
        5,
        11,
    ),
    (
        "herrerasaurus",
        "trail-forest-4",
        "tf4-dawn-hunters",
        Territorial,
        9,
        20,
    ),
    (
        "pampaphoneus",
        "trail-forest-4",
        "tf4-pampa-lair",
        Territorial,
        7,
        17,
    ),
    (
        "prestosuchus",
        "trail-forest-4",
        "tf4-ruler-ridge",
        Territorial,
        8,
        20,
    ),
    (
        "saltasaurus",
        "trail-forest-5",
        "tf5-armored-grove",
        Defensive,
        7,
        13,
    ),
    (
        "skorpiovenator",
        "trail-forest-5",
        "tf5-scorpion-gully",
        Territorial,
        10,
        24,
    ),
    (
        "glyptodon",
        "sand-desert",
        "sand-shell-flats",
        Passive,
        4,
        8,
    ),
    (
        "doedicurus",
        "sand-desert",
        "sand-mace-hollow",
        Defensive,
        4,
        8,
    ),
    (
        "tupandactylus",
        "river-basin",
        "river-crest-bank",
        Passive,
        8,
        16,
    ),
    (
        "stupendemys",
        "river-basin",
        "river-giant-shallows",
        Passive,
        3,
        5,
    ),
    (
        "prionosuchus",
        "river-basin",
        "river-sawsnout-reach",
        Territorial,
        5,
        11,
    ),
    (
        "purussaurus",
        "river-basin",
        "river-caiman-deep",
        Territorial,
        6,
        13,
    ),
    (
        "brachytrachelopan",
        "ancient-highlands",
        "highland-low-browse",
        Passive,
        7,
        13,
    ),
    (
        "amargasaurus",
        "ancient-highlands",
        "highland-spine-vale",
        Defensive,
        7,
        13,
    ),
    (
        "maip",
        "ancient-highlands",
        "highland-shadow-ridge",
        Territorial,
        11,
        26,
    ),
    (
        "arctotherium",
        "frozen-desert",
        "frozen-bear-ledge",
        Territorial,
        8,
        20,
    ),
    (
        "notiomastodon",
        "scorched-lands",
        "scorched-mastodon-wash",
        Defensive,
        7,
        14,
    ),
    (
        "smilodon-populator",
        "scorched-lands",
        "scorched-sabre-rocks",
        Territorial,
        9,
        24,
    ),
    (
        "giganotosaurus",
        "scorched-lands",
        "scorched-giant-reach",
        Territorial,
        11,
        25,
    ),
];

/// Regions whose roads already passed 20 m from predators before ADR-0071.
const HUNTING_GROUNDS: [&str; 2] = ["river-basin", "ancient-highlands"];

/// Forms whose model is published and bound to its content id.
fn released() -> BTreeSet<&'static str> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/registry.json");
    let text = std::fs::read_to_string(path).expect("asset registry");
    let registry: serde_json::Value = serde_json::from_str(&text).expect("registry JSON");
    let assets = registry["assets"].as_object().expect("registry assets");
    SPECIES
        .iter()
        .filter(|(key, ..)| {
            assets
                .get(&key.replace('-', "_"))
                .and_then(|entry| entry["definitions"].as_array())
                .is_some_and(|definitions| {
                    definitions
                        .iter()
                        .any(|d| d["kind"] == "creature" && d["id"] == *key)
                })
        })
        .map(|(key, ..)| *key)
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

/// How far a form moves from its habitat edge: its footprint, or its body when it plants a
/// colossal contact.
fn movement_extent_cm(species: &SpeciesDefinition) -> i32 {
    std::iter::once(species)
        .chain(species.elite())
        .map(|form| {
            let planted = form.attack().is_some_and(|attack| attack.contact.is_some());
            let body = if planted {
                form.body_half_length_cm()
            } else {
                0
            };
            form.footprint_half_extent_cm().max(body)
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn adr0071_c007_released_forms_take_fixed_ordinals_and_held_forms_ship_nowhere() {
    let catalog = Catalog::shipped().expect("shipped catalog");
    let genetics = catalog.genetics().expect("genetics");
    let physics = catalog.physics().expect("physics");
    let released = released();
    assert_eq!(
        SPECIES.map(|(key, ..)| key),
        CREATURE_EXPANSION_ORDER,
        "the public order is the planned order"
    );
    let mut ordinal = 53;
    for (key, ..) in SPECIES {
        let id = ContentId {
            kind: DefinitionKind::Creature,
            key,
        };
        if released.contains(key) {
            assert_eq!(catalog.content_ref(id), Some(ordinal), "{key}");
            assert_eq!(catalog.definition_id(ordinal), Some(id), "{key}");
            ordinal += 1;
            continue;
        }
        assert_eq!(catalog.content_ref(id), None, "{key} is held");
        assert!(catalog.species(key).is_none(), "{key} is held");
        assert!(genetics.wildlife(key).is_none(), "{key} is held");
        assert!(physics.profile(key).is_none(), "{key} is held");
    }
    assert!(catalog.public_definition_count() >= ordinal - 1);
    if !released.is_empty() {
        assert!(catalog.revision() >= CREATURE_EXPANSION_REVISION);
    }
}

#[test]
fn adr0071_c014_released_species_live_in_their_regions_with_planned_behaviour() {
    let catalog = Catalog::shipped().expect("shipped catalog");
    let genetics = catalog.genetics().expect("genetics");
    let physics = catalog.physics().expect("physics");
    let released = released();
    for (key, region, _, temperament, walk, run) in SPECIES
        .into_iter()
        .filter(|(key, ..)| released.contains(*key))
    {
        let (home, sp) = catalog
            .species(key)
            .unwrap_or_else(|| panic!("{key} ships"));
        assert_eq!(home.key(), region, "{key} lives in one region");
        assert_eq!(sp.temperament(), temperament, "{key}");
        assert_eq!((sp.step_cm(), sp.run_step_cm()), (walk, run), "{key}");
        assert!(sp.bandit().is_none() && sp.elite().is_none(), "{key}");
        assert!(genetics.wildlife(key).is_some(), "{key} genetics");
        assert!(physics.profile(key).is_some(), "{key} body");
        // The models carry no planted-contact clips: every strike is a plain reach attack.
        assert!(
            sp.attack().is_none_or(|attack| attack.contact.is_none()),
            "{key} never plants a colossal contact"
        );
        match temperament {
            Temperament::Passive => {
                assert!(sp.attack().is_none() && sp.charge().is_none(), "{key}");
            }
            Temperament::Defensive => {
                assert!(sp.attack().is_some() && sp.charge().is_none(), "{key}");
            }
            Temperament::Territorial => assert!(sp.attack().is_some(), "{key}"),
        }
    }
}

#[test]
fn adr0071_c015_habitats_keep_their_distance_from_routes_and_from_each_other() {
    let catalog = Catalog::shipped().expect("shipped catalog");
    let genetics = catalog.genetics().expect("genetics");
    let released = released();
    for (key, region_key, territory_key, ..) in SPECIES {
        let region = catalog.region(region_key).expect("region");
        if !released.contains(key) {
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
        assert_eq!(territory.residents()[0].species_key(), key);
        assert!(
            region.map_places().iter().any(|p| p.id == territory_key),
            "{territory_key} is on the map"
        );
        assert!(
            genetics.levels(territory_key, key).is_some(),
            "{territory_key} levels"
        );
        let sp = region
            .species()
            .iter()
            .find(|s| s.key() == key)
            .expect("resident species");
        let home = region
            .spawn_pad_position(territory.home_pad_key())
            .expect("home pad");
        let habitat = territory.habitat_half_extent_cm();
        let aggro = sp.tuning().aggro_cm;
        let distance = route_distance_cm(home, &routes(region));
        let minimum = if sp.temperament() != Temperament::Territorial {
            1800
        } else if HUNTING_GROUNDS.contains(&region_key) {
            (habitat + aggro + 300).max(1800)
        } else {
            3500
        };
        assert!(
            distance >= f64::from(minimum),
            "{territory_key} is {distance:.0} cm from the route, under {minimum}"
        );
        assert!(aggro <= 1100, "{key} aggro {aggro}");
        // Its movement area meets no other habitat of the region.
        let reach = habitat + movement_extent_cm(sp);
        for other in region
            .territories()
            .iter()
            .filter(|t| t.key() != territory_key)
        {
            let extent = other
                .residents()
                .iter()
                .filter_map(|r| region.species().iter().find(|s| s.key() == r.species_key()))
                .map(movement_extent_cm)
                .max()
                .unwrap_or(0);
            let at = region
                .spawn_pad_position(other.home_pad_key())
                .expect("other home pad");
            let gap = (home.x_cm - at.x_cm).abs().max((home.z_cm - at.z_cm).abs());
            assert!(
                gap > reach + other.habitat_half_extent_cm() + extent,
                "{territory_key} overlaps {}",
                other.key()
            );
        }
    }
}
