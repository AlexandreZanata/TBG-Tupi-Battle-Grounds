//! The onboarding choice pages: explorer creator, starter dinosaur, starter weapon and confirmation.

use super::{creator, offer::offer, text};
use crate::{
    frontier_ui,
    game::i18n::{Locale, UiFont},
    launcher::{
        Choice,
        account::wording as w,
        components::*,
        form::{Form, Page},
    },
};
use bevy::prelude::*;

pub(in crate::launcher) fn draw(
    c: &mut Commands,
    body: Entity,
    form: &Form,
    l: Locale,
    f: &UiFont,
    busy: bool,
    assets: &AssetServer,
) {
    let next = match form.page {
        Page::OnboardExplorer => creator::view::draw(c, body, form, l, f),
        Page::OnboardMount => mounts(c, body, form, l, f, assets),
        Page::OnboardWeapon => weapons(c, body, form, l, f, assets),
        Page::OnboardConfirm => confirm(c, body, form, l, f, busy),
        Page::OnboardReceipt => super::receipt_view::draw(c, body, form, l, f),
        _ => return,
    };
    // Input is ignored while a request is in flight; the button shows it as inactive.
    if busy {
        button(c, body, Choice::Submit, next, false, f);
    } else {
        primary(c, body, Choice::Submit, next, f);
    }
    if form.page != Page::OnboardReceipt {
        let r = row(c, body);
        link(
            c,
            r,
            Choice::Back,
            w(l, "‹ Back  [Esc]", "‹ Voltar  [Esc]"),
            f,
        );
    }
}

fn permanent(c: &mut Commands, p: Entity, l: Locale, f: &UiFont) {
    label(
        c,
        p,
        w(
            l,
            "Confirming creates your explorer once: body and face cannot be changed later.",
            "Ao confirmar, seu explorador é criado uma única vez: corpo e rosto não poderão ser trocados depois.",
        ),
        14.,
        GOLD,
        f,
    );
}
fn continue_label(l: Locale) -> &'static str {
    w(l, "Continue", "Continuar")
}

fn mounts(
    c: &mut Commands,
    p: Entity,
    form: &Form,
    l: Locale,
    f: &UiFont,
    assets: &AssetServer,
) -> &'static str {
    let offer = offer();
    if offer.mounts.is_empty() {
        unavailable(c, p, l, f);
    }
    for (i, mount) in offer.mounts.iter().enumerate() {
        let selected = i == form.onboarding.mount;
        let card = card(c, p, Choice::Mount(i), selected);
        let stats = format!(
            "{} {}  ·  {} {}  ·  {} {}  ·  {} m/s",
            w(l, "HP", "Vida"),
            mount.max_hp.unwrap_or(0),
            w(l, "Damage", "Dano"),
            mount.damage_hp,
            w(l, "Defense", "Defesa"),
            mount.defense,
            text::hundredths(u32::try_from(mount.step_cm * 20).unwrap_or(0), l),
        );
        choice_contents(
            c,
            card,
            selected,
            &text::name(&mount.key, l),
            &stats,
            text::path(&mount.key, l),
            text::portrait(&mount.key).map(|path| assets.load(path)),
            f,
        );
    }
    label(
        c,
        p,
        w(
            l,
            "No genes or rarity yet: the server generates your dinosaur's genetics once, after you confirm.",
            "Ainda sem genes nem raridade: o servidor gera a genética do seu dinossauro uma única vez, após a confirmação.",
        ),
        14.,
        GOLD,
        f,
    );
    turn_hint(c, p, l, f);
    continue_label(l)
}

/// The stage beside the cards can be turned and zoomed (ADR-0049).
fn turn_hint(c: &mut Commands, p: Entity, l: Locale, f: &UiFont) {
    label(
        c,
        p,
        w(
            l,
            "Drag the stage to turn it; the mouse wheel zooms.",
            "Arraste o palco para girar; a roda do mouse aproxima.",
        ),
        13.,
        MUTED,
        f,
    );
}

