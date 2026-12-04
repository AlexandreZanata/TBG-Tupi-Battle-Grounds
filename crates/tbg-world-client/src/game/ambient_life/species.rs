//! Declarative ambient fauna table (ENV11–ENV13): who lives where, in what numbers, and how
//! each kind moves and sounds. Purely decorative: none of these animals exists on the server.

use crate::game::{settings::quality::Detail, world_layout::Theme};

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

pub(super) struct Species {
    pub(super) id: &'static str,
    pub(super) group: Group,
    /// Audio Factory entity key of its calls.
    pub(super) sound: &'static str,
    pub(super) themes: &'static [Theme],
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
    /// Unprompted vocal events, first preferred.
    pub(super) calls: &'static [&'static str],
}

use Theme::*;

pub(super) const SPECIES: &[Species] = &[
    Species {
        id: "fauna_confuciusornis_a",
        group: Group::Bird,
        sound: "ambient-confuciusornis",
        themes: &[GiantFernGrove, ConiferVale, FanTreeGrove, DinosaurClearing],
        water: false,
        roams: true,
        size: (2, 4),
        speed: 6.0,
        flee_m: 9.0,
        perch: Perch::Crown,
        hops: false,
        altitude: (7.0, 12.0),
        calls: &["call", "chirp"],
    },
    Species {
        id: "fauna_ichthyornis_a",
        group: Group::Bird,
        sound: "ambient-ichthyornis",
        themes: &[PrimordialMarsh],
        water: true,
        roams: false,
        size: (2, 4),
        speed: 7.5,
        flee_m: 10.0,
        perch: Perch::Ground,
        hops: false,
        altitude: (4.0, 8.0),
        calls: &["call", "chirp"],
    },
    Species {
        id: "fauna_eoenantiornis_a",
        group: Group::Bird,
        sound: "ambient-eoenantiornis",
        themes: &[DenseCorridor, FanTreeGrove, DinosaurClearing, FossilSlope],
        water: false,
        roams: false,
        size: (3, 5),
        speed: 5.0,
        flee_m: 7.0,
        perch: Perch::Ground,
        hops: true,
        altitude: (3.5, 7.0),
        calls: &["chirp", "call"],
    },
    Species {
        id: "fauna_eomaia_a",
        group: Group::Ground,
        sound: "ambient-mammaliaform",
        themes: &[GiantFernGrove, DenseCorridor, DinosaurClearing],
        water: false,
        roams: false,
        size: (1, 2),
        speed: 0.9,
        flee_m: 5.0,
        perch: Perch::Ground,
        hops: false,
        altitude: (0.0, 0.0),
        calls: &["squeak", "rustle"],
    },
    Species {
        id: "fauna_yabeinosaurus_a",
        group: Group::Ground,
        sound: "ambient-lizard",
        themes: &[FossilSlope, DinosaurClearing, ConiferVale],
        water: false,
        roams: false,
        size: (1, 1),
        speed: 1.2,
        flee_m: 5.5,
        perch: Perch::Ground,
        hops: false,
        altitude: (0.0, 0.0),
        calls: &["rustle"],
    },
    Species {
        id: "fauna_callobatrachus_a",
        group: Group::Ground,
        sound: "ambient-frog",
        themes: &[PrimordialMarsh],
        water: true,
        roams: false,
        size: (1, 2),
        speed: 0.8,
        flee_m: 3.5,
        perch: Perch::Ground,
        hops: true,
        altitude: (0.0, 0.0),
        calls: &["croak"],
    },
    Species {
        id: "fauna_sinaeschnidia_a",
        group: Group::Insect,
        sound: "ambient-dragonfly",
        themes: &[PrimordialMarsh, DinosaurClearing, GiantFernGrove],
        water: true,
        roams: false,
        size: (1, 3),
        speed: 4.5,
        flee_m: 2.5,
        perch: Perch::Ground,
        hops: false,
        altitude: (0.6, 1.8),
        calls: &["buzz"],
    },
];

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

/// Species of `group` in census order for `turn`. Each species of the group leads in turn, so a
/// roaming species, which always has a fallback site, cannot crowd out the others.
pub(super) fn rotation(group: Group, turn: usize) -> Vec<usize> {
    let mut members: Vec<usize> = (0..SPECIES.len())
        .filter(|&index| SPECIES[index].group == group)
        .collect();
    if !members.is_empty() {
        let lead = turn % members.len();
        members.rotate_left(lead);
    }
    members
}

/// Spot ambience one-shots of a micro-habitat: entity key and events (ENV15).
pub(super) const fn spot(theme: Theme) -> Option<(&'static str, &'static [&'static str])> {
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

    #[test]
    fn every_species_of_a_group_leads_the_census_in_turn() {
        for group in Group::ALL {
            let members = SPECIES.iter().filter(|kind| kind.group == group).count();
            let leads: std::collections::BTreeSet<usize> =
                (0..members).map(|turn| rotation(group, turn)[0]).collect();
            assert_eq!(leads.len(), members, "{group:?}");
            assert!(
                rotation(group, 0)
                    .iter()
                    .all(|&index| SPECIES[index].group == group)
            );
        }
    }
}
