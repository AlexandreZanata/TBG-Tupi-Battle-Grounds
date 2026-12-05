//! ECO04 armoury tabs: craft one individual weapon with its profile, upgrade a carried weapon
//! (current and next level side by side) and repair it (durability before and after). Every
//! number is the authority's last view; the request names the weapon by its instance.
use super::{Mode, WorkshopButton, WorkshopUi, held, layout, text};
use crate::game::{
    counter_kit::{BAD, CARD, GOLD, GOOD, MUTED, PAPER, Ui},
    hunter_bag::{item_icon, item_notes, item_title, tr},
    i18n::Locale,
    mount_profile::WEAPONS,
};
use bevy::prelude::*;
use tbg_world_protocol::{CraftGood, CraftView, ServiceQuote, WeaponCard, WeaponStats};

/// The model thumbnail keeps its 2.8:1 image aspect ratio inside the trade card.
pub(super) fn render(ui: &mut Ui, parent: Entity, weapon_id: u8, width: f32, inset: f32) {
    let Some(weapon) = WEAPONS.get(usize::from(weapon_id)) else {
        return;
    };
    let height = (width - 2. * inset) / 2.8 + 2. * inset;
    ui.trade_image_rect(parent, weapon.profile_path, width, height, inset);
}

/// Seconds from 20 Hz ticks, with the locale's decimal mark.
pub(in crate::game) fn seconds(l: Locale, ticks: u16) -> String {
    let text = format!("{:.1} s", f32::from(ticks) / 20.);
    if l == Locale::PtBr {
        text.replace('.', ",")
    } else {
        text
    }
}

/// A range: whole metres as they are, anything else with one decimal ("7,5 m"), so a
/// 7.5 m weapon never reads as 8 m.
pub(in crate::game) fn metres(l: Locale, range_cm: i64) -> String {
    let text = if range_cm % 100 == 0 {
        format!("{} m", range_cm / 100)
    } else {
        format!("{:.1} m", range_cm as f32 / 100.)
    };
    if l == Locale::PtBr {
        text.replace('.', ",")
    } else {
        text
    }
}

/// "Dano 10 · Alcance 14 m · Cadência 1,1 s · Recarga 0,7 s".
pub(super) fn profile(l: Locale, s: &WeaponStats) -> String {
    format!(
        "{} {}  ·  {} {}  ·  {} {}  ·  {} {}",
        tr(l, "Dano", "Damage"),
        s.damage,
        tr(l, "Alcance", "Range"),
        metres(l, i64::from(s.range_cm)),
        tr(l, "Cadência", "Cadence"),
        seconds(l, s.cooldown_ticks),
        tr(l, "Recarga", "Reload"),
        seconds(l, s.reload_ticks),
    )
}

/// A durability bar: green, amber when worn, red and labelled when broken.
pub(super) fn wear(ui: &mut Ui, parent: Entity, durability: u16, max: u16, width: f32) {
    let row = ui.row(parent, 6.);
    let track = ui.node(
        row,
        Node {
            width: px(width),
            height: px(6),
            ..default()
        },
        CARD,
    );
    let share = f32::from(durability) / f32::from(max.max(1));
    let color = match share {
        s if s <= 0. => BAD,
        s if s < 0.3 => Color::srgb(0.93, 0.66, 0.3),
        _ => GOOD,
    };
    ui.node(
        track,
        Node {
            width: percent(share * 100.),
            height: percent(100),
            ..default()
        },
        color,
    );
    let caption = if durability == 0 {
        format!("{}  ·  0/{max}", tr(ui.l, "Quebrada", "Broken"))
    } else {
        format!("{durability}/{max}")
    };
    ui.label(row, caption, 11., if durability == 0 { BAD } else { MUTED });
}

fn title(l: Locale, card: &WeaponCard) -> String {
    let name = item_title(l, &card.item_id);
    if card.upgrade == 0 {
        name.to_owned()
    } else {
        format!("{name} +{}", card.upgrade)
    }
}