fn weapons(
    c: &mut Commands,
    p: Entity,
    form: &Form,
    l: Locale,
    f: &UiFont,
    assets: &AssetServer,
) -> &'static str {
    let offer = offer();
    if offer.weapons.is_empty() {
        unavailable(c, p, l, f);
    }
    for (i, weapon) in offer.weapons.iter().enumerate() {
        let selected = i == form.onboarding.weapon;
        let card = card(c, p, Choice::Weapon(i), selected);
        let details = match (weapon.damage_hp, weapon.range_cm, weapon.cooldown_ticks) {
            (Some(damage), Some(range), Some(cooldown)) => {
                let range = text::hundredths(u32::try_from(range).unwrap_or(0), l);
                // Ticks are 20 Hz: hundredths of a second are ticks × 5.
                let seconds = text::hundredths(u32::from(cooldown) * 5, l);
                let per_second =
                    text::hundredths(u32::from(damage) * 2_000 / u32::from(cooldown.max(1)), l);
                format!(
                    "{} {damage}  ·  {} {range} m  ·  {seconds} s  ·  {per_second} {}",
                    w(l, "Damage", "Dano"),
                    w(l, "Range", "Alcance"),
                    w(l, "HP/s", "HP/s"),
                )
            }
            _ => String::new(),
        };
        choice_contents(
            c,
            card,
            selected,
            &text::name(&weapon.key, l),
            &details,
            text::path(&weapon.key, l),
            text::portrait(&weapon.key).map(|path| assets.load(path)),
            f,
        );
    }
    turn_hint(c, p, l, f);
    continue_label(l)
}

#[allow(clippy::too_many_arguments)]
fn choice_contents(
    c: &mut Commands,
    card: Entity,
    selected: bool,
    title: &str,
    detail: &str,
    path: Option<(&str, &str, &str)>,
    portrait: Option<Handle<Image>>,
    f: &UiFont,
) {
    if let Some(portrait) = portrait {
        c.spawn((
            ImageNode::new(portrait),
            Node {
                width: px(64),
                height: px(64),
                border: UiRect::all(px(1)),
                border_radius: frontier_ui::small_radius(),
                flex_shrink: 0.,
                ..default()
            },
            BackgroundColor(FIELD),
            BorderColor::all(if selected { GOLD } else { BORDER }),
            ChildOf(card),
        ));
    }
    let copy = c
        .spawn((
            Node {
                min_width: px(0),
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                ..default()
            },
            ChildOf(card),
        ))
        .id();
    let title = match path {
        Some((epithet, specialty, _)) if !epithet.is_empty() => {
            format!("{title} — {epithet}  ·  {specialty}")
        }
        Some((_, specialty, _)) => format!("{title}  ·  {specialty}"),
        None => title.to_owned(),
    };
    label(
        c,
        copy,
        &title,
        17.,
        if selected { GOLD_BRIGHT } else { INK },
        f,
    );
    if !detail.is_empty() {
        label(c, copy, detail, 14., if selected { INK } else { MUTED }, f);
    }
    if let Some((_, _, description)) = path {
        label(c, copy, description, 13., MUTED, f);
    }
    if selected {
        let check = label(c, card, "●", 16., GOLD_BRIGHT, f);
        c.entity(check).insert(Node {
            align_self: AlignSelf::FlexStart,
            flex_shrink: 0.,
            ..default()
        });
    }
}

fn confirm(
    c: &mut Commands,
    p: Entity,
    form: &Form,
    l: Locale,
    f: &UiFont,
    busy: bool,
) -> &'static str {
    let offer = offer();
    let explorer = &form.onboarding.creator;
    let pick = |key: Option<&String>| key.map_or_else(|| "—".to_owned(), |k| text::name(k, l));
    let mount = offer.mounts.get(form.onboarding.mount).map(|m| &m.key);
    let weapon = offer.weapons.get(form.onboarding.weapon).map(|w| &w.key);
    for (caption, value) in [
        (
            w(l, "Explorer", "Explorador"),
            format!(
                "{}  ·  {}",
                creator::preset_name(explorer, l),
                creator::height(explorer.recipe(), l)
            ),
        ),
        (w(l, "Dinosaur", "Dinossauro"), pick(mount)),
        (w(l, "Weapon", "Arma"), pick(weapon)),
    ] {
        let r = row(c, p);
        label(c, r, caption, 14., MUTED, f);
        label(c, r, &value, 17., INK, f);
    }
    permanent(c, p, l, f);
    if busy {
        w(l, "Creating your explorer…", "Criando seu explorador…")
    } else {
        w(l, "Confirm and create", "Confirmar e criar")
    }
}

fn unavailable(c: &mut Commands, p: Entity, l: Locale, f: &UiFont) {
    label(
        c,
        p,
        w(
            l,
            "No starter is available in this client. Update the game and try again.",
            "Nenhuma opção inicial está disponível neste cliente. Atualize o jogo e tente novamente.",
        ),
        13.,
        MUTED,
        f,
    );
}
