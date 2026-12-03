//! The onboarding result: the starter dinosaur's registry, genes, quality, rarity and stats.

use super::{Receipt, text};
use crate::{
    game::i18n::{Locale, UiFont},
    launcher::{
        account::wording as w,
        components::*,
        form::{Form, LOOKS},
    },
};
use bevy::prelude::*;

const GENE_TRACK: Color = Color::srgb(0.18, 0.15, 0.12);
const GENE_FILL: Color = Color::srgb(0.50, 0.74, 0.56);

/// Draw the receipt; returns the caption of the button that continues to the session page.
pub(super) fn draw(
    c: &mut Commands,
    p: Entity,
    form: &Form,
    l: Locale,
    f: &UiFont,
) -> &'static str {
    if let Some(receipt) = &form.onboarding.receipt {
        identity(c, p, receipt, l, f);
        for (name, value) in text::genes(l).into_iter().zip(receipt.genes) {
            gene(c, p, name, value, f);
        }
        stats(c, p, receipt, l, f);
    }
    w(l, "Continue", "Continuar")
}

fn identity(c: &mut Commands, p: Entity, r: &Receipt, l: Locale, f: &UiFont) {
    let registry = format!("{} #{}", w(l, "Registry", "Registro"), r.instance);
    label(c, p, &registry, 13., GOLD, f);
    let head = row(c, p);
    label(c, head, &text::name(&r.mount, l), 20., INK, f);
    label(
        c,
        head,
        text::rarity(r.rarity, l),
        16.,
        text::rarity_color(r.rarity),
        f,
    );
    let quality = format!(
        "{}  {}%",
        w(l, "Genetic quality", "Qualidade genética"),
        text::hundredths(u32::from(r.quality_bps), l)
    );
    label(c, p, &quality, 14., INK, f);
}

fn gene(c: &mut Commands, p: Entity, name: &str, value: u8, f: &UiFont) {
    let line = c
        .spawn((
            Node {
                width: percent(100),
                column_gap: px(8),
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(p),
        ))
        .id();
    let caption = label(c, line, name, 13., INK, f);
    c.entity(caption).insert(Node {
        width: px(104),
        flex_shrink: 0.,
        ..default()
    });
    let track = c
        .spawn((
            Node {
                flex_grow: 1.,
                height: px(8),
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(GENE_TRACK),
            ChildOf(line),
        ))
        .id();
    c.spawn((
        Node {
            width: percent(f32::from(value.min(100))),
            height: percent(100),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        },
        BackgroundColor(GENE_FILL),
        ChildOf(track),
    ));
    let number = label(c, line, &value.to_string(), 13., MUTED, f);
    c.entity(number).insert(Node {
        width: px(30),
        flex_shrink: 0.,
        ..default()
    });
}

fn stats(c: &mut Commands, p: Entity, r: &Receipt, l: Locale, f: &UiFont) {
    // The step is applied once per simulation tick; centimetres per second read as m/s.
    let speed = text::hundredths(
        r.step_cm.saturating_mul(tbg_world_core::TICKS_PER_SECOND),
        l,
    );
    for line in [
        [
            (w(l, "Level", "Nível"), r.level.to_string()),
            (w(l, "HP", "Vida"), r.max_hp.to_string()),
            (w(l, "Natural damage", "Dano natural"), r.damage.to_string()),
        ],
        [
            (w(l, "Armor", "Armadura"), r.defense.to_string()),
            (w(l, "Speed", "Velocidade"), format!("{speed} m/s")),
            (w(l, "Weapon", "Arma"), text::name(&r.weapon, l)),
        ],
    ] {
        let line_row = row(c, p);
        for (caption, value) in line {
            label(c, line_row, caption, 12., MUTED, f);
            label(c, line_row, &value, 14., INK, f);
        }
    }
    if let Some(look) = r.appearance.and_then(|i| LOOKS.get(i)) {
        let explorer = format!(
            "{}  {}",
            w(l, "Explorer", "Explorador"),
            w(l, look.1, look.2)
        );
        label(c, p, &explorer, 13., MUTED, f);
    }
}
