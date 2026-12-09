//! Ambient fauna kinds (ENV11–ENV13, Seamless Frontier stage 2): how a species is described,
//! how many animals each graphics profile allows, the census turn order and spot ambience.
//! The species themselves are listed in `roster.rs`. Purely decorative: none of these animals
//! exists on the server.

use tbg_world_core::content::RegionBiome;

use crate::game::{settings::quality::Detail, world_layout::Theme};

pub(super) use super::roster::SPECIES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Group {
    Bird,
    Ground,
    Insect,
}

impl Group {
    pub(super) const ALL: [Self; 3] = [Self::Bird, Self::Ground, Self::Insect];

    pub(super) const fn index(self) -> usize {
        self as usize
    }
}

/// Where a resting bird settles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Perch {
    /// On top of a tree crown.
    Crown,
    /// On open ground or a shore.
    Ground,
}

/// Where a far-biome species finds its sites when no forest micro-habitat exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ground {
    /// Around natural rock outcrops, and on open ground near the player.
    Rocks,
    /// Open ground near the player, clear of rocks, buildings and water.
    Open,
}

pub(super) struct Species {
    pub(super) id: &'static str,
    pub(super) group: Group,
    /// Audio Factory entity key of its calls.
    pub(super) sound: &'static str,
    /// Region biomes it lives in; the forest species keep to the forest (Frontier) biome.
    pub(super) biomes: &'static [RegionBiome],
    pub(super) themes: &'static [Theme],
    /// Far-biome sites, for species that do not live in forest micro-habitats.
    pub(super) ground: Option<Ground>,
    /// Also lives at any pond of the region.
    pub(super) water: bool,
    /// Birds that also roam over any forest of the region.
    pub(super) roams: bool,
    pub(super) size: (u8, u8),
    /// Cruise (birds), walk (ground) or dart (insects) speed, m/s.
    pub(super) speed: f32,
    /// How close the player may come before it flees.
    pub(super) flee_m: f32,
    pub(super) perch: Perch,
    /// Moves in hops (frog, small enantiornithine on the ground).
    pub(super) hops: bool,
    /// Flight height range above the ground.
    pub(super) altitude: (f32, f32),
    /// Radius range of a flock's circling loop, metres.
    pub(super) circle_m: (f32, f32),
    /// Soars on fixed wings: glides while circling, banks into the turn, lands rarely and slowly.
    pub(super) soars: bool,
    /// Unprompted vocal events, first preferred.
    pub(super) calls: &'static [&'static str],
}

/// Most animals alive at once per group (birds, ground animals, insects). High is the main
/// target (ENV13); every profile keeps the same species and behaviour.
pub(super) const fn caps(detail: Detail) -> [usize; 3] {
    match detail {
        Detail::Low => [4, 3, 6],
        Detail::Medium => [8, 5, 10],
        Detail::High => [12, 8, 16],
        Detail::Ultra => [16, 10, 20],
    }
}

/// Species of `group` living in `biome`, in census order for `turn`. Each of them leads in
/// turn, so a roaming species, which always has a fallback site, cannot crowd out the others,
/// and species of other biomes never take a turn.
pub(super) fn rotation(group: Group, biome: RegionBiome, turn: usize) -> Vec<usize> {
    let mut members: Vec<usize> = (0..SPECIES.len())
        .filter(|&index| SPECIES[index].group == group && SPECIES[index].biomes.contains(&biome))
        .collect();
    if !members.is_empty() {
        let lead = turn % members.len();
        members.rotate_left(lead);
    }
    members
}

/// Spot ambience one-shots of a micro-habitat: entity key and events (ENV15).
pub(super) const fn spot(theme: Theme) -> Option<(&'static str, &'static [&'static str])> {
    use Theme::*;
    Some(match theme {
        PrimordialMarsh => ("ambient-marsh", &["frogs", "insects"]),
        GiantFernGrove | DenseCorridor => ("ambient-fern-grove", &["insects", "drip"]),
        ConiferVale | FanTreeGrove => ("ambient-conifer-vale", &["wind", "creak"]),
        FossilSlope => ("ambient-fossil-slope", &["wind", "pebbles"]),
        DinosaurClearing => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BIOMES: [RegionBiome; 4] = [
        RegionBiome::Frontier,
        RegionBiome::Scorched,
        RegionBiome::SandDesert,
        RegionBiome::FrozenDesert,
    ];

    #[test]
    fn every_species_of_a_group_leads_the_census_in_turn() {
        for biome in BIOMES {
            for group in Group::ALL {
                let members = SPECIES
                    .iter()
                    .filter(|kind| kind.group == group && kind.biomes.contains(&biome))
                    .count();
                let leads: std::collections::BTreeSet<usize> = (0..members)
                    .map(|turn| rotation(group, biome, turn)[0])
                    .collect();
                assert_eq!(leads.len(), members, "{group:?} in {biome:?}");
                assert!(rotation(group, biome, 0).iter().all(|&index| {
                    SPECIES[index].group == group && SPECIES[index].biomes.contains(&biome)
                }));
            }
        }
    }

    #[test]
    fn the_forest_census_turns_are_the_forest_species_alone() {
        let forest: Vec<&str> = rotation(Group::Bird, RegionBiome::Frontier, 0)
            .into_iter()
            .map(|index| SPECIES[index].id)
            .collect();
        assert_eq!(
            forest,
            [
                "fauna_confuciusornis_a",
                "fauna_ichthyornis_a",
                "fauna_eoenantiornis_a"
            ]
        );
        let ground = rotation(Group::Ground, RegionBiome::Frontier, 0);
        assert!(ground.iter().all(|&index| SPECIES[index].ground.is_none()));
    }
}
