//! The onboarding choice pages: explorer, starter dinosaur, starter weapon and confirmation.

use super::{looks, offer::offer, text};
use crate::{
    game::i18n::{Locale, UiFont},
    launcher::{
        Choice,
        account::wording as w,
        components::*,
        form::{Form, LOOKS, Page},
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
) {
    let next = match form.page {
        Page::OnboardExplorer => explorer(c, body, form, l, f),
        Page::OnboardMount => mounts(c, body, form, l, f),
        Page::OnboardWeapon => weapons(c, body, form, l, f),
        Page::OnboardConfirm => confirm(c, body, form, l, f, busy),
        Page::OnboardReceipt => super::receipt_view::draw(c, body, form, l, f),
        _ => return,
    };
    // Input is ignored while a request is in flight; the button shows it as inactive.
    button(c, body, Choice::Submit, next, !busy, f);
    if form.page != Page::OnboardReceipt {
        let r = row(c, body);
        button(
            c,
            r,
            Choice::Back,
            w(l, "Back  [Esc]", "Voltar  [Esc]"),
            false,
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
            "This choice is permanent: your explorer cannot be changed later.",
            "Esta escolha é permanente: seu explorador não poderá ser trocado depois.",
        ),
        13.,
        GOLD,
        f,
    );
}
fn continue_label(l: Locale) -> &'static str {
    w(l, "Continue", "Continuar")
}

fn explorer(c: &mut Commands, p: Entity, form: &Form, l: Locale, f: &UiFont) -> &'static str {
    for (i, look) in LOOKS.iter().enumerate() {
        let card = card(c, p, Choice::Look(i), i == form.appearance);
        label(c, card, w(l, look.1, look.2), 16., INK, f);
        label(c, card, looks::description(look.0, l), 12., MUTED, f);
    }
    permanent(c, p, l, f);
    continue_label(l)
}

fn mounts(c: &mut Commands, p: Entity, form: &Form, l: Locale, f: &UiFont) -> &'static str {
    let offer = offer();
    if offer.mounts.is_empty() {
        unavailable(c, p, l, f);
    }
    for (i, mount) in offer.mounts.iter().enumerate() {
        let card = card(c, p, Choice::Mount(i), i == form.onboarding.mount);
        label(c, card, &text::name(&mount.key, l), 16., INK, f);
        let hp = mount
            .max_hp
            .map_or_else(|| "—".to_owned(), |hp| hp.to_string());
        let line = format!("{}  {hp}", w(l, "Base HP", "Vida base"));
        label(c, card, &line, 12., MUTED, f);
    }
    label(
        c,
        p,
        w(
            l,
            "Your dinosaur's genes are generated once by the server when you confirm.",
            "Os genes do seu dinossauro são gerados uma única vez pelo servidor ao confirmar.",
        ),
        13.,
        GOLD,
        f,
    );
    continue_label(l)
}

fn weapons(c: &mut Commands, p: Entity, form: &Form, l: Locale, f: &UiFont) -> &'static str {
    let offer = offer();
    if offer.weapons.is_empty() {
        unavailable(c, p, l, f);
    }
    for (i, weapon) in offer.weapons.iter().enumerate() {
        let card = card(c, p, Choice::Weapon(i), i == form.onboarding.weapon);
        label(c, card, &text::name(&weapon.key, l), 16., INK, f);
        if let (Some(damage), Some(range)) = (weapon.damage_hp, weapon.range_cm) {
            let range = text::hundredths(u32::try_from(range).unwrap_or(0), l);
            let line = format!(
                "{} {damage}   ·   {} {range} m",
                w(l, "Damage", "Dano"),
                w(l, "Range", "Alcance")
            );
            label(c, card, &line, 12., MUTED, f);
        }
    }
    continue_label(l)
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
    let look = LOOKS.get(form.appearance).unwrap_or(&LOOKS[0]);
    let pick = |key: Option<&String>| key.map_or_else(|| "—".to_owned(), |k| text::name(k, l));
    let mount = offer.mounts.get(form.onboarding.mount).map(|m| &m.key);
    let weapon = offer.weapons.get(form.onboarding.weapon).map(|w| &w.key);
    for (caption, value) in [
        (
            w(l, "Explorer", "Explorador"),
            w(l, look.1, look.2).to_owned(),
        ),
        (w(l, "Dinosaur", "Dinossauro"), pick(mount)),
        (w(l, "Weapon", "Arma"), pick(weapon)),
    ] {
        let r = row(c, p);
        label(c, r, caption, 13., MUTED, f);
        label(c, r, &value, 16., INK, f);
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
