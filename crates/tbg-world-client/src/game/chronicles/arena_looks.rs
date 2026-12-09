//! Character Creator looks for the Ancestral Arena staff (`ADR-0070`, `ADR-0067` §3): the Arena
//! Master, the Combat Instructor and the Duel Organizer, built from the shipped creator catalog
//! and wear pieces. Presentation only; the region JSON names the residents and their counters.

use tbg_world_core::appearance::{BODY_SLIDER_NAMES, FACE_SLIDER_NAMES};

use super::npc_looks::NpcLook;
use crate::appearance::{Attire, catalog::AppearanceCatalog};

/// One resident's creator choices by catalog id; unknown ids fall back to the first entry.
struct Spec {
    preset: &'static str,
    body: &'static [(&'static str, u8)],
    face: &'static [(&'static str, u8)],
    face_shape: &'static str,
    skin: &'static str,
    eyes: &'static str,
    hair: (&'static str, &'static str),
    beard: &'static str,
    brows: &'static str,
    wrinkles: u8,
    scar: &'static str,
    paint: &'static str,
    tattoo: &'static str,
    /// (slot, wear visual, dye id) in the shipped wear catalog's slot order.
    wear: &'static [(u8, u16, &'static str)],
}

fn index<T>(items: &[T], id: &str, key: impl Fn(&T) -> &str) -> u8 {
    items
        .iter()
        .position(|item| key(item) == id)
        .and_then(|i| u8::try_from(i).ok())
        .unwrap_or(0)
}

fn build(c: &AppearanceCatalog, s: &Spec) -> NpcLook {
    let mut recipe = c.preset(usize::from(index(&c.presets, s.preset, |p| &p.id)));
    for &(name, value) in s.body {
        if let Some(at) = BODY_SLIDER_NAMES.iter().position(|n| *n == name) {
            recipe.body[at] = value;
        }
    }
    for &(name, value) in s.face {
        if let Some(at) = FACE_SLIDER_NAMES.iter().position(|n| *n == name) {
            recipe.face[at] = value;
        }
    }
    recipe.face_shape = index(&c.face_shapes, s.face_shape, |x| &x.id);
    recipe.skin_tone = index(&c.skin_tones, s.skin, |x| &x.id);
    recipe.eye_color = index(&c.eye_colors, s.eyes, |x| &x.id);
    recipe.hair_style = index(&c.hair_styles, s.hair.0, |x| &x.id);
    recipe.hair_color = index(&c.hair_colors, s.hair.1, |x| &x.id);
    recipe.beard_style = index(&c.beard_styles, s.beard, |x| &x.id);
    recipe.brow_style = index(&c.brow_styles, s.brows, |x| &x.id);
    recipe.wrinkles = s.wrinkles;
    recipe.freckles = 0;
    recipe.scar = index(&c.scars, s.scar, |x| &x.id);
    recipe.paint = index(&c.paints, s.paint, |x| &x.id);
    recipe.tattoo = index(&c.tattoos, s.tattoo, |x| &x.id);
    let attire = Attire::from_pieces(
        s.wear
            .iter()
            .map(|&(slot, visual, dye)| (slot, visual, index(&c.dyes, dye, |x| &x.id))),
    );
    NpcLook {
        recipe,
        attire,
        greets: true,
    }
}

/// Ubiratã, Arena Master: a broad veteran with a braided beard and old claw scars, in war
/// cuirass and pauldrons under the guardian mantle and bone collar.
const MASTER: Spec = Spec {
    preset: "soldier",
    body: &[
        ("height", 62),
        ("mass", 66),
        ("muscle", 70),
        ("shoulders", 72),
        ("belly", 50),
    ],
    face: &[
        ("age", 74),
        ("jaw", 70),
        ("cheekbones", 58),
        ("expression", 44),
    ],
    face_shape: "strong",
    skin: "mahogany",
    eyes: "dark_brown",
    hair: ("top_knot", "ash_grey"),
    beard: "braided",
    brows: "thick",
    wrinkles: 62,
    scar: "forehead_claws",
    paint: "chin_bars",
    tattoo: "carnotaur_teeth",
    wear: &[
        (1, 37, "carvao"),
        (2, 38, "carvao"),
        (3, 27, "natural"),
        (5, 40, "carvao"),
        (6, 41, "natural"),
        (7, 23, "urucum"),
        (8, 19, "urucum"),
        (10, 21, "natural"),
    ],
};