pub(super) fn needs(ui: &mut Ui, parent: Entity, view: &CraftView, goods: &[CraftGood]) {
    let l = ui.l;
    if goods.is_empty() {
        let none = tr(l, "Sem materiais", "No materials");
        ui.label(parent, none, 12., GOOD);
    }
    for g in goods {
        let have = held(view, &g.item_id);
        let row = ui.row(parent, 8.);
        ui.trade_image(row, item_icon(&g.item_id), 38., 2.);
        let short = g.quantity.saturating_sub(have);
        let mut caption = format!(
            "{} × {}  ·  {} {have}",
            g.quantity,
            item_title(l, &g.item_id),
            tr(l, "na bolsa", "in bag")
        );
        if short > 0 {
            caption.push_str(&format!("  ·  {} {short}", tr(l, "faltam", "missing")));
        }
        ui.label(row, caption, 12., if short > 0 { BAD } else { PAPER });
    }
}

pub(super) fn price(l: Locale, cost: u32) -> String {
    if cost == 0 {
        tr(l, "sem custo", "no cost").to_owned()
    } else {
        format!("{cost} TC")
    }
}

/// The weapon recipe's product: model render, description, profile and durability.
pub(super) fn forge_detail(
    ui: &mut Ui,
    parent: Entity,
    state: &WorkshopUi,
    view: &CraftView,
    pending: bool,
) {
    let l = ui.l;
    let Some(recipe) = view
        .recipes
        .get(usize::from(state.selected()))
        .filter(|r| state.mode.lists(r, true))
    else {
        ui.label(
            parent,
            tr(l, "Escolha uma arma.", "Choose a weapon."),
            13.,
            MUTED,
        );
        return;
    };
    let product = &recipe.output.item_id;
    let weapon = WEAPONS.iter().find(|w| w.asset_id == product.as_str());
    if let Some(w) = weapon {
        render(ui, parent, w.id, 248., 6.);
    }
    ui.label(parent, item_title(l, product), 17., GOLD);
    if let (Some(about), _) = item_notes(l, product) {
        ui.label(parent, about, 12., PAPER);
    }
    if let Some(stats) = &recipe.stats {
        ui.label(parent, profile(l, stats), 12., MUTED);
        let full = format!(
            "{} {}",
            tr(l, "Durabilidade", "Durability"),
            recipe.max_durability
        );
        ui.label(parent, full, 12., MUTED);
    }
    if let Some(why) = text::status(l, recipe.status) {
        ui.label(parent, why, 13., BAD);
    }
    ui.label(parent, tr(l, "Ingredientes", "Ingredients"), 12., MUTED);
    needs(ui, parent, view, &recipe.inputs);
    let result = format!(
        "{}: 1 × {}  ·  {}",
        tr(l, "Resultado", "Result"),
        item_title(l, product),
        price(l, recipe.cost)
    );
    ui.label(parent, result, 14., GOLD);
    let ready = !pending && state.limit(view) > 0 && view.wallet >= u64::from(recipe.cost);
    let caption = tr(l, "Fabricar", "Craft");
    ui.button(
        parent,
        caption,
        ready.then_some(WorkshopButton::Confirm),
        ready,
    );
    let note = tr(
        l,
        "Cada arma é única. Com o cinto cheio, ela vai para o seu cofre no banco.",
        "Each weapon is unique. With a full belt it goes to your bank vault.",
    );
    ui.label(parent, note, 11., MUTED);
}

/// The carried weapons the open tab can serve, with what the service would do.
pub(super) fn weapons(ui: &mut Ui, parent: Entity, state: &WorkshopUi, view: &CraftView) {
    let l = ui.l;
    if view.services.is_empty() {
        let none = tr(
            l,
            "Nenhuma arma no cinto. Retire uma do banco para aprimorar ou reparar.",
            "No weapon on your belt. Take one from the bank to upgrade or repair it.",
        );
        ui.label(parent, none, 13., MUTED);
    }
    for (i, offer) in view.services.iter().enumerate() {
        let on = i == usize::from(state.weapon);
        let line = ui.line(parent, WorkshopButton::Weapon(i as u8), on);
        let left = ui.row(line, 8.);
        render(ui, left, offer.weapon.weapon_id, 102., 3.);
        let names = ui.col(left, 2., Val::Auto);
        ui.label(names, title(l, &offer.weapon), 14., PAPER);
        wear(
            ui,
            names,
            offer.weapon.durability,
            offer.weapon.max_durability,
            90.,
        );
        let quote = if state.mode == Mode::Upgrade {
            &offer.upgrade
        } else {
            &offer.repair
        };
        let state_caption = match (quote, state.mode) {
            (Some(q), _) => price(l, q.cost),
            (None, Mode::Upgrade) => tr(l, "Nível máximo", "Highest level").to_owned(),
            (None, _) => tr(l, "Completa", "Full").to_owned(),
        };
        ui.label(
            line,
            state_caption,
            12.,
            if quote.is_some() { GOLD } else { MUTED },
        );
    }
    let away = tr(
        l,
        "Armas guardadas no banco precisam voltar ao cinto antes do serviço.",
        "Weapons stored in the bank must return to your belt first.",
    );
    ui.label(parent, away, 11., MUTED);
}

