//! Deterministic micro-habitats (ENV10): themed plant communities dressed onto the region.
//!
//! A micro-habitat never moves anything the server knows. It draws from its own random stream
//! (salted from the region key), so every placement the base layout already made keeps its
//! position. Plants with a trunk only ever *replace* an existing tree on the same spot (a
//! server obstacle or the perimeter wall outside the walkable bounds), so collision and
//! navigation are unchanged; everything added inside the walkable space is walk-through cover
//! kept off paths, pads, the plaza, expansion plots and the centre of hunting clearings.
//! The list is also what ambient wildlife and spot ambience read (ENV13, ENV15).

use std::f32::consts::TAU;

use bevy::prelude::*;
use tbg_world_core::SimulationRng;

use super::{
    Builder, Random,
    geometry::{PATH_HALF_WIDTH_M, gates, inset, rect_distance},
    habitats::HabitatKind,
    pond_signed_distance,
};
use crate::{
    assets::AssetId,
    scenery::statics::{Placement, PropPresentation},
};

/// Themed plant community; names follow the owner's ENV10 list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Theme {
    /// Giant fern grove (owner's name: "Bosque das Samambaias Gigantes").
    GiantFernGrove,
    /// Ancestral conifer vale (owner's name: "Vale das Coníferas Ancestrais").
    ConiferVale,
    /// Dinosaur clearing (owner's name: "Clareira dos Dinossauros").
    DinosaurClearing,
    /// Primordial marsh (owner's name: "Brejo Primordial").
    PrimordialMarsh,
    /// Fan-tree grove (owner's name: "Bosque das Árvores em Leque").
    FanTreeGrove,
    /// Fossilised slopes (owner's name: "Encostas Fossilizadas").
    FossilSlope,
    /// Dense forest corridors (owner's name: "Corredores de Floresta Densa").
    DenseCorridor,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct MicroHabitat {
    pub theme: Theme,
    pub center: Vec2,
    pub radius: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Anchor {
    Solids,
    Perimeter,
    Territories,
    Water,
    Slopes,
    Paths,
}

/// Where a plant may grow. Only `Sheltered` plants cast shadows: they stand on server
/// obstacles or outside the walkable bounds, like every other solid-looking prop.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ground {
    Dry,
    Shore,
    Shallows,
    Sheltered,
}

struct Plant {
    family: &'static str,
    /// Plants per square metre of habitat.
    density: f32,
    scale: (f32, f32),
    spacing_m: f32,
    ground: Ground,
}

struct Profile {
    theme: Theme,
    regions: &'static [&'static str],
    anchor: Anchor,
    most: usize,
    radius: f32,
    /// Families that replace existing trees on the same spot, and the share replaced.
    trees: &'static [&'static str],
    swap: f32,
    cover: &'static [Plant],
}

const fn plant(family: &'static str, density: f32, scale: (f32, f32), spacing_m: f32) -> Plant {
    Plant {
        family,
        density,
        scale,
        spacing_m,
        ground: Ground::Dry,
    }
}

const fn sheltered(family: &'static str, density: f32, scale: (f32, f32), spacing_m: f32) -> Plant {
    Plant {
        ground: Ground::Sheltered,
        ..plant(family, density, scale, spacing_m)
    }
}

const FOREST: &[&str] = &["outer-forest", "river-basin"];