/// Jacira, Combat Instructor: a lean, quick fighter with twin braids and raptor-eye paint, in a
/// hunter's jerkin with guardian armbands.
const INSTRUCTOR: Spec = Spec {
    preset: "adventurer",
    body: &[
        ("height", 46),
        ("mass", 44),
        ("muscle", 64),
        ("shoulders", 50),
        ("legs", 58),
    ],
    face: &[
        ("age", 36),
        ("jaw", 48),
        ("cheekbones", 66),
        ("expression", 52),
    ],
    face_shape: "angular",
    skin: "copper",
    eyes: "amber",
    hair: ("twin_braids", "black"),
    beard: "none",
    brows: "angled",
    wrinkles: 12,
    scar: "brow_cut",
    paint: "raptor_eyes",
    tattoo: "raptor_track",
    wear: &[
        (1, 7, "jenipapo"),
        (3, 22, "urucum"),
        (4, 10, "natural"),
        (5, 9, "jenipapo"),
        (6, 11, "natural"),
        (7, 5, "urucum"),
    ],
};

/// Caiubi, Duel Organizer: a talkative herald in a guardian vestment and headdress, with a
/// spyglass at the belt to watch the sand.
const ORGANIZER: Spec = Spec {
    preset: "explorer",
    body: &[("height", 54), ("mass", 52), ("muscle", 48), ("belly", 54)],
    face: &[("age", 48), ("expression", 72), ("brow_height", 56)],
    face_shape: "oval",
    skin: "cinnamon",
    eyes: "brown",
    hair: ("shaved_sides_braid", "dark_brown"),
    beard: "mustache_chin",
    brows: "soft_arch",
    wrinkles: 28,
    scar: "none",
    paint: "star_trail",
    tattoo: "crossing_stars",
    wear: &[
        (0, 20, "sol"),
        (1, 18, "anil"),
        (5, 2, "natural"),
        (6, 3, "natural"),
        (7, 23, "sol"),
        (13, 46, "natural"),
    ],
};

/// The arena staff look of `npc`, if it is one of them.
pub(super) fn look(c: &AppearanceCatalog, npc: &str) -> Option<NpcLook> {
    let spec = match npc {
        "resident-arena-master" => &MASTER,
        "resident-arena-instructor" => &INSTRUCTOR,
        "resident-arena-duels" => &ORGANIZER,
        _ => return None,
    };
    Some(build(c, spec))
}

#[cfg(test)]
mod tests {
    //! ADR-0070: every arena resident wears a valid creator recipe and only known pieces.

    use super::*;
    use crate::appearance::catalog::catalog;
    use tbg_world_core::CharacterAppearance;

    #[test]
    fn adr0070_arena_staff_wear_valid_creator_recipes() {
        let c = catalog();
        let limits = c.limits();
        for id in [
            "resident-arena-master",
            "resident-arena-instructor",
            "resident-arena-duels",
        ] {
            let look = look(c, id).unwrap_or_else(|| panic!("{id} has a look"));
            let hex = look.recipe.to_hex();
            assert_eq!(
                CharacterAppearance::from_hex(&hex, &limits),
                Ok(look.recipe),
                "{id}"
            );
            assert!(look.attire.visible(), "{id} is dressed");
            for spec in [&MASTER, &INSTRUCTOR, &ORGANIZER] {
                for &(slot, visual, _) in spec.wear {
                    let item = crate::appearance::wear::wear_catalog()
                        .visual(visual)
                        .unwrap_or_else(|| panic!("wear visual {visual}"));
                    assert!(item.slots().contains(&slot), "{} in slot {slot}", item.id);
                }
            }
        }
        assert!(look(c, "resident-explorer-bank").is_none());
    }
}