pub(super) fn quote_body(ui: &mut Ui, parent: Entity, view: &CraftView, quote: &ServiceQuote) {
    let l = ui.l;
    ui.label(parent, tr(l, "Materiais", "Materials"), 12., MUTED);
    needs(ui, parent, view, &quote.inputs);
    let cost = format!("{}: {}", tr(l, "Custo", "Cost"), price(l, quote.cost));
    let short = view.wallet < u64::from(quote.cost);
    ui.label(parent, cost, 13., if short { BAD } else { GOLD });
}

/// The chosen weapon now and after the service, and the confirm button.
pub(super) fn service_detail(
    ui: &mut Ui,
    parent: Entity,
    state: &WorkshopUi,
    view: &CraftView,
    pending: bool,
) {
    let l = ui.l;
    let Some(offer) = view.services.get(usize::from(state.weapon)) else {
        return;
    };
    let card = &offer.weapon;
    render(ui, parent, card.weapon_id, 248., 6.);
    ui.label(parent, title(l, card), 17., GOLD);
    ui.label(
        parent,
        text::origin(l, card.origin, &card.maker),
        12.,
        MUTED,
    );
    ui.label(parent, profile(l, &card.stats), 12., PAPER);
    wear(ui, parent, card.durability, card.max_durability, 160.);
    let upgrade = state.mode == Mode::Upgrade;
    let quote = if upgrade {
        &offer.upgrade
    } else {
        &offer.repair
    };
    let Some(quote) = quote else {
        let why = if upgrade {
            format!(
                "{} (+{})",
                tr(
                    l,
                    "Nível máximo desta oficina",
                    "This workshop's highest level"
                ),
                view.max_upgrade
            )
        } else {
            tr(
                l,
                "Durabilidade completa: nada a reparar.",
                "Full durability: nothing to repair.",
            )
            .to_owned()
        };
        ui.label(parent, why, 13., MUTED);
        return;
    };
    let after = if upgrade {
        format!(
            "+{} → +{}  ·  {} {} → {}",
            card.upgrade,
            card.upgrade + 1,
            tr(l, "Dano", "Damage"),
            card.stats.damage,
            quote.result
        )
    } else {
        format!(
            "{} {} → {}",
            tr(l, "Durabilidade", "Durability"),
            card.durability,
            quote.result
        )
    };
    ui.label(parent, after, 15., GOOD);
    quote_body(ui, parent, view, quote);
    let ready = !pending && state.service(view).is_some();
    let caption = if upgrade {
        tr(l, "Aprimorar", "Upgrade")
    } else {
        tr(l, "Reparar", "Repair")
    };
    ui.button(
        parent,
        caption,
        ready.then_some(WorkshopButton::Confirm),
        ready,
    );
    let note = if upgrade {
        tr(
            l,
            "A arma mantém sua identidade, dono e desgaste; só o dano aumenta.",
            "The weapon keeps its identity, owner and wear; only its damage rises.",
        )
    } else {
        tr(
            l,
            "O reparo restaura a durabilidade sem mudar nível, dano ou procedência.",
            "A repair restores durability without changing level, damage or provenance.",
        )
    };
    ui.label(parent, note, 11., MUTED);
}

/// The armoury body for the open tab.
pub(super) fn body(
    ui: &mut Ui,
    panel: Entity,
    state: &WorkshopUi,
    view: &CraftView,
    pending: bool,
) {
    let row = ui.row(panel, 14.);
    let left = ui.col(row, 4., percent(50));
    let right = ui.col(row, 7., percent(50));
    if state.mode == Mode::Forge {
        layout::list(ui, left, state, view);
        forge_detail(ui, right, state, view, pending);
    } else {
        weapons(ui, left, state, view);
        service_detail(ui, right, state, view, pending);
    }
}