const PROFILES: &[Profile] = &[
    Profile {
        theme: Theme::PrimordialMarsh,
        regions: &["outer-forest", "river-basin", "ancient-highlands"],
        anchor: Anchor::Water,
        most: 4,
        radius: 9.0,
        trees: &["tempskya"],
        swap: 0.5,
        cover: &[
            Plant {
                ground: Ground::Shore,
                ..plant("equisetites", 0.30, (0.8, 1.3), 0.7)
            },
            Plant {
                ground: Ground::Shallows,
                ..plant("archaefructus", 0.22, (0.8, 1.2), 0.6)
            },
            Plant {
                ground: Ground::Shore,
                ..plant("weichselia", 0.05, (0.8, 1.1), 1.2)
            },
        ],
    },
    Profile {
        theme: Theme::DinosaurClearing,
        regions: &["outer-forest", "river-basin", "ancient-highlands"],
        anchor: Anchor::Territories,
        most: 3,
        radius: 0.0,
        trees: &["ginkgoites", "williamsonia"],
        swap: 0.35,
        cover: &[
            plant("lycopodites", 0.09, (0.8, 1.3), 0.6),
            sheltered("nilssonia", 0.010, (0.8, 1.2), 2.4),
        ],
    },
    Profile {
        theme: Theme::GiantFernGrove,
        regions: FOREST,
        anchor: Anchor::Solids,
        most: 3,
        radius: 15.0,
        trees: &["tempskya"],
        swap: 0.7,
        cover: &[
            plant("weichselia", 0.07, (0.9, 1.3), 1.3),
            plant("cladophlebis", 0.07, (0.8, 1.2), 1.0),
            plant("lycopodites", 0.05, (0.8, 1.2), 0.6),
        ],
    },
    Profile {
        theme: Theme::ConiferVale,
        regions: &["outer-forest", "ancient-highlands"],
        anchor: Anchor::Perimeter,
        most: 3,
        radius: 24.0,
        trees: &["brachyphyllum"],
        swap: 0.75,
        cover: &[
            plant("cladophlebis", 0.025, (0.8, 1.1), 1.2),
            plant("lycopodites", 0.04, (0.8, 1.3), 0.6),
        ],
    },
    Profile {
        theme: Theme::FanTreeGrove,
        regions: &["capital", "outer-forest"],
        anchor: Anchor::Perimeter,
        most: 2,
        radius: 20.0,
        trees: &["ginkgoites"],
        swap: 0.7,
        cover: &[
            sheltered("nilssonia", 0.012, (0.8, 1.2), 2.2),
            plant("cladophlebis", 0.03, (0.8, 1.1), 1.1),
        ],
    },
    Profile {
        theme: Theme::FossilSlope,
        regions: &["ancient-highlands"],
        anchor: Anchor::Slopes,
        most: 3,
        radius: 14.0,
        trees: &["brachyphyllum", "williamsonia"],
        swap: 0.5,
        cover: &[
            plant("lycopodites", 0.08, (0.9, 1.4), 0.6),
            plant("cladophlebis", 0.03, (0.75, 1.0), 1.0),
            sheltered("nilssonia", 0.010, (0.75, 1.0), 2.2),
        ],
    },
    Profile {
        theme: Theme::DenseCorridor,
        regions: FOREST,
        anchor: Anchor::Paths,
        most: 3,
        radius: 16.0,
        trees: &["williamsonia", "tempskya"],
        swap: 0.5,
        cover: &[
            plant("weichselia", 0.06, (0.9, 1.3), 1.2),
            plant("equisetites", 0.06, (0.8, 1.2), 0.7),
            plant("cladophlebis", 0.05, (0.8, 1.2), 1.0),
        ],
    },
];

/// Existing trees a micro-habitat may re-dress, on server obstacles or outside the bounds.
const TREES: &[&str] = &[
    "forest_cecropia_a",
    "forest_parana_pine_a",
    "forest_tree_a",
    "forest_tree_b",
    "forest_tree_fern_a",
    // The wall's conifer accent (`wall_accents`) stands where a broadleaf tree was laid.
    "flora_pityophyllum_c",
];
/// Scale range of a swapped-in tree, from the flora catalogue (`scale_range` of the trunked
/// families).
const SWAP_SCALE: (f32, f32) = (0.8, 1.2);
/// Clearings keep their centre open for the encounter.
const CLEARING_OPEN: f32 = 0.62;
/// Walk-through plants in a corridor grow between these distances from the path centre.
const CORRIDOR_BAND: (f32, f32) = (PATH_HALF_WIDTH_M * 1.35, 6.5);

