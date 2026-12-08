//! Where the Ancestral Arena's client-only crowd stands (`ADR-0070` §17): spectators on the
//! plinth terrace and the stand treads, a guardian beside each field gate and mount handlers at
//! the hitching posts, with their Character Creator looks. Pure and deterministic per region;
//! nothing here is authoritative and none of it blocks movement.

use bevy::prelude::*;
use tbg_world_core::{CharacterAppearance, content::RegionDefinition};

use crate::appearance::{Attire, catalog::AppearanceCatalog};

/// The kit's walkway runs this far beyond the field edge; stand offsets count from it.
const WALKWAY_M: f32 = 4.0;
/// (offset from the walkway edge, standing height) of the rows spectators use: the plinth
/// terrace and treads 2 and 5 of the seven (`arena_stands_*`, ring.py profile).
const ROWS: [(f32, f32); 3] = [(1.15, 0.45), (3.31, 4.14), (5.53, 6.46)];
/// Openings left clear: the great gates (|x|) and the hall gates (|z|), in metres.
const GREAT_GATE_CLEAR_M: f32 = 12.5;
const HALL_GATE_CLEAR_M: f32 = 11.0;
/// The four ring towers reach into the upper treads around 45 degrees.
const TOWER_S_M: f32 = 9.0;
const TOWER_CLEAR_M: f32 = 5.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Spectator,
    Guardian,
    Handler,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Figure {
    pub role: Role,
    /// Ground position in metres (x, z).
    pub at: Vec2,
    pub lift: f32,
    pub yaw: f32,
    pub seed: u32,
}

/// Yaw that turns a figure at `from` to face `to` (the attendants' convention).
fn facing(from: Vec2, to: Vec2) -> f32 {
    (to.x - from.x).atan2(to.y - from.y)
}

/// Every crowd figure of `region`, `spectators` of them in the stands; empty without an arena.
pub(super) fn figures(region: &RegionDefinition, spectators: usize) -> Vec<Figure> {
    let Some(arena) = region.arena() else {
        return Vec::new();
    };
    let field = arena.field();
    let c = field.center();
    let center = Vec2::new(c.x_cm as f32, c.z_cm as f32) * 0.01;
    let (a, b) = field.radii_cm();
    let (a, b) = (a as f32 * 0.01 + WALKWAY_M, b as f32 * 0.01 + WALKWAY_M);
    let towers: Vec<Vec2> = [45.0f32, 135.0, 225.0, 315.0]
        .iter()
        .map(|t| {
            let t = t.to_radians();
            center + Vec2::new((a + TOWER_S_M) * t.cos(), (b + TOWER_S_M) * t.sin())
        })
        .collect();
    let mut seats = Vec::new();
    let steps = 96;
    for (row, &(s, lift)) in ROWS.iter().enumerate() {
        for i in 0..steps {
            // Rows are staggered half a step so the crowd does not line up radially.
            let t = std::f32::consts::TAU * (i as f32 + 0.5 * row as f32) / steps as f32;
            let local = Vec2::new((a + s) * t.cos(), (b + s) * t.sin());
            let at = center + local;
            let gate = local.x.abs() < GREAT_GATE_CLEAR_M || local.y.abs() < HALL_GATE_CLEAR_M;
            let tower = towers.iter().any(|t| t.distance(at) < TOWER_CLEAR_M);
            if !gate && !tower {
                seats.push((at, lift));
            }
        }
    }
    let mut out = Vec::new();
    if spectators > 0 && !seats.is_empty() {
        let stride = (seats.len() as f32 / spectators.min(seats.len()) as f32).max(1.0);
        for k in 0..spectators.min(seats.len()) {
            // Seats are row-major, so an even stride spreads the crowd over every row.
            let i = ((k as f32 * stride) as usize).min(seats.len() - 1);
            let (at, lift) = seats[i];
            out.push(Figure {
                role: Role::Spectator,
                at,
                lift,
                yaw: facing(at, center),
                seed: 0x5eed_0000 + k as u32,
            });
        }
    }
    let (fa, fb) = (a - WALKWAY_M, b - WALKWAY_M);
    for (k, local) in [
        Vec2::new(5.6, fb + 1.8),
        Vec2::new(-5.6, -fb - 1.8),
        Vec2::new(fa + 1.8, -5.6),
        Vec2::new(-fa - 1.8, 5.6),
    ]
    .into_iter()
    .enumerate()
    {
        let at = center + local;
        out.push(Figure {
            role: Role::Guardian,
            at,
            lift: 0.0,
            yaw: facing(at, center),
            seed: 0x9a2d_0000 + k as u32,
        });
    }
    let posts: Vec<Vec2> = region
        .structures()
        .iter()
        .filter(|s| s.asset_id() == "arena_mount_post")
        .map(|s| Vec2::new(s.position().x_cm as f32, s.position().z_cm as f32) * 0.01)
        .collect();
    for (k, post) in [posts.first(), posts.last()]
        .into_iter()
        .flatten()
        .enumerate()
    {
        let at = *post + Vec2::new(0.0, 1.6);
        out.push(Figure {
            role: Role::Handler,
            at,
            lift: 0.0,
            yaw: facing(at, *post),
            seed: 0x4a2d_0000 + k as u32,
        });
    }
    out
}

