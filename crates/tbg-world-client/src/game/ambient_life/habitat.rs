//! Where the current region's ambient animals may live (ENV13, Seamless Frontier stage 2):
//! forest micro-habitats and ponds for the forest species and, in the far biomes, natural rock
//! outcrops and open ground taken from the region definition the client already has.

use std::f32::consts::TAU;

use bevy::prelude::*;
use tbg_world_core::content::{RegionBiome, RegionDefinition};

use super::{
    Dice,
    species::{Ground, Species},
};
use crate::game::{
    world_dressing::Dressing,
    world_layout::{rect, rect_distance},
};

/// A forest roamer circles a spot this far from the player (ENV13).
const ROAM_M: (f32, f32) = (26.0, 40.0);
const ROAM_RADIUS_M: f32 = 14.0;
/// An open-ground group settles this far from the player, inside the census spawn ring.
const OPEN_M: (f32, f32) = (24.0, 42.0);
const OPEN_RADIUS_M: f32 = 10.0;
/// A rock outcrop's site reaches this far beyond the rock itself.
const ROCK_RING_M: f32 = 4.0;
/// Far-biome animals keep this far off rocks and buildings and inside the walkable bounds.
const CLEARANCE_M: f32 = 0.6;
/// Attempts at an open-ground spot before the census gives up for this turn.
const OPEN_TRIES: usize = 4;

#[derive(Default)]
pub(super) struct Habitat {
    biome: RegionBiome,
    bounds: Rect,
    /// Natural rock outcrops: obstacles no authored structure stands on.
    rocks: Vec<Rect>,
    /// Every obstacle and structure footprint, where no animal stands.
    solids: Vec<Rect>,
    /// Ponds and lakes.
    water: Vec<Rect>,
}

impl Habitat {
    pub(super) fn new(region: &RegionDefinition) -> Self {
        let built: Vec<Vec2> = region
            .structures()
            .iter()
            .map(|structure| {
                let at = structure.position();
                Vec2::new(at.x_cm as f32, at.z_cm as f32) * 0.01
            })
            .collect();
        let footprints: Vec<Rect> = region
            .structures()
            .iter()
            .filter_map(|structure| structure.footprint().map(rect))
            .collect();
        let obstacles: Vec<Rect> = region.obstacles().iter().map(|area| rect(*area)).collect();
        let rocks = obstacles
            .iter()
            .copied()
            .filter(|area| {
                built.iter().all(|at| rect_distance(*area, *at) > 0.01)
                    && footprints
                        .iter()
                        .all(|other| area.intersect(*other).is_empty())
            })
            .collect();
        Self {
            biome: region.biome(),
            bounds: rect(region.bounds()),
            rocks,
            solids: obstacles.into_iter().chain(footprints).collect(),
            water: region.water().iter().map(|area| rect(*area)).collect(),
        }
    }

    pub(super) fn biome(&self) -> RegionBiome {
        self.biome
    }

    /// Whether `kind` lives in this region at all.
    pub(super) fn hosts(&self, kind: &Species) -> bool {
        kind.biomes.contains(&self.biome)
    }

    /// Fixed sites of `kind` in this region as (center, radius): micro-habitats of its themes,
    /// every pond for water lovers and, for rock dwellers, every natural rock outcrop.
    pub(super) fn sites(&self, kind: &Species, dressing: &Dressing) -> Vec<(Vec2, f32)> {
        if !self.hosts(kind) {
            return Vec::new();
        }
        let mut sites: Vec<(Vec2, f32)> = dressing
            .micro()
            .iter()
            .filter(|micro| kind.themes.contains(&micro.theme))
            .map(|micro| (micro.center, micro.radius))
            .collect();
        if kind.water {
            sites.extend(
                dressing
                    .ponds()
                    .iter()
                    .map(|pond| (pond.center(), pond.half_size().max_element() + 2.0)),
            );
        }
        if kind.ground == Some(Ground::Rocks) {
            sites.extend(
                self.rocks
                    .iter()
                    .map(|rock| (rock.center(), rock.half_size().length() + ROCK_RING_M)),
            );
        }
        sites
    }

    /// A site that moves with the player: a forest roamer's loop over the region's forest, or
    /// a patch of open far-biome ground. Forest roamers draw exactly the dice they always did.
    pub(super) fn roaming(
        &self,
        kind: &Species,
        player: Vec2,
        dice: &mut Dice,
    ) -> Option<(Vec2, f32)> {
        if !self.hosts(kind) {
            return None;
        }
        if kind.ground.is_none() {
            if !kind.roams {
                return None;
            }
            let heading = Vec2::from_angle(dice.unit() * TAU);
            return Some((
                player + heading * dice.range(ROAM_M.0, ROAM_M.1),
                ROAM_RADIUS_M,
            ));
        }
        // A soaring bird circles the widest loop its species allows around the spot.
        let radius = if kind.soars {
            kind.circle_m.1
        } else {
            OPEN_RADIUS_M
        };
        (0..OPEN_TRIES).find_map(|_| {
            let heading = Vec2::from_angle(dice.unit() * TAU);
            let at = player + heading * dice.range(OPEN_M.0, OPEN_M.1);
            self.open(at).then_some((at, radius))
        })
    }

