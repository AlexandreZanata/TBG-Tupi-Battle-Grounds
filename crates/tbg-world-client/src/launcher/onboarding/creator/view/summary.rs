//! The confirmation tab: a summary of the look and what stays permanent.

use bevy::prelude::*;

use super::{
    super::{edit::Feature, names, permanence::permanence, state::CreatorMode},
    pages::Ctx,
};
use crate::launcher::{
    account::wording as w,
    components::{GOLD, INK, MUTED, label, notice, row},
};

pub(super) fn draw(c: &mut Commands, p: Entity, x: &Ctx) {
    for (caption, value) in lines(x) {
        let line = row(c, p);
        let caption = label(c, line, caption, 13., MUTED, x.f);
        c.entity(caption).insert(Node {
            width: percent(36),
            flex_shrink: 0.,
            ..default()
        });
        label(c, line, &value, 15., INK, x.f);
    }
    notices(c, p, x);
}

fn lines(x: &Ctx) -> Vec<(&'static str, String)> {
    let creator = x.creator;
    let recipe = creator.recipe();
    let l = x.l;
    let pick = |feature| names::chosen(feature, recipe, l).to_owned();
    let mut lines = vec![
        (
            w(l, "Starting look", "Ponto de partida"),
            names::preset_name(creator, l).to_owned(),
        ),
        (
            w(l, "Body frame", "Estrutura corporal"),
            names::frame(recipe.frame, l).to_owned(),
        ),
        (w(l, "Height", "Altura"), names::height(recipe, l)),
    ];
    for feature in [
        Feature::FaceShape,
        Feature::SkinTone,
        Feature::EyeColor,
        Feature::HairStyle,
        Feature::HairColor,
        Feature::Beard,
        Feature::Brow,
        Feature::Scar,
        Feature::Paint,
        Feature::Tattoo,
    ] {
        lines.push((names::feature(feature, l), pick(feature)));
    }
    lines.push((
        w(l, "Freckles · wrinkles", "Sardas · rugas"),
        format!("{} · {}", recipe.freckles, recipe.wrinkles),
    ));
    lines
}

fn notices(c: &mut Commands, p: Entity, x: &Ctx) {
    let lists = permanence();
    let mut permanent = w(
        x.l,
        "Body and face are permanent",
        "Corpo e rosto são permanentes",
    )
    .to_owned();
    if !lists.permanent.is_empty() {
        permanent = format!("{permanent}: {}", names::parts(&lists.permanent, x.l));
    }
    notice(c, p, &format!("{permanent}."), GOLD, x.f);
    if !lists.groomable.is_empty() {
        let later = format!(
            "{} {}.",
            w(
                x.l,
                "May change later at a barber:",
                "Poderão mudar depois numa barbearia:"
            ),
            names::parts(&lists.groomable, x.l)
        );
        notice(c, p, &later, MUTED, x.f);
    }
    if x.creator.mode == CreatorMode::LegacyOnce {
        label(
            c,
            p,
            w(
                x.l,
                "This one-time customization changes only your look: gear, dinosaurs, coins and progress stay as they are.",
                "Esta personalização única muda apenas a aparência: equipamento, dinossauros, moedas e progresso continuam como estão.",
            ),
            13.,
            MUTED,
            x.f,
        );
    }
}