fn pick<T>(items: &[T], seed: u32, salt: u32) -> u8 {
    if items.is_empty() {
        return 0;
    }
    let mixed = seed.wrapping_mul(0x9e37_79b9).rotate_left(salt % 31) ^ salt;
    u8::try_from(mixed as usize % items.len()).unwrap_or(0)
}

fn id<T>(items: &[T], wanted: &str, key: impl Fn(&T) -> &str) -> u8 {
    items
        .iter()
        .position(|item| key(item) == wanted)
        .and_then(|i| u8::try_from(i).ok())
        .unwrap_or(0)
}

/// A varied but stable creator recipe and outfit for one figure.
pub(super) fn look(c: &AppearanceCatalog, figure: &Figure) -> (CharacterAppearance, Attire) {
    let s = figure.seed;
    let mut recipe = c.preset(usize::from(pick(&c.presets, s, 1)));
    recipe.skin_tone = pick(&c.skin_tones, s, 2);
    recipe.eye_color = pick(&c.eye_colors, s, 3);
    recipe.hair_color = pick(&c.hair_colors, s, 5);
    recipe.wrinkles = u8::try_from(s.wrapping_mul(37) % 60).unwrap_or(0);
    let dye = |name: &str| id(&c.dyes, name, |d| &d.id);
    let attire = match figure.role {
        Role::Guardian => {
            recipe.paint = id(&c.paints, "chin_bars", |p| &p.id);
            Attire::from_pieces([
                (0, 36, dye("carvao")),
                (1, 37, dye("carvao")),
                (2, 38, dye("carvao")),
                (4, 39, dye("natural")),
                (5, 40, dye("carvao")),
                (6, 41, dye("natural")),
                (7, 23, dye("urucum")),
            ])
        }
        Role::Handler => Attire::from_pieces([
            (1, 7, dye("barro")),
            (5, 2, dye("natural")),
            (6, 11, dye("natural")),
            (7, 15, dye("barro")),
            (13, 12, dye("natural")),
        ]),
        Role::Spectator => {
            recipe.hair_style = pick(&c.hair_styles, s, 4);
            recipe.paint = pick(&c.paints, s, 6);
            let chest = [1u16, 7, 13, 18][usize::from(pick(&[0; 4], s, 7))];
            let colour = ["urucum", "anil", "acafrao", "musgo", "jenipapo", "sol"];
            let shade = dye(colour[usize::from(pick(&colour, s, 8))]);
            Attire::from_pieces([
                (1, chest, shade),
                (5, 2, dye("natural")),
                (6, 3, dye("natural")),
                (7, 5, shade),
            ])
        }
    };
    (recipe, attire)
}

#[cfg(test)]
mod tests {
    //! ADR-0070 §17: the crowd stays off the field, the walkway gates and the arena's ground
    //! rules; it is pure presentation and stable between runs.

    use super::*;

    #[test]
    fn adr0070_the_crowd_stands_in_the_stands_and_beside_the_gates() {
        let catalog = crate::game::catalog::load().unwrap();
        let region = catalog.region("ancestral-arena").expect("arena region");
        let arena = region.arena().unwrap();
        let crowd = figures(region, 24);
        assert_eq!(crowd, figures(region, 24), "deterministic");
        let count = |role| crowd.iter().filter(|f| f.role == role).count();
        assert_eq!(count(Role::Spectator), 24);
        assert_eq!(count(Role::Guardian), 4);
        assert_eq!(count(Role::Handler), 2);
        let field = arena.field();
        for figure in &crowd {
            let at = tbg_world_core::Position::new(
                (figure.at.x * 100.0) as i32,
                (figure.at.y * 100.0) as i32,
            );
            assert!(!field.contains(at), "{figure:?} on the sand");
        }
        let rows: std::collections::BTreeSet<u32> = crowd
            .iter()
            .filter(|f| f.role == Role::Spectator)
            .map(|f| (f.lift * 100.0) as u32)
            .collect();
        assert!(
            rows.len() >= 2,
            "spectators fill more than one row: {rows:?}"
        );
        assert!(figures(catalog.region("capital").unwrap(), 24).is_empty());
        let c = crate::appearance::catalog::catalog();
        let limits = c.limits();
        for figure in &crowd {
            let (recipe, attire) = look(c, figure);
            assert_eq!(
                CharacterAppearance::from_hex(&recipe.to_hex(), &limits),
                Ok(recipe)
            );
            assert!(attire.visible());
        }
    }
}