pub(super) fn dress(b: &mut Builder<'_>) {
    let key = b.region.key();
    let seed = key.bytes().fold(0x454e_5631_3048_4142_u64, |hash, byte| {
        hash.rotate_left(9) ^ u64::from(byte)
    });
    let mut random = Random(SimulationRng::new(seed));
    for profile in PROFILES.iter().filter(|p| p.regions.contains(&key)) {
        let mut sites = anchors(b, &mut random, profile);
        let mut placed = 0;
        while placed < profile.most && !sites.is_empty() {
            let (center, radius) = sites.remove((random.pick() % sites.len() as u64) as usize);
            if b.layout
                .micro
                .iter()
                .any(|other| other.center.distance(center) < other.radius + radius * 0.6)
            {
                continue;
            }
            b.layout.micro.push(MicroHabitat {
                theme: profile.theme,
                center,
                radius,
            });
            redress_trees(b, &mut random, profile, center, radius);
            for plant in profile.cover {
                seed_cover(b, &mut random, profile.theme, plant, center, radius);
            }
            placed += 1;
        }
    }
}

/// Candidate centres and radii for one profile, in a stable order.
fn anchors(b: &Builder<'_>, random: &mut Random, profile: &Profile) -> Vec<(Vec2, f32)> {
    let layout = &b.layout;
    let radius = profile.radius;
    match profile.anchor {
        Anchor::Solids => layout
            .solids
            .iter()
            .map(|solid| (solid.center(), radius))
            .collect(),
        Anchor::Water => layout
            .water
            .iter()
            .map(|pond| (pond.center(), pond.half_size().max_element() + radius))
            .collect(),
        Anchor::Territories => layout
            .habitats
            .iter()
            .filter(|habitat| habitat.kind != HabitatKind::Farm)
            .map(|habitat| (habitat.center, habitat.radius * 1.3))
            .collect(),
        Anchor::Slopes => layout
            .habitats
            .iter()
            .filter(|habitat| matches!(habitat.kind, HabitatKind::Highlands | HabitatKind::Roost))
            .map(|habitat| (habitat.center, habitat.radius.max(radius)))
            .chain(layout.solids.iter().map(|solid| (solid.center(), radius)))
            .collect(),
        Anchor::Paths => layout
            .paths
            .iter()
            .flat_map(|path| path.windows(2))
            .filter(|leg| leg[0].distance(leg[1]) > radius * 1.5)
            .map(|leg| (leg[0].lerp(leg[1], 0.5), radius))
            .collect(),
        Anchor::Perimeter => {
            let bounds = layout.bounds;
            let gates = gates(b.region, bounds);
            let perimeter = 2.0 * (bounds.width() + bounds.height());
            (0..(perimeter / (radius * 2.0)) as usize)
                .filter_map(|_| {
                    let outer = Rect::from_corners(bounds.min - 9.0, bounds.max + 9.0);
                    let at = random.within(outer);
                    let outside = rect_distance(bounds, at);
                    let clear = gates.iter().all(|gate| gate.distance(at) > radius + 8.0);
                    ((2.0..=9.0).contains(&outside) && clear).then_some((at, radius))
                })
                .collect()
        }
    }
}

/// Swap a share of the trees inside the habitat for its own families, on the same spots.
fn redress_trees(
    b: &mut Builder<'_>,
    random: &mut Random,
    profile: &Profile,
    center: Vec2,
    radius: f32,
) {
    if profile.trees.is_empty() {
        return;
    }
    for placement in &mut b.layout.placements {
        let at = placement.transform.translation.xz();
        if at.distance(center) > radius || !TREES.contains(&placement.id.as_str()) {
            continue;
        }
        if random.unit() >= profile.swap {
            continue;
        }
        let family = profile.trees[(random.pick() % profile.trees.len() as u64) as usize];
        if let Some(id) = variant(family, random.pick()) {
            placement.id = id;
            // The base layout scales its trees up to 1.75 (tree ferns 2.3); the new families
            // are modelled at life size and stay believable only within their own range.
            let scale = placement
                .transform
                .scale
                .x
                .clamp(SWAP_SCALE.0, SWAP_SCALE.1);
            placement.transform.scale = Vec3::splat(scale);
        }
    }
}

