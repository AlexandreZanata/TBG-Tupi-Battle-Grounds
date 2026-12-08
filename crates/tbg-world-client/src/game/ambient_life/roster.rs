//! Declarative ambient fauna roster (ENV11–ENV13, Seamless Frontier stage 2): who lives where,
//! in what numbers, and how each kind moves and sounds. The forest species live in themed
//! micro-habitats; the far-biome species (Gobekko, Dicrostonyx, Argentavis) live around rock
//! outcrops and on open ground of the desert, frozen and scorched regions.

use tbg_world_core::content::RegionBiome::{self, *};

use super::species::{Ground, Group, Perch, Species};
use crate::game::world_layout::Theme::*;

const FOREST: &[RegionBiome] = &[Frontier];
/// Oasis life: the Sand Desert pond also hosts frogs and dragonflies.
const FOREST_AND_OASIS: &[RegionBiome] = &[Frontier, SandDesert];
const DRY_ROCK: &[RegionBiome] = &[SandDesert, Scorched];
const FROZEN: &[RegionBiome] = &[FrozenDesert];
/// Loop radius range of the small forest birds.
const SMALL_LOOP_M: (f32, f32) = (8.0, 20.0);

pub(in crate::game::ambient_life) const SPECIES: &[Species] = &[
    Species {
        id: "fauna_confuciusornis_a",
        group: Group::Bird,
        sound: "ambient-confuciusornis",
        biomes: FOREST,
        themes: &[GiantFernGrove, ConiferVale, FanTreeGrove, DinosaurClearing],
        ground: None,
        water: false,
        roams: true,
        size: (2, 4),
        speed: 6.0,
        flee_m: 9.0,
        perch: Perch::Crown,
        hops: false,
        altitude: (7.0, 12.0),
        circle_m: SMALL_LOOP_M,
        soars: false,
        calls: &["call", "chirp"],
    },
    Species {
        id: "fauna_ichthyornis_a",
        group: Group::Bird,
        sound: "ambient-ichthyornis",
        biomes: FOREST,
        themes: &[PrimordialMarsh],
        ground: None,
        water: true,
        roams: false,
        size: (2, 4),
        speed: 7.5,
        flee_m: 10.0,
        perch: Perch::Ground,
        hops: false,
        altitude: (4.0, 8.0),
        circle_m: SMALL_LOOP_M,
        soars: false,
        calls: &["call", "chirp"],
    },
    Species {
        id: "fauna_eoenantiornis_a",
        group: Group::Bird,
        sound: "ambient-eoenantiornis",
        biomes: FOREST,
        themes: &[DenseCorridor, FanTreeGrove, DinosaurClearing, FossilSlope],
        ground: None,
        water: false,
        roams: false,
        size: (3, 5),
        speed: 5.0,
        flee_m: 7.0,
        perch: Perch::Ground,
        hops: true,
        altitude: (3.5, 7.0),
        circle_m: SMALL_LOOP_M,
        soars: false,
        calls: &["chirp", "call"],
    },
    Species {
        id: "fauna_eomaia_a",
        group: Group::Ground,
        sound: "ambient-mammaliaform",
        biomes: FOREST,
        themes: &[GiantFernGrove, DenseCorridor, DinosaurClearing],
        ground: None,
        water: false,
        roams: false,
        size: (1, 2),
        speed: 0.9,
        flee_m: 5.0,
        perch: Perch::Ground,
        hops: false,
        altitude: (0.0, 0.0),
        circle_m: SMALL_LOOP_M,
        soars: false,
        calls: &["squeak", "rustle"],
    },
    Species {
        id: "fauna_yabeinosaurus_a",
        group: Group::Ground,
        sound: "ambient-lizard",
        biomes: FOREST,
        themes: &[FossilSlope, DinosaurClearing, ConiferVale],
        ground: None,
        water: false,
        roams: false,
        size: (1, 1),
        speed: 1.2,
        flee_m: 5.5,
        perch: Perch::Ground,
        hops: false,
        altitude: (0.0, 0.0),
        circle_m: SMALL_LOOP_M,
        soars: false,
        calls: &["rustle"],
    },
    Species {
        id: "fauna_callobatrachus_a",
        group: Group::Ground,
        sound: "ambient-frog",
        biomes: FOREST_AND_OASIS,
        themes: &[PrimordialMarsh],
        ground: None,
        water: true,
        roams: false,
        size: (1, 2),
        speed: 0.8,
        flee_m: 3.5,
        perch: Perch::Ground,
        hops: true,
        altitude: (0.0, 0.0),
        circle_m: SMALL_LOOP_M,
        soars: false,
        calls: &["croak"],
    },
    Species {
        id: "fauna_sinaeschnidia_a",
        group: Group::Insect,
        sound: "ambient-dragonfly",
        biomes: FOREST_AND_OASIS,
        themes: &[PrimordialMarsh, DinosaurClearing, GiantFernGrove],
        ground: None,
        water: true,
        roams: false,
        size: (1, 3),
        speed: 4.5,
        flee_m: 2.5,
        perch: Perch::Ground,
        hops: false,
        altitude: (0.6, 1.8),
        circle_m: SMALL_LOOP_M,
        soars: false,
        calls: &["buzz"],
    },
    // Seamless Frontier far-biome animals. Walk speeds match the published walk clips (the run
    // clip is 2.8 times faster, the flight speed of `ground.rs`), so planted feet do not slide.
    Species {
        id: "fauna_gobekko_a",
        group: Group::Ground,
        sound: "ambient-gobekko",
        biomes: DRY_ROCK,
        themes: &[],
        ground: Some(Ground::Rocks),
        water: false,
        roams: false,
        size: (1, 2),
        speed: 0.25,
        flee_m: 3.0,
        perch: Perch::Ground,
        hops: false,
        altitude: (0.0, 0.0),
        circle_m: SMALL_LOOP_M,
        soars: false,
        calls: &["chirp", "rustle"],
    },
    Species {
        id: "fauna_dicrostonyx_a",
        group: Group::Ground,
        sound: "ambient-dicrostonyx",
        biomes: FROZEN,
        themes: &[],
        ground: Some(Ground::Open),
        water: false,
        roams: false,
        size: (2, 4),
        speed: 0.18,
        flee_m: 4.0,
        perch: Perch::Ground,
        hops: false,
        altitude: (0.0, 0.0),
        circle_m: SMALL_LOOP_M,
        soars: false,
        calls: &["squeak", "rustle"],
    },
    Species {
        id: "fauna_argentavis_a",
        group: Group::Bird,
        sound: "ambient-argentavis",
        biomes: DRY_ROCK,
        themes: &[],
        ground: Some(Ground::Open),
        water: false,
        roams: false,
        size: (1, 1),
        speed: 10.0,
        flee_m: 16.0,
        perch: Perch::Ground,
        hops: false,
        altitude: (25.0, 45.0),
        circle_m: (28.0, 40.0),
        soars: true,
        calls: &["call"],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(id: &str) -> &'static Species {
        SPECIES.iter().find(|kind| kind.id == id).expect(id)
    }

    #[test]
    fn far_biome_animals_live_only_in_their_biomes() {
        let gecko = kind("fauna_gobekko_a");
        assert_eq!(gecko.biomes, [SandDesert, Scorched]);
        assert_eq!(gecko.ground, Some(Ground::Rocks));
        assert!((gecko.flee_m - 3.0).abs() < 1e-6);
        let lemming = kind("fauna_dicrostonyx_a");
        assert_eq!(lemming.biomes, [FrozenDesert]);
        assert_eq!(lemming.ground, Some(Ground::Open));
        assert!((lemming.flee_m - 4.0).abs() < 1e-6);
        assert!(lemming.size.0 >= 2, "lemmings come in small groups");
        for kind in [gecko, lemming] {
            assert_eq!(kind.group, Group::Ground);
            assert!(kind.themes.is_empty() && !kind.water && !kind.biomes.contains(&Frontier));
        }
    }

    #[test]
    fn argentavis_soars_high_and_slow_and_lands_on_open_ground() {
        let teratorn = kind("fauna_argentavis_a");
        assert_eq!(teratorn.group, Group::Bird);
        assert_eq!(teratorn.biomes, [SandDesert, Scorched]);
        assert_eq!(teratorn.altitude, (25.0, 45.0));
        assert!(teratorn.soars && teratorn.perch == Perch::Ground);
        assert!(
            teratorn.circle_m.0 >= 25.0,
            "wide circles for a 6 m wingspan"
        );
        // About 20 s per circle: slow, not a darting songbird.
        let lap_s = std::f32::consts::TAU * teratorn.circle_m.0 / teratorn.speed;
        assert!((15.0..30.0).contains(&lap_s), "{lap_s}");
    }

    #[test]
    fn the_forest_species_keep_their_habitats_and_flight() {
        for kind in SPECIES.iter().filter(|kind| kind.ground.is_none()) {
            assert!(kind.biomes.contains(&Frontier), "{}", kind.id);
            assert!(!kind.themes.is_empty(), "{}", kind.id);
            assert!(!kind.soars && kind.circle_m == SMALL_LOOP_M, "{}", kind.id);
        }
    }

    #[test]
    fn every_species_has_its_own_sound_key_and_calls() {
        let mut ids = std::collections::BTreeSet::new();
        for kind in SPECIES {
            assert!(ids.insert(kind.id), "{} listed twice", kind.id);
            assert!(kind.sound.starts_with("ambient-") && !kind.calls.is_empty());
            assert!(
                crate::assets::AssetId::parse(kind.id).is_some(),
                "{}",
                kind.id
            );
        }
    }
}
