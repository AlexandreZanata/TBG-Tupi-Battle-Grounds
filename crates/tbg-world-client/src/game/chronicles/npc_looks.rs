//! Character Creator looks for quest NPCs (`ADR-0067` §3): a client-side table keyed by resident id
//! that dresses the parametric human with a recipe and worn pieces, instead of a legacy roster
//! model. Presentation only; region JSON keeps naming the NPC, its counter and its fallback model.

use tbg_world_core::{
    CharacterAppearance,
    appearance::{BODY_SLIDER_NAMES, FACE_SLIDER_NAMES},
};

use crate::appearance::{
    Attire,
    catalog::{AppearanceCatalog, catalog},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) struct NpcLook {
    pub recipe: CharacterAppearance,
    pub attire: Attire,
    /// Bows to a visitor when the counter opens.
    pub greets: bool,
}

fn index<T>(items: &[T], id: &str, key: impl Fn(&T) -> &str) -> u8 {
    items
        .iter()
        .position(|item| key(item) == id)
        .and_then(|i| u8::try_from(i).ok())
        .unwrap_or(0)
}

fn set(sliders: &mut [u8], names: &[&str], name: &str, value: u8) {
    if let Some(at) = names.iter().position(|n| *n == name) {
        sliders[at] = value;
    }
}

/// Aruan, Master of Apprentices: a lean elder of the river peoples, white braid and long beard,
/// ochre river line and braided-river tattoo, in a herbalist coat under a guardian mantle.
fn aruan(c: &AppearanceCatalog) -> NpcLook {
    let explorer = c
        .presets
        .iter()
        .position(|p| p.id == "explorer")
        .unwrap_or(0);
    let mut recipe = c.preset(explorer);
    for (name, value) in [
        ("height", 46),
        ("mass", 44),
        ("fat", 38),
        ("muscle", 44),
        ("shoulders", 48),
        ("belly", 52),
        ("neck", 46),
    ] {
        set(&mut recipe.body, &BODY_SLIDER_NAMES, name, value);
    }
    for (name, value) in [
        ("age", 92),
        ("cheekbones", 62),
        ("jaw", 56),
        ("expression", 64),
        ("brow_height", 46),
    ] {
        set(&mut recipe.face, &FACE_SLIDER_NAMES, name, value);
    }
    recipe.face_shape = index(&c.face_shapes, "long", |s| &s.id);
    recipe.skin_tone = index(&c.skin_tones, "cedar", |s| &s.id);
    recipe.eye_color = index(&c.eye_colors, "dark_brown", |s| &s.id);
    recipe.hair_style = index(&c.hair_styles, "single_braid", |s| &s.id);
    recipe.hair_color = index(&c.hair_colors, "white", |s| &s.id);
    recipe.beard_style = index(&c.beard_styles, "long", |s| &s.id);
    recipe.brow_style = index(&c.brow_styles, "bushy", |s| &s.id);
    recipe.wrinkles = 86;
    recipe.freckles = 6;
    recipe.paint = index(&c.paints, "river_line_ochre", |s| &s.id);
    recipe.tattoo = index(&c.tattoos, "braided_river", |s| &s.id);
    let earth = index(&c.dyes, "barro", |s| &s.id);
    let natural = index(&c.dyes, "natural", |s| &s.id);
    // (slot, visual, dye): chest, legs, feet, waist, back and amulet of the shipped wear catalog.
    let attire = Attire::from_pieces([
        (1, 13, earth),
        (5, 2, natural),
        (6, 3, natural),
        (7, 15, natural),
        (8, 19, earth),
        (10, 17, natural),
    ]);
    NpcLook {
        recipe,
        attire,
        greets: true,
    }
}

/// The Character Creator look of a resident, if it has one.
pub(in crate::game) fn look(npc: &str) -> Option<NpcLook> {
    match npc {
        "resident-aruan" => Some(aruan(catalog())),
        _ => super::arena_looks::look(catalog(), npc),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR-0067 §3: Aruan's look is a valid recipe that survives the wire encoding.
    #[test]
    fn adr0067_aruan_wears_a_valid_creator_recipe() {
        let aruan = look("resident-aruan").expect("Aruan has a look");
        let limits = catalog().limits();
        let hex = aruan.recipe.to_hex();
        assert_eq!(
            CharacterAppearance::from_hex(&hex, &limits),
            Ok(aruan.recipe)
        );
        assert!(aruan.attire.visible());
        assert!(look("resident-explorer-bank").is_none());
    }
}