fn seed_cover(
    b: &mut Builder<'_>,
    random: &mut Random,
    theme: Theme,
    plant: &Plant,
    center: Vec2,
    radius: f32,
) {
    let area = std::f32::consts::PI * radius * radius;
    let attempts = (area * plant.density) as usize;
    for _ in 0..attempts {
        let at = center + Vec2::from_angle(random.unit() * TAU) * random.unit().sqrt() * radius;
        if !may_grow(b, theme, plant, center, radius, at) {
            continue;
        }
        let Some(id) = variant(plant.family, random.pick()) else {
            continue;
        };
        let scale = plant.scale.0 + random.unit() * (plant.scale.1 - plant.scale.0);
        let height = if plant.ground == Ground::Shallows {
            0.02
        } else {
            b.layout.height(at) - 0.03
        };
        b.cover_points.push(at);
        b.layout.placements.push(Placement {
            id,
            transform: Transform::from_xyz(at.x, height, at.y)
                .with_rotation(Quat::from_rotation_y(random.unit() * TAU))
                .with_scale(Vec3::splat(scale)),
            presentation: presentation(plant),
        });
    }
}

/// Walk-through cover keeps every gameplay space readable and never crowds itself.
fn may_grow(
    b: &Builder<'_>,
    theme: Theme,
    plant: &Plant,
    center: Vec2,
    radius: f32,
    at: Vec2,
) -> bool {
    let layout = &b.layout;
    let shore = layout
        .water
        .iter()
        .map(|pond| pond_signed_distance(*pond, at))
        .fold(f32::MAX, f32::min);
    let inside = layout.bounds.contains(at);
    let on_solid = layout
        .solids
        .iter()
        .any(|area| inset(*area, 0.4).contains(at));
    let ground_ok = match plant.ground {
        Ground::Dry => shore > 0.6,
        Ground::Shore => (0.3..3.5).contains(&shore),
        Ground::Shallows => (-2.2..-0.35).contains(&shore),
        // A sheltered plant keeps clear of the trunks already standing on its obstacle.
        Ground::Sheltered => {
            shore > 0.6
                && (!inside || on_solid)
                && b.solid_points
                    .iter()
                    .all(|(point, reach)| point.distance(at) > reach + 0.9)
        }
    };
    let solids = layout
        .solids
        .iter()
        .filter(|_| plant.ground != Ground::Sheltered);
    let blocked = solids
        .chain(&layout.pads)
        .chain(&layout.expansion_plots)
        .any(|area| inset(*area, -0.3).contains(at));
    let path = layout.path_distance(at);
    let corridor =
        theme != Theme::DenseCorridor || (CORRIDOR_BAND.0..CORRIDOR_BAND.1).contains(&path);
    let clearing = theme != Theme::DinosaurClearing || at.distance(center) > radius * CLEARING_OPEN;
    let spacing = plant.spacing_m * plant.spacing_m;
    ground_ok
        && corridor
        && clearing
        && !blocked
        && (!inside || path > PATH_HALF_WIDTH_M * 1.1 || on_solid)
        && !layout
            .plaza
            .is_some_and(|(plaza, reach)| plaza.distance(at) < reach + 1.0)
        && rect_distance(layout.bounds, at) < 12.0
        && !b
            .cover_points
            .iter()
            .any(|other| other.distance_squared(at) < spacing)
}

fn variant(family: &str, pick: u64) -> Option<AssetId> {
    let letter = ["a", "b", "c"][(pick % 3) as usize];
    AssetId::parse(&format!("flora_{family}_{letter}"))
}

fn presentation(plant: &Plant) -> PropPresentation {
    match (plant.ground, plant.family) {
        (Ground::Sheltered, _) => PropPresentation {
            shadows: true,
            visible_until: Some(72.0),
        },
        (_, "lycopodites") => PropPresentation {
            shadows: false,
            visible_until: Some(44.0),
        },
        _ => PropPresentation {
            shadows: false,
            visible_until: Some(58.0),
        },
    }
}
