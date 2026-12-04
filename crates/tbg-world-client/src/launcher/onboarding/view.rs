//! The onboarding choice pages: explorer, starter dinosaur, starter weapon and confirmation.

use super::{looks, offer::offer, text};
use crate::{
    frontier_ui,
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
    assets: &AssetServer,
) {
    let next = match form.page {
        Page::OnboardExplorer => explorer(c, body, form, l, f, assets),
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
            "This choice is permanent: your explorer cannot be changed later.",
            "Esta escolha é permanente: seu explorador não poderá ser trocado depois.",
        ),
        14.,
        GOLD,
        f,
    );
}
fn continue_label(l: Locale) -> &'static str {
    w(l, "Continue", "Continuar")
}

fn explorer(
    c: &mut Commands,
    p: Entity,
    form: &Form,
    l: Locale,
    f: &UiFont,
    assets: &AssetServer,
) -> &'static str {
    for (i, look) in LOOKS.iter().enumerate() {
        let selected = i == form.appearance;
        let card = card(c, p, Choice::Look(i), selected);
        let portrait = assets.load(format!("ui/roster/{}_portrait.png", look.0));
        choice_contents(
            c,
            card,
            selected,
            w(l, look.1, look.2),
            looks::description(look.0, l),
            Some(portrait),
            f,
        );
    }
    permanent(c, p, l, f);
    continue_label(l)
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
        let portrait =
            (mount.key == "starter-mount").then(|| assets.load("ui/icons/raptor_forest.png"));
        let details = mount.max_hp.map_or_else(String::new, |hp| {
            format!("{}  {hp}", w(l, "Base HP", "Vida base"))
        });
        choice_contents(
            c,
            card,
            selected,
            &text::name(&mount.key, l),
            &details,
            portrait,
            f,
        );
    }
    label(
        c,
        p,
        w(
            l,
            "Your dinosaur's genes are generated once by the server when you confirm.",
            "Os genes do seu dinossauro são gerados uma única vez pelo servidor ao confirmar.",
        ),
        14.,
        GOLD,
        f,
    );
    continue_label(l)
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
        let icon =
            (weapon.key == "arco-explorador").then(|| assets.load("ui/icons/arco_explorador.png"));
        let details = match (weapon.damage_hp, weapon.range_cm) {
            (Some(damage), Some(range)) => {
                let range = text::hundredths(u32::try_from(range).unwrap_or(0), l);
                format!(
                    "{} {damage}   ·   {} {range} m",
                    w(l, "Damage", "Dano"),
                    w(l, "Range", "Alcance")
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
            icon,
            f,
        );
    }
    continue_label(l)
}

fn choice_contents(
    c: &mut Commands,
    card: Entity,
    selected: bool,
    title: &str,
    detail: &str,
    portrait: Option<Handle<Image>>,
    f: &UiFont,
) {
    if let Some(portrait) = portrait {
        c.spawn((
            ImageNode::new(portrait),
            Node {
                width: px(54),
                height: px(54),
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
    label(
        c,
        copy,
        title,
        17.,
        if selected { GOLD_BRIGHT } else { INK },
        f,
    );
    if !detail.is_empty() {
        label(c, copy, detail, 14., MUTED, f);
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