    /// Open far-biome ground: inside the walkable bounds and clear of rocks, buildings and water.
    pub(super) fn open(&self, at: Vec2) -> bool {
        let inside = self.bounds.min + CLEARANCE_M;
        let limit = self.bounds.max - CLEARANCE_M;
        at.cmpge(inside).all()
            && at.cmple(limit).all()
            && self
                .solids
                .iter()
                .chain(&self.water)
                .all(|area| rect_distance(*area, at) > CLEARANCE_M)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ambient_life::roster::SPECIES;

    fn habitat(key: &str) -> Habitat {
        let catalog = crate::game::catalog::load().unwrap();
        Habitat::new(catalog.region(key).expect(key))
    }

    fn kind(id: &str) -> &'static Species {
        SPECIES.iter().find(|kind| kind.id == id).expect(id)
    }

    #[test]
    fn the_far_biomes_host_their_own_animals_and_no_forest_birds() {
        let expected = [
            (
                "sand-desert",
                &["fauna_gobekko_a", "fauna_argentavis_a"][..],
            ),
            ("scorched-lands", &["fauna_gobekko_a", "fauna_argentavis_a"]),
            ("bandit-city", &["fauna_gobekko_a", "fauna_argentavis_a"]),
            ("frozen-desert", &["fauna_dicrostonyx_a"]),
        ];
        for (key, far) in expected {
            let habitat = habitat(key);
            let hosted: Vec<&str> = SPECIES
                .iter()
                .filter(|kind| habitat.hosts(kind) && kind.ground.is_some())
                .map(|kind| kind.id)
                .collect();
            assert_eq!(hosted, far, "{key}");
            for forest in [
                "fauna_confuciusornis_a",
                "fauna_ichthyornis_a",
                "fauna_eomaia_a",
            ] {
                assert!(!habitat.hosts(kind(forest)), "{forest} in {key}");
            }
        }
        let forest = habitat("outer-forest");
        assert_eq!(forest.biome(), RegionBiome::Frontier);
        assert!(
            SPECIES
                .iter()
                .all(|kind| forest.hosts(kind) == kind.ground.is_none())
        );
    }

    #[test]
    fn rock_outcrops_are_the_natural_obstacles_only() {
        let desert = habitat("sand-desert");
        assert_eq!(desert.rocks.len(), 4, "the desert's four rock outcrops");
        let city = habitat("bandit-city");
        assert!(
            city.rocks.is_empty(),
            "palisades, buildings and props are not rocks: {:?}",
            city.rocks
        );
        assert!(city.solids.len() >= 13);
    }

    #[test]
    fn open_ground_avoids_rocks_water_and_the_region_edge() {
        let desert = habitat("sand-desert");
        let rock = desert.rocks[0];
        assert!(!desert.open(rock.center()), "inside a rock");
        assert!(!desert.open(desert.water[0].center()), "in the oasis");
        assert!(
            !desert.open(desert.bounds.max + 1.0),
            "outside the walkable bounds"
        );
        assert!(desert.open(Vec2::new(20.0, -30.0)));
    }

    #[test]
    fn open_ground_sites_land_around_the_player_and_are_open() {
        let desert = habitat("sand-desert");
        let mut dice = Dice::default();
        let player = Vec2::new(-10.0, 20.0);
        let teratorn = kind("fauna_argentavis_a");
        let gecko = kind("fauna_gobekko_a");
        let mut found = 0;
        for _ in 0..200 {
            for kind in [teratorn, gecko] {
                let Some((center, radius)) = desert.roaming(kind, player, &mut dice) else {
                    continue;
                };
                found += 1;
                assert!(desert.open(center));
                let distance = center.distance(player);
                assert!((OPEN_M.0..=OPEN_M.1).contains(&distance), "{distance}");
                let expected = if kind.soars {
                    teratorn.circle_m.1
                } else {
                    OPEN_RADIUS_M
                };
                assert_eq!(radius, expected);
            }
        }
        assert!(
            found > 300,
            "open ground is common in the desert: {found} of 400"
        );
        let lemming = kind("fauna_dicrostonyx_a");
        assert!(desert.roaming(lemming, player, &mut dice).is_none());
    }

    #[test]
    fn forest_roamers_draw_the_same_dice_as_before() {
        let forest = habitat("outer-forest");
        let bird = kind("fauna_confuciusornis_a");
        let (mut ours, mut reference) = (Dice::default(), Dice::default());
        let player = Vec2::new(3.0, -4.0);
        let (center, radius) = forest.roaming(bird, player, &mut ours).unwrap();
        let heading = Vec2::from_angle(reference.unit() * TAU);
        assert_eq!(center, player + heading * reference.range(26.0, 40.0));
        assert_eq!(radius, 14.0);
        assert_eq!(ours.unit(), reference.unit(), "no extra draws");
        assert!(
            forest
                .roaming(kind("fauna_eomaia_a"), player, &mut ours)
                .is_none()
        );
    }
}
